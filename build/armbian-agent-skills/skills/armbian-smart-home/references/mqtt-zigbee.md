# Mosquitto MQTT broker and Zigbee2MQTT on Armbian

Checked with Mosquitto 2.0 on Debian trixie, Ubuntu noble and Ubuntu resolute.
On Home Assistant Supervised, use the broker and Zigbee2MQTT add-ons in the web interface, not this page.

## Rules

- Never publish to a topic of a real device (relay, heater, lock, door) without the user's yes. Use a topic under `test/` for tests.
- Never set `allow_anonymous true` on a listener that the LAN or the internet can reach.
- Never forward port 1883 to the internet. Remote access: `/usr/share/armbian-agent-skills/armbian-network/references/vpn.md`.
- The agent does not see or type passwords. The user runs `mosquitto_passwd` in a terminal.

## Install and state

```
sudo apt install mosquitto mosquitto-clients
systemctl is-active mosquitto
sudo ss -tlnp | grep mosquitto
sudo tail -20 /var/log/mosquitto/mosquitto.log
```

| Path | Content |
|---|---|
| `/etc/mosquitto/mosquitto.conf` | Package file. Do not edit. It includes `/etc/mosquitto/conf.d`. |
| `/etc/mosquitto/conf.d/*.conf` | Your settings |
| `/var/lib/mosquitto/` | Retained messages and sessions (`persistence true`) |
| `/var/log/mosquitto/mosquitto.log` | Log |
| `/usr/share/doc/mosquitto/examples/mosquitto.conf` | All options with comments. `man mosquitto.conf` |

After install, with no `listener` line, the broker listens on localhost only and accepts clients without a password.
That is enough for programs on the same host that use the host network.

## Users and a LAN listener

1. The user creates the password file. The command asks for the password two times.
   `-c` creates the file and overwrites an old one. Use it for the first user only.

```
sudo mosquitto_passwd -c /etc/mosquitto/passwd homeassistant
sudo mosquitto_passwd /etc/mosquitto/passwd zigbee2mqtt
sudo chown mosquitto: /etc/mosquitto/passwd
sudo chmod 600 /etc/mosquitto/passwd
```

   Delete a user: `sudo mosquitto_passwd -D /etc/mosquitto/passwd <user>`.
   `mosquitto_passwd` prints a warning that the owner is not root. The broker wants the owner `mosquitto`. Keep `mosquitto`.
   Do not use the option `-b`: it takes the password on the command line.

2. Create `/etc/mosquitto/conf.d/local.conf`. Replace `192.168.1.10` with the LAN address of the board (`hostname -I`):

```
listener 1883 127.0.0.1
listener 1883 192.168.1.10
allow_anonymous false
password_file /etc/mosquitto/passwd
```

   Leave the second `listener` line out if only this host uses the broker.

3. Restart and check. Ask first if devices use the broker now: they lose the connection for a moment.

```
sudo systemctl restart mosquitto
systemctl is-active mosquitto
sudo ss -tlnp | grep 1883
sudo tail -20 /var/log/mosquitto/mosquitto.log
```

| Log message | Cause |
|---|---|
| `Error: Cannot assign requested address` | The address in a `listener` line is not on this board, or the network was not up yet. Use a fixed address. |
| `Error: Address already in use` | Another broker uses port 1883, for example a container. |
| `Unable to open pwfile` | Wrong path or owner of the password file |
| `not authorised` at a client | Wrong user or password, or no user with `allow_anonymous false` |

A change of passwords needs `sudo systemctl reload mosquitto`.

## Test

Do not put a password on the command line. Put the login in an options file of your user.
Create the files with mode 600 before you write the password:

```
mkdir -p ~/.config
(umask 077; touch ~/.config/mosquitto_sub ~/.config/mosquitto_pub)
chmod 600 ~/.config/mosquitto_sub ~/.config/mosquitto_pub
```

One option per line:

