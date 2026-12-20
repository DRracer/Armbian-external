# VPN on Armbian: WireGuard and ZeroTier

A VPN changes routes. A wrong route can cut the agent connection. Ask the user
before you start a tunnel on a remote machine.

## WireGuard with the system tools

`wireguard-tools` (`wg`, `wg-quick`) is in every Armbian image. The kernel module is in Armbian kernels.

Check:

```
modinfo wireguard | head -3
sudo wg show
```

Keys:

```
sudo sh -c 'umask 077; [ ! -e /root/wg-private.key ] && [ ! -e /root/wg-public.key ] && wg genkey > /root/wg-private.key && wg pubkey < /root/wg-private.key > /root/wg-public.key'
```

Option A, `wg-quick`: write `/etc/wireguard/wg0.conf` (mode `600`), then:

```
sudo wg-quick up wg0
sudo systemctl enable wg-quick@wg0
sudo wg-quick down wg0
```

Option B, netplan: a `tunnels:` entry with `mode: wireguard`. Example in
`/usr/share/armbian-agent-skills/armbian-network/references/netplan.md`.
Use one option per interface, not both.

A server needs the UDP port open in the firewall and forwarded on the router.
For the firewall, see `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.

## WireGuard container (armbian-config)

`module_wireguard` runs the `lscr.io/linuxserver/wireguard` image in Docker.
It installs Docker if needed. Data: `/armbian/wireguard/config/`. Port: 51820/UDP.

| Task | Command |
|---|---|
| Server with peers | `sudo armbian-config --api module_wireguard server laptop,phone` (ends with a peer menu: the user runs it in a terminal) |
| Status | `sudo armbian-config --api module_wireguard status` |
| Remove | `sudo armbian-config --api module_wireguard remove` |
| Remove with data | `sudo armbian-config --api module_wireguard purge` (ask first) |

- Peer names: letters and numbers only.
- `client` opens an editor for `client.conf`. `qrcode <peer>` waits for a key press.
  The user runs both in a terminal.
- Peer file: `/armbian/wireguard/config/peer_<name>/peer_<name>.conf`. It contains a private key.
  QR code for a phone: `sudo qrencode -t ansiutf8 < <peer file>` (package `qrencode`, standard images).
- For Docker itself, see `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.

## ZeroTier

`module_zerotier install` adds the repository `download.zerotier.com` and installs `zerotier-one`.

```
sudo armbian-config --api module_zerotier install
sudo armbian-config --api module_zerotier check
```

Join a network: run `zerotier-cli -h` first to see the commands of the installed version.
The usual command is `sudo zerotier-cli join <network-id>`. The network owner then
authorizes the node in the ZeroTier web console.

Other commands: `module_zerotier start`, `stop`, `enable`, `disable`, `status`, `remove`.
`remove` also deletes `/var/lib/zerotier-one` with the node identity. Ask first.

## Sources

- https://docs.armbian.com/software/wireguard/, https://docs.armbian.com/software/zerotier/
- https://www.wireguard.com/quickstart/, `man wg`, `man wg-quick`
- https://docs.zerotier.com/
