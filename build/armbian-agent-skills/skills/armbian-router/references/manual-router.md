# Router by hand: LAN address, forwarding, NAT, DHCP and DNS

Use this on systemd-networkd images, or when the user wants an own firewall or DHCP server.
On NetworkManager images, a profile with `ipv4.method shared` does all of it in one step
(see `/usr/share/armbian-agent-skills/armbian-router/SKILL.md`). Do not use both ways on one interface.

Example names: WAN `end0`, LAN `end1`, LAN network `192.168.50.0/24`, board address `192.168.50.1`.
Replace them with the values of this machine. All examples passed their syntax check on Debian trixie.

Ask the user before each step. Do the steps in this order. Do not change the interface of the agent session.

## 1. LAN address

Netplan file, for example `/etc/netplan/50-agent-router.yaml`, mode `600`:

```
network:
  version: 2
  renderer: networkd
  ethernets:
    end0:
      dhcp4: true
    end1:
      dhcp4: false
      addresses: [192.168.50.1/24]
```

- The LAN interface has no default route and no gateway.
- Keep the `renderer` of the image. On a NetworkManager image, write `renderer: NetworkManager`, not `networkd`.
- Minimal images: `10-dhcp-all-interfaces.yaml` makes every wired interface a DHCP client.
  It wins over this file. Read the rule about it in
  `/usr/share/armbian-agent-skills/armbian-network/references/netplan.md` first.
- Follow the procedure of that reference: backup, syntax check on a copy, then the user runs `sudo netplan try --timeout 120`.
- Check: `ip -br addr show end1`.

## 2. IPv4 forwarding

Read the state: `sysctl net.ipv4.ip_forward`. Value `1` means on.

Write `/etc/sysctl.d/90-agent-router.conf`:

```
net.ipv4.ip_forward = 1
```

Load it and check:

```
sudo sysctl --system
sysctl net.ipv4.ip_forward
```

The file also sets the value at each boot.

## 3. NAT and forward rules with nftables

Read the firewall reference first. It has the safety net for a remote machine:
`/usr/share/armbian-agent-skills/armbian-security/references/firewall.md`.

```
sudo apt install nftables
sudo nft list ruleset
```

Write `/etc/agent-router.nft`:

```
table inet agent_router {
	chain forward {
		type filter hook forward priority filter; policy accept;
		iifname "end0" oifname "end1" ct state established,related accept
		iifname "end0" oifname "end1" drop
	}
}
table ip agent_nat {
	chain postrouting {
		type nat hook postrouting priority srcnat; policy accept;
		oifname "end0" masquerade
	}
}
```

- `masquerade` replaces the source address of LAN packets with the WAN address.
- The forward chain lets answers in from the WAN. It drops new connections from the WAN to the LAN.
- The file has no `flush ruleset`. It does not remove the rules of Docker or other tools.

Check the syntax, then load:

```
sudo nft -c -f /etc/agent-router.nft
sudo nft -f /etc/agent-router.nft
sudo nft list table ip agent_nat
```

Load the file one time only. A second load adds each rule again. Remove the tables before a new load:

```
sudo nft delete table inet agent_router
sudo nft delete table ip agent_nat
```

Keep the rules after a reboot: `nftables.service` loads `/etc/nftables.conf` at boot.
Add this line at the end of `/etc/nftables.conf`:

```
include "/etc/agent-router.nft"
```

Then check and enable. Do not restart the service now: `/etc/nftables.conf` starts with `flush ruleset`.

```
sudo nft -c -f /etc/nftables.conf
sudo systemctl enable nftables
```

If an input chain has `policy drop`, LAN clients cannot reach DHCP and DNS on the board. Add these rules to that chain:

```
iifname "end1" udp dport { 53, 67 } accept
iifname "end1" tcp dport 53 accept
```

## 4. DHCP and DNS for the LAN with dnsmasq

dnsmasq gives addresses to the LAN clients and answers their DNS queries. It sends the queries to the DNS servers of the board.

```
sudo ss -tulpn | grep -E ':(53|67) '
sudo apt install dnsmasq
```

The service can fail at the install when another program uses port 53. Write the file, then restart.

Write `/etc/dnsmasq.d/agent-lan.conf`:

