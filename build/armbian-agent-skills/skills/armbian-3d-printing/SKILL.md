---
name: armbian-3d-printing
description: 3D printer host on Armbian - the choice between the Klipper stack (Klipper, Moonraker, Mainsail or Fluidd, installed with KIAUH) and OctoPrint (armbian-config module_octoprint container), Armbian printer boards (BigTreeTech CB1 and CB2, Makerbase MKS-PI and KLIPAD50, QIDI, Sovol, Recore, Fly-C5), the printer MCU on USB, UART or CAN bus (/dev/serial/by-id, dialout group, can0, can-utils), printer webcam, systemd services and logs (klipper.service, moonraker.service, klippy.log, moonraker.log), printer.cfg and the printer_data folder, config backups, MCU firmware flashing rules. Use when the user asks to install Klipper, Moonraker, Mainsail, Fluidd, KlipperScreen or OctoPrint, says the printer does not connect, "mcu unable to connect", "printer is not ready", Klipper does not start, cannot find the serial port or CAN device, asks where printer.cfg or klippy.log is, wants a camera for the printer, or wants to flash or update printer firmware.
---

# Armbian 3D printing

Run a 3D printer host on Armbian: Klipper stack or OctoPrint.
Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.

## Safety rules

A printer has heaters and motors. A wrong command can cause fire or damage.

1. Never start a print, heat a heater or move an axis without the user's yes.
2. Never send G-code or call a printer API that changes state without the user's yes.
3. Never flash or build MCU firmware without the user's yes. A wrong flash can brick the MCU board.
4. Ask before you restart `klipper.service` or `moonraker.service`. A restart during a print destroys the print.
5. Ask before you edit `printer.cfg`. Make a backup first (section 9).
6. Never change pins, heater limits or `max_temp` values on your own. The user decides them.
7. Ask before a reboot or power off. Check first that no print runs.

Read-only work is safe: logs, service state, device lists, configuration files.

## 1. State of this machine

```
cat /etc/armbian-release
systemctl list-units --all 'klipper*' 'moonraker*' 'crowsnest*' 'KlipperScreen*' nginx.service
ls -d ~/klipper ~/moonraker ~/printer_data ~/kiauh 2>/dev/null
command -v docker && sudo docker ps -a --filter name=octoprint
ls -l /dev/serial/by-id/ 2>/dev/null
ip -brief link show type can
```

Klipper runs as a normal user. `~` must be the home of that user. Find the user:
`systemctl show -p User klipper.service`.

## 2. Choose the software

| | Klipper stack | OctoPrint |
|---|---|---|
| Parts | Klipper (host), Moonraker (API), Mainsail or Fluidd (web interface) | OctoPrint (web interface and G-code sender) |
| MCU firmware | Klipper firmware. The user must flash the printer MCU. | The firmware that the printer has (for example Marlin). No flash. |
| Install on Armbian | KIAUH script, in the home of a normal user | `armbian-config` module, a Docker container |
| Distribution package | No | No |
| Architectures | The ones that the upstream scripts support | `arm64` and `x86-64` (module limit) |
| Web port | 80 (nginx, KIAUH default), Moonraker API 7125 | 7981 |

- The printer already runs Klipper firmware: use the Klipper stack.
- The user wants no firmware change: use OctoPrint.
- OctoPrint can also drive Klipper. Upstream page: https://www.klipper3d.org/OctoPrint.html.
- Do not connect both to the same printer at the same time. One serial port has one user.

## 3. Printer boards in Armbian

Some boards are made for printers. Armbian has a configuration for them:

| Board ID | Hardware |
|---|---|
| `bigtreetech-cb1` | BigTreeTech CB1, Allwinner H616 |
| `bigtreetech-cb2` | BigTreeTech CB2, Rockchip RK3566 |
| `mkspi` | Makerbase MKS-PI and MKS-SKIPR, Rockchip RK3328 |
| `mksklipad50` | Makerbase KLIPAD50, Rockchip RK3328 |
| `qidi-x6` | QIDI X-6 and X-7 boards in QIDI printers, Rockchip RK3328 |
| `sovol-zero`, `sovol-sv08`, `sovol-sv08-max` | Sovol printer hosts, Allwinner H616 |
| `recore` | Recore, Allwinner A64 |
| `mellowflyc5` | Mellow Fly-C5, Allwinner H618 |

All boards and their support level:

```
grep -iE 'bigtreetech|makerbase|sovol|recore|mellow' /usr/share/armbian-agent-skills/armbian-boards/references/boards.tsv | cut -f1-5
```

