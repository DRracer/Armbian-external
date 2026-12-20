---
name: armbian-smart-home
description: Home automation on an Armbian board - choose and install Home Assistant (Supervised with armbian-config module_haos, the Armbian Home Assistant image, or the plain container), openHAB, Domoticz and evcc with their ports and data folders, first access, backup of the configuration, Zigbee, Z-Wave and Thread USB sticks (stable /dev/serial/by-id path, pass the stick into a container), the MQTT broker Mosquitto with users and passwords, Zigbee2MQTT, Bluetooth and GPIO sensors, SD card wear, power loss, watchdog, device discovery (mDNS), firewall ports and safe remote access. Use when the user says smart home, home automation, Home Assistant, HA, hassio, supervised, openHAB, Domoticz, evcc, wallbox, MQTT, Mosquitto, Zigbee, Zigbee2MQTT, ZHA, Z-Wave, Thread, Matter, Zigbee stick or dongle not found, ttyUSB0, ttyACM0, sensor, relay, or asks how to reach the smart home from outside.
---

# Armbian smart home

Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.

## Rules

- Never switch a real device without the user's yes: relay, heater, lock, door, garage, valve, charger.
  This includes test messages on MQTT topics and service calls in the web interface.
- Ask before: `remove` or `purge` of an app, a reboot, a firewall change, a network change.
- Make a backup before each update or configuration change (section 5).
- Docker basics and the app table are in `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`. This skill does not repeat them.

## 1. State of this machine

```
uname -m
grep -E '^(BOARD|BRANCH|IMAGE_TYPE)=' /etc/armbian-release
grep VERSION_CODENAME /etc/os-release
sudo docker ps -a --format 'table {{.Names}}\t{{.Image}}\t{{.Status}}'
for m in module_haos module_openhab module_domoticz module_evcc; do sudo armbian-config --api $m status > /dev/null 2>&1 && echo "$m installed"; done
ls -l /dev/serial/by-id/ 2>/dev/null
df -h / /armbian 2>/dev/null
```

## 2. Choose the software

| Software | Good for | Module | Web port | Data folder |
|---|---|---|---|---|
| Home Assistant Supervised | Most devices and integrations, add-ons (upstream now says "apps") | `module_haos` | 8123 | `/armbian/haos` |
| openHAB | Rules and text configuration, Java based | `module_openhab` | 2080 (HTTP), 2443 (HTTPS) | `/armbian/openhab/conf`, `userdata`, `addons` |
| Domoticz | Small boards, low memory use | `module_domoticz` | 8780 (HTTP), 8443 (HTTPS) | `/armbian/domoticz` |
| evcc | Solar charging of an electric car, not a general hub | `module_evcc` | 7070 | `/armbian/evcc/evcc.yaml`, `/armbian/evcc/.evcc` |

Other ports from the modules: openHAB 5007 and 9123; evcc 8887, 9522/udp and 4712.
Install one hub. Two hubs that use the same radio stick do not work.

Install, check, update and remove work the same way for the three container apps:

```
sudo armbian-config --api module_openhab install
sudo armbian-config --api module_openhab status; echo $?      # 0: installed
sudo docker logs --tail 50 openhab
```

- Container names: `openhab`, `domoticz`, `evcc`. Images: `openhab/openhab:latest`, `domoticz/domoticz:stable`, `evcc/evcc:latest`.
- `remove` deletes the container and the image and keeps the data folder. `purge` also deletes the data folder. Ask first.
- Update: make a backup, then `remove`, then `install`.
- These three containers use the Docker bridge network `lsio`, not the host network. See section 9.

## 3. Home Assistant

| Way | What you get | When |
|---|---|---|
| Supervised, `module_haos` | Supervisor, add-ons, backups, updates in the web interface | Armbian with Debian (bookworm, trixie), 64-bit board |
| Armbian image with `-homeassistant` in the file name | The same Supervised install, already in the image | New install on a board |
| Home Assistant Container | One plain container. No add-ons. | Ubuntu, or a machine that runs many other containers |

Supervised install. Ask first: it changes the network setup and needs a reboot.

```
sudo armbian-config --api module_haos install
sudo armbian-config --api module_haos status; echo $?
systemctl is-active hassio-supervisor supervisor-fix
sudo ha core info
```

- It installs Docker and the packages `homeassistant-supervised` and `os-agent`.
- It switches netplan to NetworkManager. The network connection can drop.
- It adds AppArmor options to the kernel command line. A reboot is necessary. Without a terminal the module does not reboot.
- Upstream ended support for the Supervised method and for 32-bit ARM with release 2025.12. Armbian keeps its packages.
  Do not start a new install on `armv7l`.
- The Supervisor manages the whole system. Use a board that has this one job.
- `remove` keeps `/armbian/haos`. `purge` deletes it.

