# Network problems

Read this when the machine has no IP address, no Wi-Fi, no DNS or a slow network.

Do not change the network that your own connection uses without the user's yes.
Use `sudo netplan try`: it restores the running network if the user does not confirm.
It does not restore the files in `/etc/netplan`. Restore them from the backup. See the `armbian-network` skill.

## 1. Facts

```
ip -br link; ip -br addr; ip route
if resolvectl status > /dev/null 2>&1; then resolvectl status | head -n 30; else cat /etc/resolv.conf; fi
ls /etc/netplan/
sudo -n cat /etc/netplan/*.yaml 2>/dev/null | sed -E 's/^([[:space:]]*(password|psk|private|shared|key):[[:space:]]*).+/\1<hidden>/'
systemctl is-active NetworkManager systemd-networkd systemd-resolved
nmcli -t device 2>/dev/null
rfkill list 2>/dev/null
{ dmesg 2>/dev/null || sudo -n dmesg; } | grep -iE 'firmware|brcmf|rtw|rtl8|ath1|mt7|aic|wlan|eth|stmmac|link (is )?(up|down)' | tail -n 30
```

Armbian writes the network setting with netplan. Desktop and standard images use
NetworkManager. Minimal images use systemd-networkd. Netplan files contain Wi-Fi
passwords. Do not show the passwords to the user or in a report.

## 2. Causes and fixes

| Symptom | Check | Fix |
|---|---|---|
| Interface missing in `ip link` | `dmesg` for driver or firmware errors | Firmware (section 3), driver, other kernel branch. |
| `Direct firmware load ... failed` | File name in the message | Install `armbian-firmware` or `armbian-firmware-full` (section 3). |
| Link up, no IPv4 address | DHCP server, cable, netplan | `journalctl -b -u NetworkManager` or `-u systemd-networkd`. |
| Address, but no internet | `ip route` has no default route | Fix gateway in netplan. |
| `ping 1.1.1.1` works, names fail | DNS | `resolvectl status`, section 4. |
| Two boards have the same MAC address | `ip link` on both | Set a fixed `macaddress:` in netplan. |
| Wi-Fi blocked | `rfkill list` shows `blocked: yes` | `sudo rfkill unblock wifi`. |
| Slow or unstable Wi-Fi | `iw dev wlan0 link`, signal | Antenna, channel, power saving (`iw dev wlan0 get power_save`). |
| Ethernet falls to 100 Mbit/s or drops | `ethtool eth0` (package `ethtool`), cable | Other cable or switch port. |

Tests:

```
ping -c 3 <gateway>; ping -c 3 1.1.1.1; ping -c 3 debian.org
getent hosts apt.armbian.com
```

## 3. Wi-Fi and Bluetooth firmware

Armbian ships firmware in `armbian-firmware`. `armbian-firmware-full` covers more devices.
Find the missing file name in `dmesg`, then check:

```
dpkg -l 'armbian-firmware*' | grep ^ii
ls /lib/firmware/<path from dmesg> 2>/dev/null
```

- Install the full firmware: `sudo apt install armbian-firmware-full`. It replaces
  `armbian-firmware`. Tell the user that first.
- Some out-of-tree drivers exist only in some kernel branches. Another branch can help.
  Read the kernel part of `/usr/share/armbian-agent-skills/armbian/SKILL.md`.
- Board-specific Wi-Fi notes are in the armbian-boards skill.

## 4. DNS

- `/etc/resolv.conf` is often a link to the systemd-resolved stub. Check with `ls -la /etc/resolv.conf`.
- Set DNS servers in netplan with `nameservers: addresses: [...]`, then `sudo netplan try`.
- Flush the cache: `sudo resolvectl flush-caches`.

## 5. Static address or Wi-Fi

Use the netplan steps in `/usr/share/armbian-agent-skills/armbian-network/SKILL.md`.

## Sources

- Networking: https://docs.armbian.com/user-guide/networking/
- Netplan: https://netplan.readthedocs.io
- NetworkManager: `man nmcli`; systemd-networkd: `man systemd.network`
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