```
# ~/.config/mosquitto_sub  and  ~/.config/mosquitto_pub
-h 127.0.0.1
-u homeassistant
-P <password>
```

```
mosquitto_sub -t 'test/#' -v -C 1 -W 10 &
mosquitto_pub -t test/hello -m 1
```

- `-C 1` stops after one message. `-W 10` stops after 10 seconds.
- Watch all traffic (read-only): `mosquitto_sub -t '#' -v`. Stop with Ctrl+C.
- `-r` at `mosquitto_pub` stores a retained message. Devices get it again at each connect. Do not use it for tests.

## Who reaches the broker

| Client | Broker address |
|---|---|
| Program on the host, or a container with `--network=host` | `127.0.0.1` |
| Container on a Docker bridge (`lsio`, compose default) | The LAN address of the board. `127.0.0.1` is the container itself. |
| Sensor or plug on the LAN | The LAN address of the board |

The host firewall applies to Mosquitto. Allow port 1883 from the LAN only:
`/usr/share/armbian-agent-skills/armbian-security/references/firewall.md`.
Login and messages on port 1883 are not encrypted. For TLS, read `/usr/share/doc/mosquitto/README-letsencrypt.md` and `man mosquitto.conf`.

## Zigbee2MQTT

armbian-config has no Zigbee2MQTT module. Debian and Ubuntu have no package. Use the upstream container.
Read https://www.zigbee2mqtt.io/guide/installation/02_docker.html first: the example below follows it and upstream can change it.

Needs: Docker (`/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`), a broker, and the by-id path of the stick:

```
ls -l /dev/serial/by-id/
```

`/armbian/zigbee2mqtt/compose.yaml`:

```
services:
  zigbee2mqtt:
    container_name: zigbee2mqtt
    image: ghcr.io/koenkk/zigbee2mqtt
    restart: unless-stopped
    volumes:
      - ./data:/app/data
      - /run/udev:/run/udev:ro
    ports:
      - "127.0.0.1:8080:8080"
    environment:
      - TZ=Europe/Berlin
    devices:
      - /dev/serial/by-id/<id-of-your-stick>:/dev/ttyACM0
```

The page controls devices. `127.0.0.1:8080:8080` keeps it on this board: use an SSH tunnel to open it.
This holds from Docker Engine 28.0.0. Older engines let hosts on the same LAN reach a port published to `127.0.0.1`.
Check before the start: `sudo docker version --format '{{.Server.Version}}'`. Older than 28.0.0: update Docker first.
For the LAN, after the user's yes, replace `127.0.0.1` with the LAN address of the board. Never use a public address.

```
cd /armbian/zigbee2mqtt
sudo docker compose up -d
sudo docker compose logs --tail 50
```

- First start: the setup page (onboarding) opens on port 8080: `http://127.0.0.1:8080` on the board or through the SSH tunnel.
  Zigbee2MQTT starts after the user completes it.
- Broker address in the setup: the LAN address of the board, with the user from the password file. The container is on a bridge.
- Settings and the network database are in `/armbian/zigbee2mqtt/data`. Back it up before each update: without it, pair all devices again.
- The web page on port 8080 controls all devices. Check in the upstream documentation how to protect it. Keep it on the LAN.
- Update: `sudo docker compose pull`, then `sudo docker compose up -d`.
- Home Assistant finds the devices through its MQTT integration. Set the same broker there.
- A stick used by Zigbee2MQTT cannot serve another Zigbee integration at the same time.
- Bad range or devices that drop: a 50 cm USB extension cable and a USB 2 port. Upstream page:
  https://www.zigbee2mqtt.io/advanced/zigbee/02_improve_network_range_and_stability.html

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Mosquitto: `man mosquitto.conf`, `man mosquitto_passwd`, https://mosquitto.org/documentation/authentication-methods/
- Zigbee2MQTT: https://www.zigbee2mqtt.io/guide/getting-started/, https://www.zigbee2mqtt.io/guide/installation/02_docker.html