Board facts, images and support levels: `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`.
Any other Armbian board with USB can also be a printer host.
An Armbian image has no printer software. Install it as the next sections show.
The image of the printer vendor has the vendor's configuration. Ask the user to save `printer.cfg` from it first.

## 4. Klipper stack with KIAUH

Klipper, Moonraker, Mainsail and Fluidd are not distribution packages. Upstream installs them from git.
KIAUH is the install helper that most users use. The only official source is https://github.com/dw-0/kiauh.

- KIAUH is a menu program. The agent cannot use the menu. The user runs it in a terminal.
- KIAUH must not run as root. It asks for the `sudo` password when it needs root.
- KIAUH needs Python 3.8 or higher and `git`.
- Read the KIAUH README for the supported distributions before the install.

The user runs, as the normal user that will own the printer:

```
sudo apt-get update && sudo apt-get install git -y
cd ~ && git clone https://github.com/dw-0/kiauh.git
./kiauh/kiauh.sh
```

Install in this order: Klipper, Moonraker, then Mainsail or Fluidd. KlipperScreen and Crowsnest are optional.

KIAUH puts the configuration in `~/printer_data/config/` and the logs in `~/printer_data/logs/`.
For all paths that KIAUH creates, more than one printer, the port 80 check and `printer.cfg`, read
`/usr/share/armbian-agent-skills/armbian-3d-printing/references/kiauh.md`.

## 5. OctoPrint with armbian-config

```
sudo armbian-config --api module_docker status
sudo armbian-config --api module_octoprint install
sudo armbian-config --api module_octoprint status          # exit code 0: installed
```

- Docker must be installed first: `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.
- Web interface: `http://<ip>:7981`. Container name: `octoprint`. Data folder: `/armbian/octoprint`.
- `remove` keeps the data folder. `purge` deletes it: ask first.
- The module does not pass the printer serial port to the container. OctoPrint then finds no port.
- For the fix, the webcam and the logs, read
  `/usr/share/armbian-agent-skills/armbian-3d-printing/references/octoprint.md`.

## 6. Connect the printer MCU

### USB

```
ls -l /dev/serial/by-id/
ls -l /dev/serial/by-path/
sudo dmesg | grep -iE 'ttyACM|ttyUSB|cdc_acm|ch341|cp210|ftdi' | tail -20
lsusb
```

- Use the `/dev/serial/by-id/...` name in `printer.cfg`, section `[mcu]`, key `serial:`. It stays the same after a reboot.
- If two boards have the same `by-id` name, use the `/dev/serial/by-path/...` name.
- No device after plugging: check the cable (some USB cables carry power only) and `dmesg`.
- Permission: the device belongs to the group `dialout`. Check and fix:

```
stat -c '%U %G %a' /dev/ttyACM0
id
sudo usermod -aG dialout,tty <user>
```

The new group works after the next login, or after a restart of the service.

### UART on the board pins

Printer boards often wire the MCU to a UART of the host. The device is `/dev/ttyS<n>` or `/dev/ttyAMA<n>`.

- The serial console of Armbian can use the same UART. Check: `grep -o 'console=[^ ]*' /proc/cmdline`.
- To free that UART or to enable another one with an overlay, read section 5 of
  `/usr/share/armbian-agent-skills/armbian-hardware/SKILL.md`. It changes boot settings: ask first.
- A UART has no `by-id` name. Use the `/dev/ttyS<n>` name in `serial:`. Set `baud:` to the value of the MCU firmware.
- The UART pins of the host are 3.3 V. Never connect 5 V signals.

## 7. CAN bus

Toolhead boards often use CAN. The host needs a CAN interface: a USB to CAN adapter, an MCU in
"USB to CAN bridge mode", or a CAN controller of the board. Read-only checks:

```
ip -details link show type can
sudo dmesg | grep -iE 'can|gs_usb' | tail -20
```

For the interface setup, the node search (`canbus_uuid`) and `candump`, read
`/usr/share/armbian-agent-skills/armbian-3d-printing/references/canbus.md`.

## 8. Services, logs and problems

```
systemctl status klipper.service moonraker.service --no-pager
journalctl -u klipper.service -b --no-pager | tail -50
tail -n 100 ~/printer_data/logs/klippy.log
tail -n 100 ~/printer_data/logs/moonraker.log
curl -s http://localhost:7125/printer/info
curl -s http://localhost:7125/server/info
sudo tail -n 30 /var/log/nginx/mainsail-error.log
```