All install steps, limits, the image, the plain container command and more checks:
`/usr/share/armbian-agent-skills/armbian-smart-home/references/home-assistant.md`.

## 4. First access

| App | Address | First login |
|---|---|---|
| Home Assistant | `http://<ip>:8123` | The first visitor creates the owner account. Do it at once. |
| openHAB | `http://<ip>:2080` | The first visitor creates the administrator. |
| Domoticz | `http://<ip>:8780` | `admin` / `domoticz` (Armbian documentation). Change it at once. |
| evcc | `http://<ip>:7070` | The first visitor sets the admin password. |

Find the address: `hostname -I`. Port closed: `sudo ss -tlnp | grep <port>` and `sudo docker ps -a`.
An app that waits for its first visitor is open to everybody on the network. Finish the first login before any remote access.

## 5. Configuration and backup

| App | Configuration |
|---|---|
| Home Assistant Supervised | In the data folder (`/armbian/haos`, or the `data` key of `/etc/hassio.json`). Edit through the web interface or an editor add-on. |
| Home Assistant Container | `/armbian/homeassistant/configuration.yaml` (the folder you mounted on `/config`) |
| openHAB | `/armbian/openhab/conf` (text files), `/armbian/openhab/userdata` (state and settings from the web interface) |
| Domoticz | `/armbian/domoticz` |
| evcc | `/armbian/evcc/evcc.yaml`. The module creates it empty. `/armbian/evcc/.evcc` holds the database. |

Home Assistant Supervised: use its own backups. Settings > System > Backups in the web interface, or:

```
sudo ha backups new --name before-change
sudo ha backups list
sudo ha core check          # checks the configuration before a restart
```

Container apps: stop the container, copy the data folder, start the container. A copy of a running database can be broken.

```
sudo docker stop openhab
sudo rsync -aAXH /armbian/openhab/ /mnt/backup/openhab/
sudo docker start openhab
```

Keep a copy on another disk or machine. A backup on the same SD card does not help when the card fails.
More methods and restore: `/usr/share/armbian-agent-skills/armbian-storage/references/backup.md`.

## 6. Radio sticks: Zigbee, Z-Wave, Thread

Find the stick. All commands are read-only:

```
lsusb
ls -l /dev/serial/by-id/
sudo dmesg | grep -iE 'ttyUSB|ttyACM|cp210|ch34|ftdi|cdc_acm' | tail -20
udevadm info -q property -n /dev/ttyUSB0 | grep -E 'ID_VENDOR=|ID_MODEL=|ID_SERIAL='
```

- Use the `/dev/serial/by-id/usb-...` path everywhere. `/dev/ttyUSB0` and `/dev/ttyACM0` can change after a reboot or with a second stick.
- No entry in `/dev/serial/by-id/`: the kernel has no driver or the stick has no power. Read `dmesg`. Try another port or a powered hub.
  Driver and module checks: `/usr/share/armbian-agent-skills/armbian-hardware/SKILL.md`.
- `brltty` can take a serial stick away. If `dmesg` shows `brltty`, ask, then `sudo apt remove brltty`.
- One stick serves one program. Do not give the same stick to two containers.
- Radio noise: Zigbee2MQTT upstream advises a USB extension cable (50 cm is enough) and a USB 2 port in place of a USB 3 port.
  Keep the stick away from SSDs, Wi-Fi antennas and USB 3 devices.

How each app gets the stick:

| App | Method |
|---|---|
| Home Assistant Supervised | The Supervisor gives hardware to Home Assistant. Select the by-id path in the integration dialog. |
| Home Assistant Container | It runs `--privileged`. To pass one device only, upstream uses `devices:` in compose. |
| `module_domoticz` | It passes `/dev/ttyUSB0` only, and only if it exists at install time. Plug the stick in first, or `remove` and `install` again. A `/dev/ttyACM0` stick is not passed. |
| `module_openhab`, `module_evcc` | They pass no device. Use your own container with a device option. |
| Your own container | `--device /dev/serial/by-id/<id>:/dev/ttyACM0`, or `devices:` in `compose.yaml` |

A container that does not run as root needs the group of the device: `ls -l /dev/ttyUSB0` shows `dialout`.
Zigbee2MQTT upstream adds `group_add: [dialout]` for that case.
Z-Wave and Thread sticks: find and pass them the same way. For the software, read the upstream documentation of the hub first.

## 7. MQTT and Zigbee2MQTT

MQTT connects sensors, Zigbee2MQTT and the hub. The broker is Mosquitto: packages `mosquitto` and `mosquitto-clients`.

- Home Assistant Supervised: install the broker as an add-on in the web interface. Do not also install the host package: both want port 1883.
- Other setups: `sudo apt install mosquitto mosquitto-clients`. Local settings go in `/etc/mosquitto/conf.d/*.conf`.
- Never open a listener with `allow_anonymous true` on a LAN or public address. Never forward port 1883 to the internet.

