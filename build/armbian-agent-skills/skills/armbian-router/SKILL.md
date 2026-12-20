---
name: armbian-router
description: Use an Armbian board as a router, Wi-Fi access point, hotspot or network service box - choose the role, check the hardware (Ethernet ports, Wi-Fi AP mode with iw), Wi-Fi hotspot with NetworkManager (nmcli), bridged access point with hostapd from armbian-config, shared connection, IPv4 forwarding, NAT (masquerade) with nftables, DHCP and DNS for the LAN with dnsmasq, DNS filters Pi-hole and AdGuard Home, resolver Unbound, port 53 and systemd-resolved, Docker on a router, throughput tests with iperf3, and what module_armbianrouter really is (Armbian download redirector, not a network router). Use when the user asks to make a router, gateway, firewall box, access point, hotspot or repeater, share the internet connection, give addresses to a LAN, block ads for the whole network, install Pi-hole or AdGuard Home, or asks why clients behind the board have no internet.
---

# Armbian as a router, access point or DNS box

This skill builds on the `armbian-network` skill. Read it first for netplan, nmcli and DNS basics:
`/usr/share/armbian-agent-skills/armbian-network/SKILL.md`.

## Rules

- A router change can cut the agent connection. Find the interface of the session first:
  `echo $SSH_CONNECTION`, then `ip route get <client-ip>`.
- Ask the user before each change to that interface, to DNS on port 53, or to firewall rules.
- On a remote machine, ask for a way back: a local screen or a serial console.
- Netplan changes: the user runs `sudo netplan try --timeout 120`. Do not use `netplan apply`.
  `netplan try` restores the running network only, not the files. The restore step is step 6 of
  `/usr/share/armbian-agent-skills/armbian-network/references/netplan.md`.
- Run `sudo -n true` first. If it fails, show the command and ask the user to run it.
- Do not print Wi-Fi passphrases. Keep files with secrets at mode `600`.
- Ask the user for the Wi-Fi country before you start an access point.

## `module_armbianrouter` is not a network router

The name misleads. `module_armbianrouter` installs the Armbian download redirector (`dlrouter`).
It sends download requests to the nearest Armbian mirror. Only a mirror operator needs it.
It does not route, give addresses or filter DNS. Do not install it for a home router.

| Item | Value |
|---|---|
| Commands | `install`, `remove`, `purge`, `status`, `help` |
| Image | `ghcr.io/armbian/armbian-router:latest`, for x86-64 and arm64 |
| Containers | 6, named `armbianrouter-dlrouter-<name>`, Docker network `lsio`, restart `always` |
| Ports | 8080 debs, 8081 images, 8082 archive, 8083 debs-beta, 8084 cache, 8100 content |
| Data | `/armbian/armbian_router/`: one YAML file per container, two GeoLite2 databases, `all-images.json` |
| Downloads at install | The files above from `https://github.armbian.com/` |

```
sudo armbian-config --api module_armbianrouter status
sudo armbian-config --api module_armbianrouter install
```

`status` returns exit code 0 when the first container exists. `purge` also deletes the data: ask first.
Documentation: https://docs.armbian.com/software/cdn-router/

## Step 1: decide the role

Ask the user what the board must do. Then check the hardware in step 2.

| Role | Hardware | The board gives | Go to |
|---|---|---|---|
| Router: WAN and LAN | 2 Ethernet ports, or 1 port and a USB Ethernet adapter | Addresses, DNS, NAT | "Router" |
| Hotspot: Wi-Fi with NAT | Wi-Fi chip with AP mode, and an uplink | Wi-Fi, addresses, DNS, NAT | "Wi-Fi hotspot" |
| Bridged access point | Wi-Fi chip with AP mode, and Ethernet | Wi-Fi only. The existing router gives addresses. | The access point reference below |
| DNS filter only | 1 interface with a fixed address | DNS for the network | "DNS filter" |

One Ethernet port and a managed switch can also make a router with VLANs. The VLAN example is in
`/usr/share/armbian-agent-skills/armbian-network/references/netplan.md`.

## Step 2: read the hardware and the state

These commands change nothing.

```
ip -br link
ip -br addr
ip route
systemctl is-active NetworkManager systemd-networkd systemd-resolved
sysctl net.ipv4.ip_forward
sudo ss -tulpn
sudo nft list ruleset
```

- Ethernet ports: count the wired names in `ip -br link` (`end0`, `eth0`, `enp1s0`, `lan1`, `wan`).
- Link speed of a port: `sudo ethtool <iface>`, lines `Speed` and `Duplex`.
- The WAN interface is the one in the line `default via ...` of `ip route`.
- `ss` shows what listens on ports 53 (DNS) and 67 (DHCP) now.

Wi-Fi access point support (package `iw`, in Armbian images):

```
iw dev
iw list | grep -A 10 'Supported interface modes'
iw list | grep -A 8 'valid interface combinations'
iw reg get
```