```
interface=end1
except-interface=lo
bind-interfaces
dhcp-range=192.168.50.100,192.168.50.200,12h
dhcp-option=option:router,192.168.50.1
dhcp-option=option:dns-server,192.168.50.1
```

- `bind-interfaces` with `except-interface=lo` makes dnsmasq listen on the LAN address only.
  The `systemd-resolved` stub on `127.0.0.53` then stays in use for the board itself.
- `dhcp-range`: first address, last address, lease time.
- Never give addresses on the WAN interface. A second DHCP server breaks the upstream network.

Check the syntax, restart, and check the result:

```
dnsmasq --test --conf-file=/etc/dnsmasq.d/agent-lan.conf
sudo systemctl restart dnsmasq
systemctl is-active dnsmasq
sudo ss -tulpn | grep -E ':(53|67) '
cat /var/lib/misc/dnsmasq.leases
```

`dnsmasq --test` must print "syntax check OK". The leases file lists the clients with their addresses.
Errors: `sudo journalctl -u dnsmasq -b --no-pager | tail -n 20`.

### With Pi-hole or AdGuard Home on the same board

The filter container uses port 53 on all addresses. dnsmasq must then do DHCP only.
Replace the first three lines of the file with these. `port=0` switches the DNS part of dnsmasq off.

```
port=0
interface=end1
bind-interfaces
```

Keep `dhcp-option=option:dns-server,192.168.50.1`. The clients then ask the filter on the board.
Do this before you install the filter: the running dnsmasq holds port 53 until a restart.

```
dnsmasq --test --conf-file=/etc/dnsmasq.d/agent-lan.conf
sudo systemctl restart dnsmasq
sudo ss -tulpn | grep ':53 '          # no dnsmasq line now
```

## 5. Docker on a router

Docker needs IPv4 forwarding. When Docker switches it on itself, it also sets the forward policy to drop.
Then the board does not route for LAN clients.

- Step 2 prevents this: the sysctl file switches forwarding on at boot, before Docker starts.
- Read the state: `sudo iptables -S FORWARD | head -n 1` and `sudo nft list ruleset`. `-P FORWARD DROP` shows the drop policy.
- A Docker restart does not remove the drop policy. A reboot does: step 2 then switches forwarding on before Docker starts.
  Ask first: a reboot stops the containers.
- Accept rules in the `agent_router` table do not help: a drop in one forward chain is final.
- Docker also has the daemon option `ip-forward-no-drop`. Check `dockerd --help | grep ip-forward` before you use it.
- Details: https://docs.docker.com/engine/network/packet-filtering-firewalls/ (part "Docker on a router").

## 6. Check the router

On the board:

```
ip -br addr
ip route
sysctl net.ipv4.ip_forward
sudo nft list table ip agent_nat
ip neigh show dev end1
```

From a LAN client: get an address, `ping 192.168.50.1`, `ping 9.9.9.9`, `ping armbian.com`.

| Symptom on the client | Look at |
|---|---|
| No address | dnsmasq runs, port 67 listens, input rules, cable and port |
| Address, but no ping to `9.9.9.9` | `ip_forward`, the `masquerade` rule, forward policy (Docker) |
| Ping to `9.9.9.9` works, names fail | Port 53 on the board, the `dns-server` option, `resolvectl status` on the board |

## Undo

```
sudo systemctl disable --now dnsmasq
sudo nft delete table inet agent_router
sudo nft delete table ip agent_nat
sudo rm /etc/sysctl.d/90-agent-router.conf /etc/dnsmasq.d/agent-lan.conf
```

Remove the `include` line from `/etc/nftables.conf`. Restore the netplan backup. Set `net.ipv4.ip_forward` back
with `sudo sysctl -w net.ipv4.ip_forward=0`, but not when Docker runs: Docker needs forwarding.

## Sources

- `man nft`, https://wiki.nftables.org/wiki-nftables/index.php/Performing_Network_Address_Translation_%28NAT%29
- `man dnsmasq`, https://thekelleys.org.uk/dnsmasq/docs/dnsmasq-man.html
- `man sysctl.d`, `man netplan`
- https://docs.docker.com/engine/network/packet-filtering-firewalls/
