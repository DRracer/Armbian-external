# Netplan examples

All examples pass `netplan generate` on Debian trixie (netplan.io 1.1).
Replace interface names, addresses and the renderer with the values of this machine.

Procedure for each example:

1. Back up to a new directory, and keep its path:
   `b=$(sudo mktemp -d /root/netplan.bak.XXXXXX) && sudo cp -a /etc/netplan/. "$b/" && echo "backup: $b"`.
   Continue only when it prints `backup:`.
2. Write the file, then `sudo chmod 600 <file>`.
3. Syntax check on a copy. Do not run plain `sudo netplan generate` before `netplan try`: it writes the new
   setting to `/run`, and `netplan try` then takes that as the state to restore.
   `t=$(sudo mktemp -d); sudo mkdir "$t/etc"; sudo cp -a /etc/netplan "$t/etc/"; sudo netplan generate --root-dir "$t" && echo "syntax OK"; sudo ls "$t/run/systemd/network/" 2>/dev/null; sudo rm -r "$t"`
   Continue only when it prints `syntax OK`. The file list shows what systemd-networkd will get.
4. The user runs `sudo netplan try --timeout 120` and presses Enter to keep it.
5. Check with `ip -br addr`, `ip route`, `resolvectl status`.
6. Not kept (timeout or rejected): `netplan try` restores the running network only. The new files stay
   in `/etc/netplan` and return at the next boot. Restore the backup of step 1, also files you moved away.
   Copy first, replace the directory only when the copy passes (`<backup>` is the path of step 1):
   `n=$(sudo mktemp -d /etc/netplan.new.XXXXXX) && sudo cp -a <backup>/. "$n/" && sudo chmod 755 "$n" && sudo mv /etc/netplan "$n.failed" && sudo mv "$n" /etc/netplan && sudo netplan generate`
   Each restore uses a new directory. Then check the files and remove the `/etc/netplan.new.*.failed` directory.

Rules:

- Define an interface in one file only. Two files with the same interface merge, which confuses.
- Keep `renderer:` equal to the image: `NetworkManager` or `networkd`. Read it from `sudo netplan get renderer`.
- On a minimal image (networkd), `10-dhcp-all-interfaces.yaml` matches all `e*`, `lan*` and `wan*` interfaces.
  Its generated file `10-netplan-all-eth-interfaces.network` sorts before `10-netplan-end0.network`.
  systemd-networkd uses the first file that matches, so DHCP wins over your static file.
  For a static address, move that file away first (back it up, ask the user):
  `sudo mv /etc/netplan/10-dhcp-all-interfaces.yaml /root/`.
  The armbian-config item "Remove Fallback DHCP Configuration" deletes the same file.
  Then define every wired interface that needs DHCP in your own file.
  Check the result in the file list that step 3 prints.
- `netplan set` can also change a value: `sudo netplan set --origin-hint armbian ethernets.end0.dhcp4=true`.
  It writes the value to `armbian.yaml`. Another file that defines the interface keeps its settings.
  It fails when another file refers to that interface.

## Static IPv4

```
network:
  version: 2
  renderer: networkd
  ethernets:
    end0:
      dhcp4: false
      addresses: [192.168.1.50/24]
      routes:
        - to: default
          via: 192.168.1.1
      nameservers:
        addresses: [192.168.1.1, 9.9.9.9]
```

Back to DHCP: `dhcp4: true` and remove `addresses`, `routes`, `nameservers`.

## Wi-Fi client

```
network:
  version: 2
  renderer: networkd
  wifis:
    wlan0:
      dhcp4: true
      regulatory-domain: "DE"
      access-points:
        "MySSID":
          password: "secret123"
```

- Open network: `auth: {key-management: none}` instead of `password`.
- Hidden network: add `hidden: true` under the SSID.
- With `renderer: networkd`, `wpa_supplicant` connects. The package `wpasupplicant` is in every image.

## VLAN

The parent interface must be in the same file.

```
network:
  version: 2
  ethernets:
    end0:
      dhcp4: true
  vlans:
    vlan10:
      id: 10
      link: end0
      addresses: [10.0.10.2/24]
```

## Bridge

For virtual machines or containers on the LAN. The address moves from the port to the bridge.

```
network:
  version: 2
  ethernets:
    end0:
      dhcp4: false
  bridges:
    br0:
      interfaces: [end0]
      dhcp4: true
```

The DHCP server can give `br0` a new address. Tell the user before the change.

## Bond

```
network:
  version: 2
  ethernets:
    eth1: {}
    eth2: {}
  bonds:
    bond0:
      interfaces: [eth1, eth2]
      parameters:
        mode: active-backup
      dhcp4: true
```

Modes `802.3ad` (LACP) and `balance-*` need switch support. `active-backup` works with any switch.

## WireGuard tunnel

```
network:
  version: 2
  tunnels:
    wg0:
      mode: wireguard
      port: 51820
      key: "<private key of this host>"
      addresses: [10.8.0.2/24]
      peers:
        - keys:
            public: "<public key of the peer>"
          allowed-ips: [10.8.0.0/24]
          endpoint: "vpn.example.com:51820"
          keepalive: 25
```

Make keys: `[ ! -e privatekey ] && [ ! -e publickey ] && (umask 077; wg genkey > privatekey) && wg pubkey < privatekey > publickey`.
The umask makes `privatekey` mode `600` from the start. The command does nothing when one of the two files exists.
`allowed-ips: [0.0.0.0/0]` sends all traffic through the tunnel. That can cut the agent connection.

## Status and differences

```
sudo netplan status --all
sudo netplan status --diff
sudo netplan get all
```

`--diff` shows where the running system differs from the netplan files.

Reference: https://netplan.readthedocs.io/en/stable/netplan-yaml/