- The list must contain `* AP`. Without it, the chip cannot be an access point.
- "valid interface combinations" tells if client (`managed`) and `AP` can run at the same time.
  If not, one Wi-Fi chip cannot be uplink and access point together.
- Chip speed and AP notes per chip: https://docs.armbian.com/status/wifi-performance/

## Wi-Fi hotspot (NetworkManager images)

The hotspot profile uses `ipv4.method shared`. NetworkManager then gives addresses, DNS and NAT to the clients.
It needs the package `dnsmasq-base`. Armbian does not install recommended packages, so check it:

```
dpkg -s dnsmasq-base | grep Status
sudo apt install dnsmasq-base
```

Create the hotspot without a passphrase argument. `nmcli` then makes a passphrase itself.
No secret goes to the shell history.

```
sudo nmcli device wifi hotspot ifname wlan0 con-name agent-hotspot ssid "<name>"
```

- Optional arguments: `band bg` (2.4 GHz) or `band a` (5 GHz). `channel <number>` works only together with `band`.
- To set a passphrase, add `password "<8 to 63 characters>"`. Ask the user to run that command.
- The user reads the passphrase with `sudo nmcli device wifi show-password ifname wlan0`. Do not run it yourself.
- A hotspot on `wlan0` ends the Wi-Fi client connection on `wlan0`. Ask first if the session uses it.

Check and control:

```
nmcli -f GENERAL.STATE,IP4.ADDRESS device show wlan0
iw dev wlan0 station dump
nmcli -g connection.autoconnect connection show agent-hotspot
sudo nmcli connection modify agent-hotspot connection.autoconnect yes
sudo nmcli connection down agent-hotspot
sudo nmcli connection delete agent-hotspot
```

- `station dump` lists the connected clients with signal and bitrate.
- `connection.autoconnect yes` starts the hotspot at boot.
- Without `ipv4.addresses` in the profile, NetworkManager uses a `10.42.x.1/24` network.

For a bridged access point (armbian-config dialog, `hostapd`, works on systemd-networkd images),
and for the netplan key `mode: ap` (NetworkManager renderer only), read
`/usr/share/armbian-agent-skills/armbian-router/references/access-point.md`.

## Router (WAN and LAN)

Example names: WAN `end0` (DHCP from the provider or the upstream router), LAN `end1`, LAN network `192.168.50.0/24`.
The LAN network must differ from the WAN network. Do not change the interface that the session uses.

| Image | Way | What it sets up |
|---|---|---|
| NetworkManager | A profile with `ipv4.method shared` on the LAN port | Address, DHCP, DNS forwarder and NAT in one step |
| systemd-networkd (minimal) | Netplan, sysctl, nftables, dnsmasq | Each part by hand |

NetworkManager way (needs `dnsmasq-base`, see "Wi-Fi hotspot"):

```
sudo nmcli connection add type ethernet ifname end1 con-name agent-lan ipv4.method shared ipv4.addresses 192.168.50.1/24 ipv6.method disabled
sudo nmcli connection up agent-lan
```

A shared profile starts its own dnsmasq on port 53 of the LAN address. Pi-hole and AdGuard Home need that port.
For a DNS filter on the same board, do not use the shared profile. Save it, then remove it, then use the manual way
with dnsmasq for DHCP only:

```
b=$(sudo mktemp -d /root/agent-lan.bak.XXXXXX) && sudo cp -a /etc/NetworkManager/system-connections/agent-lan.nmconnection "$b/" &&
	echo "backup: $b" && sudo nmcli connection delete agent-lan
```

Continue only when it prints `backup:`. To go back, undo the manual way, then restore the profile:
`sudo install -m 600 "$b/agent-lan.nmconnection" /etc/NetworkManager/system-connections/ && sudo nmcli connection reload && sudo nmcli connection up agent-lan`.

Undo: `sudo nmcli connection delete agent-lan`.

For the way by hand, and for a firewall or a separate DHCP server, read
`/usr/share/armbian-agent-skills/armbian-router/references/manual-router.md`.
It has checked examples for the LAN address, forwarding, nftables `masquerade` and dnsmasq.

Docker on a router: when Docker itself switches IPv4 forwarding on, it also drops forwarded packets.
Then LAN clients have no internet. The reference above has the fix.

Check from a LAN client: it gets an address, `ping 192.168.50.1`, `ping 9.9.9.9`, then a name: `ping armbian.com`.
On the board: `ip neigh show dev end1` lists the clients.

## DNS filter (Pi-hole, AdGuard Home) and Unbound

