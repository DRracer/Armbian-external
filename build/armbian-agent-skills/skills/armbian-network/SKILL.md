---
name: armbian-network
description: Configure and test the network on an Armbian machine - netplan with NetworkManager or systemd-networkd, DHCP and static IP, Wi-Fi client, hotspot and access point, VLAN, bridge, bond, IPv6 on or off, DNS with systemd-resolved, hostname, time sync (chrony, systemd-timesyncd), WireGuard, ZeroTier, Wi-Fi country (regulatory domain), and test tools (ip, ss, ping, mtr, iperf3, nmap). Use when the user asks to set an IP address, connect Wi-Fi, make a hotspot, change DNS or hostname, fix the clock, set up a VPN, or check speed and connectivity.
---

# Armbian network

Armbian configures the network with netplan. Netplan writes the configuration
for one renderer: NetworkManager or systemd-networkd.
For a network that does not work, use the `armbian-debug` skill first:
`/usr/share/armbian-agent-skills/armbian-debug/SKILL.md`.

## Rules

- Before a change, ask: does the agent session use this interface? Check with `echo $SSH_CONNECTION` and `ip route get <client-ip>`.
- A change to that interface can cut the connection. Ask the user first. Use `sudo netplan try`, not `netplan apply`.
- Run `sudo -n true` first. If it fails, show the command and ask the user to run it.
- Netplan files contain Wi-Fi passwords. Keep mode `600`: `sudo chmod 600 /etc/netplan/*.yaml`.
- Show the user Wi-Fi passwords and keys only when the user asks.

## Step 1: read the current state

These commands need no root, except the last one.

```
ip -br addr
ip route
resolvectl status
networkctl list 2>/dev/null
nmcli -t device status 2>/dev/null
sudo netplan status --all
```

Which renderer is active:

```
systemctl is-active NetworkManager systemd-networkd
ls -l /etc/netplan/
sudo netplan get all
```

## What Armbian ships

The build option `NETWORKING_STACK` selects the stack.

| Image | Renderer | Netplan file | Time sync |
|---|---|---|---|
| Standard server and desktop | NetworkManager | `00-default-use-network-manager.yaml` (`renderer: NetworkManager` only) | chrony |
| Minimal | systemd-networkd | `10-dhcp-all-interfaces.yaml`: DHCP on interfaces `e*`, `lan*`, `wan*` | systemd-timesyncd |

Both stacks enable `systemd-resolved`. Other Armbian files:

- `/etc/NetworkManager/conf.d/zz-10-override-wifi-random-mac-disable.conf`: no random Wi-Fi MAC address.
- `/etc/NetworkManager/conf.d/zz-20-override-wifi-powersave-disable.conf`: Wi-Fi power save off.
- `/etc/systemd/networkd.conf.d/mac-duid.conf` (minimal): DHCP DUID from the MAC address.
- armbian-config writes its settings to `/etc/netplan/armbian.yaml`.

Profiles that `nmcli` or the desktop make:

- Ubuntu: NetworkManager saves them through netplan as `/etc/netplan/90-NM-<uuid>.yaml`.
- Debian: NetworkManager saves them in `/etc/NetworkManager/system-connections/`.

## armbian-config network items

The network items of armbian-config open dialog boxes. The user runs them in a terminal:
`sudo armbian-config`, menu Network. Items:

- Basic setup (`module_simple_network simple`): DHCP or static IP, Wi-Fi client. Writes `armbian.yaml`.
- Advanced bridged setup: a bridge `br0`, and a Wi-Fi access point with `hostapd`.
- Revert to Armbian defaults (`module_default_network_config`): deletes all netplan files and writes `10-dhcp-all-interfaces.yaml`.
- Toggle IPv6 (`module_toggle_ipv6`): see "IPv6".

All modules and commands: `/usr/share/armbian-agent-skills/armbian/references/modules.tsv`.
The agent edits netplan files instead. That is safe with `netplan try`.

## Change the network with netplan

