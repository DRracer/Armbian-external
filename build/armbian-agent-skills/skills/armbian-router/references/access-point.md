# Wi-Fi access point: bridged with hostapd, or netplan `mode: ap`

For a hotspot with `nmcli`, read `/usr/share/armbian-agent-skills/armbian-router/SKILL.md`.
First check that the chip supports AP mode: `iw list | grep -A 10 'Supported interface modes'`.

## Bridged access point (armbian-config, hostapd)

Wi-Fi clients join the existing network. The DHCP server of that network gives the addresses. The board does no NAT.

armbian-config has this as a dialog only. The agent cannot answer the dialog boxes.
The user runs `sudo armbian-config`, menu Network, "Advanced bridged setup".

1. First the user makes the bridge `br0` on the wired interface in that menu.
   The access point item works only when `/etc/netplan/armbian.yaml` has a bridge.
   The address moves to `br0`. That can cut a session on the wired interface.
2. Then the user selects the Wi-Fi interface and "Become an access point".
3. The user enters the SSID and the passphrase.

What the item does (from the source):

- It installs `hostapd`, `networkd-dispatcher` and `bridge-utils`.
- It writes `/etc/hostapd/hostapd.conf`: 2.4 GHz (`hw_mode=g`), channel 7, WPA2. The file contains the passphrase.
- It adds the Wi-Fi interface to `br0`, runs `netplan apply`, and enables the service `hostapd`.
- It adds a hook: `/etc/NetworkManager/dispatcher.d/armbian-ap` or `/etc/networkd-dispatcher/carrier.d/armbian-ap`.
- The dialog offers the passphrase `12345678` as default. Tell the user to enter an own passphrase.

Check:

```
systemctl is-active hostapd
sudo journalctl -u hostapd -b --no-pager | tail -n 20
ip -br link show master br0
iw dev wlan0 station dump
sudo stat -c '%a %U' /etc/hostapd/hostapd.conf
```

- `ip -br link show master br0` lists the ports of the bridge. The Wi-Fi interface must be in the list.
- If the mode of `hostapd.conf` is not `600`, set it: `sudo chmod 600 /etc/hostapd/hostapd.conf`.
- Other channel or 5 GHz: the user changes `channel` and `hw_mode` in that file, then `sudo systemctl restart hostapd`.
  Read the options in `/usr/share/doc/hostapd/examples/` or `man hostapd` before a change.

Remove the access point: `module_default_wireless_network_config`. It has no commands.
It acts on `wlan0`. For another interface, add the arguments `armbian <interface>`.
It stops `hostapd`, removes the packages and the hook, and runs `netplan apply`. Ask first.

```
sudo armbian-config --api module_default_wireless_network_config
```

## Netplan access point (NetworkManager renderer only)

Netplan accepts `mode: ap` under the SSID in `access-points`.
With `renderer: networkd`, `netplan generate` refuses it: "networkd does not support this wifi mode".
On networkd images, use the bridged access point above.

`/etc/netplan/50-agent-ap.yaml`, mode `600`:

```
network:
  version: 2
  renderer: NetworkManager
  wifis:
    wlan0:
      dhcp4: true
      access-points:
        "MySSID":
          mode: ap
          password: "<passphrase>"
```

- Netplan turns this into a NetworkManager profile with `mode=ap` and `ipv4.method shared`.
  The result equals the `nmcli` hotspot: addresses, DNS and NAT for the clients.
- It needs the package `dnsmasq-base`.
- Optional keys under the SSID: `band` with value `2.4GHz` or `5GHz`, and `channel`.
- Apply with the procedure of `/usr/share/armbian-agent-skills/armbian-network/references/netplan.md`:
  backup, syntax check on a copy, then the user runs `sudo netplan try --timeout 120`.

## Sources

- https://docs.armbian.com/config/network/
- https://netplan.readthedocs.io/en/stable/netplan-yaml/ (part "access-points", key `mode`)
- `man hostapd`, https://w1.fi/hostapd/
- `iw help`, https://wireless.docs.kernel.org/en/latest/en/users/documentation/iw.html