Listener, users, password file, tests, and Zigbee2MQTT in a container:
`/usr/share/armbian-agent-skills/armbian-smart-home/references/mqtt-zigbee.md`.

## 8. Bluetooth, GPIO sensors and relays

- Bluetooth sensors and presence need a working controller on the host: `bluetoothctl list`, `rfkill list bluetooth`.
  No controller: firmware or driver. See `/usr/share/armbian-agent-skills/armbian-hardware/SKILL.md`, section 8.
- Home Assistant Container reaches BlueZ through D-Bus. Keep `-v /run/dbus:/run/dbus:ro` from the upstream command.
- The `module_openhab`, `module_domoticz` and `module_evcc` containers have no access to host Bluetooth.
- GPIO, I2C and 1-Wire sensors, pin numbers and voltage rules:
  `/usr/share/armbian-agent-skills/armbian-hardware/references/buses.md`.
- A GPIO pin cannot drive a relay coil or mains voltage. Use a relay board with a driver. Mains wiring is work for an electrician.
- Before you set an output line, ask the user what the line switches. A wrong pin can damage the board.

## 9. Network, discovery and firewall

- Discovery (mDNS, SSDP) works only on the same LAN segment and only with the host network.
  Home Assistant uses the host network. The openHAB, Domoticz and evcc modules use a bridge: add devices by IP address there.
- Give the board a fixed address (DHCP reservation in the router). Devices and apps on phones store it.
- Name `<hostname>.local` needs `avahi-daemon`: `systemctl is-active avahi-daemon`.
  List what the LAN announces: `avahi-browse -art` (package `avahi-utils`).
- Wi-Fi devices on a guest or IoT network cannot reach the board unless the router allows it.
- Docker publishes the ports of section 2 on all interfaces. ufw rules do not block them.
  Host-network services (Home Assistant on 8123, Mosquitto on 1883) follow the host firewall.
  Allow them from the LAN only. Ask first. Steps: `/usr/share/armbian-agent-skills/armbian-security/references/firewall.md`.

## 10. Remote access

Never forward a router port directly to 8123, 2080, 8780, 7070 or 1883. Choose one:

| Way | Read |
|---|---|
| VPN to the home network (WireGuard, ZeroTier). Best choice. | `/usr/share/armbian-agent-skills/armbian-network/references/vpn.md` |
| Reverse proxy with TLS and a domain name | `/usr/share/armbian-agent-skills/armbian-web/SKILL.md` |

Home Assistant refuses requests from a reverse proxy until `configuration.yaml` trusts it.
Read the `http` integration page (`use_x_forwarded_for`, `trusted_proxies`) in the upstream documentation first.
Turn on two-factor login in the hub before you open it to the internet.

## 11. Reliability

- SD card wear: history databases and logs write all the time. Put the system or the data on eMMC, SSD or NVMe.
  System: `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`, section 8.
  Data in `/armbian/` and Docker: `/usr/share/armbian-agent-skills/armbian-containers/references/apps.md`, "Move Docker data".
- Disk full stops the hub: `df -h / /armbian`, `sudo docker system df`.
- Power loss can break a database. Use a good power supply, a UPS for important setups, and regular backups to another machine.
- Under-voltage with a stick and a USB disk on one board: use a powered hub. Look at `sudo dmesg | grep -iE 'under-?voltage|over-?current|disconnect'`.
- Board hangs: enable the hardware watchdog. `/usr/share/armbian-agent-skills/armbian-hardware/references/devices.md`, "Watchdog". Ask first.
- The containers restart at boot and after a crash (`--restart=always`). Check after a reboot: `sudo docker ps -a`.
- Time must be correct for schedules and TLS: `timedatectl`.
- Safety devices (smoke, water, heating) must also work when the board is off. Do not make the hub their only control.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `software/home-assistant.md`, `software/openhab.md`, `software/domoticz.md`, `software/evcc.md`, `software/docker.md`
- Installed modules: `/usr/lib/armbian-config/*.sh` (search `module_haos`, `module_openhab`, `module_domoticz`, `module_evcc`)
- Image extension: https://github.com/armbian/build/blob/main/extensions/applications-ha.sh
- Forum: https://forum.armbian.com/forum/203-software-applications-userspace/
- Home Assistant: https://www.home-assistant.io/installation/linux/, https://www.home-assistant.io/common-tasks/os/, https://github.com/home-assistant/supervised-installer
- openHAB: https://www.openhab.org/docs/ . Domoticz: https://wiki.domoticz.com . evcc: https://docs.evcc.io/en
- Mosquitto: https://mosquitto.org/documentation/, `man mosquitto.conf`, `man mosquitto_passwd`
- Zigbee2MQTT: https://www.zigbee2mqtt.io/guide/installation/02_docker.html, https://www.zigbee2mqtt.io/advanced/zigbee/02_improve_network_range_and_stability.html