1. Back up to a new directory, and keep its path: `b=$(sudo mktemp -d /root/netplan.bak.XXXXXX) && sudo cp -a /etc/netplan/. "$b/" && echo "backup: $b"`.
   Continue only when it prints `backup:`.
2. Write one file, for example `/etc/netplan/50-agent.yaml`. Keep the `renderer` of the image.
3. Check the syntax on a copy. Do not run plain `sudo netplan generate` before `netplan try`: it writes the new
   setting to `/run`, and `netplan try` then takes that as the state to restore.
   `t=$(sudo mktemp -d); sudo mkdir "$t/etc"; sudo cp -a /etc/netplan "$t/etc/"; sudo netplan generate --root-dir "$t" && echo "syntax OK"; sudo ls "$t/run/systemd/network/" 2>/dev/null; sudo rm -r "$t"`
   Continue only when it prints `syntax OK`. The file list shows what systemd-networkd will get.
4. Apply with rollback: `sudo netplan try --timeout 120`. The user presses Enter to keep it.
   Without Enter, netplan restores the running network. It does not restore the files: put the backup
   back, as step 6 of `/usr/share/armbian-agent-skills/armbian-network/references/netplan.md` shows. `netplan try` needs a terminal:
   ask the user to run it, for example with `! sudo netplan try` in the agent prompt.
5. Check: `ip -br addr`, `ip route`, `ping -c 3 <gateway>`, `resolvectl query armbian.com`.

For YAML examples (static IP, Wi-Fi, VLAN, bridge, bond, WireGuard), read
`/usr/share/armbian-agent-skills/armbian-network/references/netplan.md`.

Minimal images: `10-dhcp-all-interfaces.yaml` wins over a static file for the same interface.
The reference above tells how to handle it.

Interface names: boards use `end0`, `eth0`, `wlan0`; x86 uses `enp1s0`, `wlp2s0`. Read them from `ip -br link`.

## NetworkManager with nmcli

On NetworkManager images, `nmcli` is an alternative to netplan files.

```
nmcli device status
nmcli connection show
nmcli device wifi list --rescan yes
sudo nmcli --ask device wifi connect "<SSID>" ifname wlan0
```

`--ask` asks for the Wi-Fi password: no password goes to the command line or the shell history.
It needs a terminal. Ask the user to run it.

Static IP on a profile:

```
sudo nmcli connection modify "<profile>" ipv4.method manual ipv4.addresses 192.168.1.50/24 ipv4.gateway 192.168.1.1 ipv4.dns "192.168.1.1 9.9.9.9"
sudo nmcli connection up "<profile>"
```

Hotspot (access point with DHCP for clients):

```
sudo nmcli device wifi hotspot ifname wlan0 con-name agent-hotspot ssid "<name>"
sudo nmcli connection down agent-hotspot
```

Without a `password` argument, `nmcli` makes a passphrase itself. The user reads it with
`sudo nmcli device wifi show-password ifname wlan0`. Details: the `armbian-router` skill.

A hotspot on `wlan0` ends the Wi-Fi client connection on `wlan0`.

The hotspot needs a Wi-Fi chip that supports AP mode: check `iw list | grep -A 10 'Supported interface modes'`.
A desktop user can use the network settings of the desktop instead. See `/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`.

## Wi-Fi

- Wi-Fi blocked: `rfkill list`. Unblock: `sudo rfkill unblock wifi`.
- Scan without NetworkManager: `sudo iw dev wlan0 scan | grep -E 'SSID|signal'`.
- Link quality: `iw dev wlan0 link`.
- Country (regulatory domain): `iw reg get`. Set it for this boot: `sudo iw reg set DE`.
  Set it permanently in netplan: `regulatory-domain: "DE"` under the Wi-Fi interface.
  A wrong country can hide channels or break the law. Ask the user for the country.
- Wi-Fi speed per chip: https://docs.armbian.com/status/wifi-performance/

## IPv6

`module_toggle_ipv6` switches IPv6 on or off with `sysctl` for this boot only.
It has no argument: each call reverses the state.

```
sysctl net.ipv6.conf.all.disable_ipv6
sudo armbian-config --api module_toggle_ipv6
```