`/printer/info` gives `state` (`ready`, `startup`, `shutdown`, `error`) and `state_message`. Both `curl` calls are read-only.
The nginx log of Fluidd is `/var/log/nginx/fluidd-error.log`.

Restart, after the user's yes and with no print in progress:

```
sudo systemctl restart klipper.service
sudo systemctl restart moonraker.service
```

| Symptom | Check |
|---|---|
| "mcu 'mcu': Unable to connect" in `klippy.log` | `serial:` in `printer.cfg` against `ls /dev/serial/by-id/`. Group `dialout`. Another program on the port (OctoPrint, a serial console). |
| MCU protocol or version error after a Klipper update | Host and MCU firmware differ. The user must flash the MCU (section 10). |
| "Printer is not ready", state `error` | `state_message` and the end of `klippy.log` name the bad line of `printer.cfg`. |
| Web interface: no connection to Moonraker | `systemctl status moonraker.service`, `moonraker.log`, port 7125. |
| Web page does not open | `systemctl status nginx.service`, `sudo ss -tlnp`, the nginx error log. |
| "Timer too close", lost communication | Host overload or low power. `armbianmonitor -m`, `dmesg`. See `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md`. |
| Serial device disappears | USB cable, power supply, `sudo dmesg | tail -30`. |

After an edit of `printer.cfg`, Klipper reads it at a restart. The G-code commands `RESTART` and
`FIRMWARE_RESTART` in the web interface do the same. The user sends them.

## 9. Backups

Back up before each change, update or reinstall. The configuration folder holds all printer settings.

```
tar -czf ~/printer_config-$(date +%F).tar.gz -C ~/printer_data config
tar -tzf ~/printer_config-$(date +%F).tar.gz | head
```

- Copy the archive to another machine. An SD card can fail.
- The Moonraker database (print history, web interface settings) is in `~/printer_data/database`. Copy it while Moonraker is stopped.
- OctoPrint: copy `/armbian/octoprint` while the container is stopped (`sudo docker stop octoprint`). Ask first.
- KIAUH has its own backup menu. It writes to `~/kiauh_backups`.

## 10. MCU firmware

Klipper needs its own firmware on the printer MCU. The steps differ for each MCU board and bootloader.
Do not guess them. A wrong setting can brick the board.

1. Ask the user first. Explain that the old firmware is replaced.
2. Read the documentation of the MCU board vendor and https://www.klipper3d.org/Installation.html.
3. Bootloaders and SD card updates: https://www.klipper3d.org/Bootloaders.html, https://www.klipper3d.org/SDCard_Updates.html.
4. The build runs in `~/klipper` with `make menuconfig` and `make`. The user chooses the menu values.
5. Stop Klipper before a flash. No print may run.

OctoPrint with the firmware of the printer vendor needs no flash.
Klipper can also use the host GPIO as an MCU (unit `klipper-mcu.service`). It needs a build: ask first.
Guide, written for the Raspberry Pi: https://www.klipper3d.org/RPi_microcontroller.html.

## 11. Webcam

```
sudo apt install v4l-utils
v4l2-ctl --list-devices
v4l2-ctl -d /dev/video0 --list-formats-ext
```

- Klipper stack: Crowsnest is the webcam service of Mainsail. Install it from the KIAUH menu.
  It is not a distribution package. Documentation: https://crowsnest.mainsail.xyz.
- OctoPrint: the container streams `/dev/video0`. Read
  `/usr/share/armbian-agent-skills/armbian-3d-printing/references/octoprint.md`.
- Camera not found, wrong node or format: section "Cameras and webcams" of
  `/usr/share/armbian-agent-skills/armbian-desktop-media/SKILL.md`.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `software/octoprint.md`, `software/printing.md`, `software/docker.md`
- This machine: `/usr/lib/armbian-config/*.sh` (function `module_octoprint`), `~/klipper/docs/`, `~/moonraker/docs/`
- Forum: https://forum.armbian.com/forum/203-software-applications-userspace/
- Klipper: https://www.klipper3d.org, https://www.klipper3d.org/FAQ.html
- Moonraker: https://moonraker.readthedocs.io
- KIAUH: https://github.com/dw-0/kiauh
- Mainsail: https://docs.mainsail.xyz. Fluidd: https://docs.fluidd.xyz
- OctoPrint: https://docs.octoprint.org, https://github.com/OctoPrint/octoprint-docker