All three are Docker containers from armbian-config. The modules install Docker if needed.
For Docker itself, see `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.
Install Pi-hole or AdGuard Home, not both: both use port 53 and the same systemd-resolved file.

| Module | Role | Ports on the host | Data under `/armbian/` |
|---|---|---|---|
| `module_pi_hole` | DNS filter, web console | 53 TCP and UDP, 8811 (web) | `pihole/etc-pihole`, `pihole/etc-dnsmasq.d` |
| `module_adguardhome` | DNS filter, web console | Host network: 53, 80, 443, 3000 (first setup) and more | `adguardhome/workdir`, `adguardhome/confdir` |
| `module_unbound` | Recursive resolver, no filter | 5335 TCP and UDP | `unbound/unbound.conf` |

Commands of each module: `install`, `remove`, `purge`, `status`, `help`. Pi-hole also has `password`.

```
sudo armbian-config --api module_pi_hole status
sudo armbian-config --api module_pi_hole install
sudo armbian-config --api module_adguardhome install
sudo armbian-config --api module_unbound install
```

What the source shows:

- Port 53 and systemd-resolved: the Pi-hole and AdGuard Home modules write
  `/etc/systemd/resolved.conf.d/armbian-defaults.conf` with `DNSStubListener=no` and `DNS=127.0.0.1`.
  Then they restart `systemd-resolved`. This frees port 53 and sends the DNS of the board to the filter.
  `remove` deletes that file and restarts `systemd-resolved`.
- Pi-hole: the install also installs the Unbound container when it is absent. Pi-hole uses it as upstream (`unbound#5335`).
  The source lists Unbound for x86-64 only. On arm64, check that the `unbound` container runs after the install.
- Pi-hole `password` opens a dialog box. The user runs it in a terminal:
  `sudo armbian-config --api module_pi_hole password`.
  `install` calls `password` at its end. If the install waits for input, ask the user to run the install in a terminal.
- AdGuard Home: the user finishes the setup in a browser at `http://<board-ip>:3000`.
  The container uses the host network, so ports 80 and 443 must be free: check `sudo ss -tulpn`.
- Unbound: the config allows queries from every address (`access-control: 0.0.0.0/0 allow`).
  Do not open port 5335 to the internet.
- `purge` deletes the data directory with settings and statistics. Ask first.

Before the install, on a remote machine: a DNS change can break name resolution of the board. Ask the user.
Give the board a fixed address first: clients must find the DNS server at the same address.

Check after the install:

```
sudo docker ps --format '{{.Names}} {{.Status}} {{.Ports}}'
sudo ss -tulpn | grep ':53 '
resolvectl query armbian.com
getent hosts armbian.com
```

If `getent` fails but `resolvectl query` works, read `ls -l /etc/resolv.conf` and report it to the user.

Make the clients use the filter. Choose one:

- In the DHCP settings of the existing router, set the DNS server to the address of the board.
- With dnsmasq on the board as DHCP server: the DNS option in
  `/usr/share/armbian-agent-skills/armbian-router/references/manual-router.md`.
- On one client only, for a test.

Test from a client that has `dig` (package `bind9-dnsutils` on Debian and Ubuntu): `dig @<board-ip> armbian.com`.

## Performance

A router is as fast as its slowest part: the Ethernet link, the Wi-Fi chip or the CPU.

- Link: `sudo ethtool end1` must show the expected `Speed`. USB Ethernet adapters depend on the USB port speed.
- Throughput: `iperf3 -s` on a host on one side, `iperf3 -c <server> -t 30` on a host on the other side.
  Add `-R` for the reverse direction. The package `iperf3` is in standard images.
- To test the routing, put the two test hosts on WAN and LAN, not on the board.
- CPU limit: watch the load during the test. One core at 100 % in `softirq` means the CPU limits the speed.
- Errors and drops: `ip -s link show end1`.

For CPU load, temperature and tuning, see `/usr/share/armbian-agent-skills/armbian-monitoring/SKILL.md`.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: https://docs.armbian.com/config/network/, https://docs.armbian.com/user-guide/networking/
- Armbian software pages: https://docs.armbian.com/software/pi-hole/, https://docs.armbian.com/software/adguardhome/,
  https://docs.armbian.com/software/unbound/, https://docs.armbian.com/software/cdn-router/
- Module source on this machine: `/usr/lib/armbian-config/*.sh`. Catalog: `/usr/share/armbian-agent-skills/armbian/references/modules.tsv`
- Forum: https://forum.armbian.com/forum/23-using-armbian/, board sections for Wi-Fi chips
- NetworkManager: `man nmcli` (part "wifi hotspot"), `man nm-settings-nmcli` (`ipv4.method`), https://networkmanager.dev/docs/api/latest/nmcli.html
- Netplan: https://netplan.readthedocs.io/en/stable/netplan-yaml/
- Wireless: `iw help`, https://wireless.docs.kernel.org/en/latest/en/users/documentation/iw.html
- Pi-hole: https://docs.pi-hole.net/. AdGuard Home: https://github.com/AdguardTeam/AdGuardHome/wiki. Unbound: https://unbound.docs.nlnetlabs.nl/en/latest/
- Docker on a router: https://docs.docker.com/engine/network/packet-filtering-firewalls/
- iperf3: `man iperf3`, https://software.es.net/iperf/