To make it permanent, write `/etc/sysctl.d/90-agent-ipv6.conf` with
`net.ipv6.conf.all.disable_ipv6 = 1` and `net.ipv6.conf.default.disable_ipv6 = 1`,
then run `sudo sysctl --system`. Ask first: some services need IPv6.

## DNS

Armbian uses `systemd-resolved`. `/etc/resolv.conf` points to the local stub `127.0.0.53`.

```
resolvectl status
resolvectl query armbian.com
sudo resolvectl flush-caches
```

- Per interface: `nameservers: addresses: [...]` in netplan, or `ipv4.dns` in nmcli.
- System wide: a drop-in `/etc/systemd/resolved.conf.d/90-agent.conf` with `[Resolve]` and `DNS=9.9.9.9`.
  Then `sudo systemctl restart systemd-resolved`.
- `resolvectl dns <link> <server>` changes DNS until the next reconnect only.

## Hostname

```
hostnamectl
sudo hostnamectl hostname <new-name>
```

Then change the `127.0.1.1` line in `/etc/hosts` to the new name. Else `sudo` prints a warning.
mDNS (`<name>.local`) works only if `avahi-daemon` runs: `systemctl is-active avahi-daemon`.

## Time and NTP

```
timedatectl
sudo timedatectl set-timezone Europe/Ljubljana
sudo timedatectl set-ntp true
```

- chrony (standard images): `chronyc tracking`, `chronyc sources`. Servers: `/etc/chrony/sources.d/*.sources` or `/etc/chrony/chrony.conf`.
- systemd-timesyncd (minimal images): `timedatectl timesync-status`. Servers: `/etc/systemd/timesyncd.conf.d/*.conf`, key `NTP=`.
- Most boards have no RTC battery. `fake-hwclock` saves the time at shutdown and restores it at boot.
  The clock is correct only after the first NTP sync.

## VPN

- WireGuard: `wireguard-tools` is in every Armbian image. armbian-config has a WireGuard container (`module_wireguard`).
- ZeroTier: `module_zerotier install` adds the ZeroTier repository and the `zerotier-one` service.

For WireGuard and ZeroTier, read
`/usr/share/armbian-agent-skills/armbian-network/references/vpn.md`.

## Test tools

| Task | Command | Package |
|---|---|---|
| Addresses, routes, links | `ip -br addr`, `ip route`, `ip -s link` | iproute2 (installed) |
| Listening ports | `sudo ss -tulpn` | iproute2 |
| Reachability, IPv4 and IPv6 | `ping -4 -c 3 <host>`, `ping -6 -c 3 <host>` | iputils-ping (installed) |
| Path and loss | `mtr -r -c 20 <host>` | mtr-tiny |
| Throughput | `iperf3 -s` on one host, `iperf3 -c <server>` on the other | iperf3 (standard images) |
| Hosts in own network (no port scan) | `nmap -sn 192.168.1.0/24` | nmap |
| Link speed, duplex | `sudo ethtool <iface>` | ethtool (standard images) |
| Traffic per day | `vnstat`, `vnstat -d` | vnstat (standard images) |

Install a missing tool with `sudo apt install <package>`. Scan only networks that the user owns.
`armbianmonitor -n` shows live traffic, but it is interactive: use `ip -s link` instead.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: https://docs.armbian.com/user-guide/networking/, https://docs.armbian.com/config/network/
- Markdown: `https://raw.githubusercontent.com/armbian/documentation/main/docs/user-guide/networking.md`
- Forum: https://forum.armbian.com/forum/23-using-armbian/, board sections for Wi-Fi chips
- Netplan: https://netplan.readthedocs.io/en/stable/netplan-yaml/, `man netplan-try`
- NetworkManager: https://networkmanager.dev/docs/api/latest/nmcli.html, `man nmcli-examples`
- systemd: `man systemd-resolved`, `man resolved.conf`, `man timedatectl`
- chrony: https://chrony-project.org/documentation.html
- Wireless: https://wiki.archlinux.org/title/Network_configuration/Wireless
