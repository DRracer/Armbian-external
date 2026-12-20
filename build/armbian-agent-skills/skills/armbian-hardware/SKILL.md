---
name: armbian-hardware
description: Board hardware and I/O on Armbian - device tree overlays (armbian-config, armbianEnv.txt overlays= and user_overlays=, armbian-add-overlay), GPIO with libgpiod (gpioinfo, gpioget, gpioset), I2C, SPI, UART and serial console, PWM, 1-Wire, LEDs, fans and temperatures, RTC, watchdog, USB and PCIe devices, NVMe link, Wi-Fi and Bluetooth firmware (armbian-firmware), kernel modules, device tree inspection, board pinouts and schematics. Use when the user asks to enable a bus or pin, connect a sensor, display, HAT or RTC, read or set a GPIO, use a serial port, control an LED or fan, find why a device or chip is not detected, or asks for the pinout of the board.
---

# Armbian hardware and I/O

Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.

Ask the user before you:

- change `/boot/armbianEnv.txt`, `/boot/firmware/config.txt` or overlays (a bad change can stop the boot),
- change the kernel, boot loader or firmware packages,
- reboot,
- set a GPIO line as output. A pin that drives against another output can damage the board.

Board pins work at 3.3 V on most boards, 1.8 V on some. Never connect 5 V to a GPIO pin.

## 1. Know the board

```
. /etc/armbian-release; echo "$BOARD $BOARD_NAME $LINUXFAMILY $BRANCH"
uname -r
tr -d '\0' < /proc/device-tree/model; echo
tr '\0' ' ' < /proc/device-tree/compatible; echo
cat /proc/cmdline
```

x86 machines have no device tree: `sudo dmidecode -t system` and `lspci`, `lsusb` describe them.

Pinout and schematic of the board (if Armbian has them):

- Pinout image: `https://cache.armbian.com/board-pinouts/<BOARD>.png`
- Schematic PDF: `https://cache.armbian.com/board-schematics/<BOARD>.pdf`
- Which boards have them, install notes and the board forum section:
  `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`

Never guess a pin number. Take it from the pinout, the schematic, or `gpioinfo` line names.

## 2. Device tree overlays

On ARM and RISC-V boards, the device tree enables buses (I2C, SPI, UART, PWM). Many buses are off by default.
An overlay switches one on at boot.

```
sudo armbian-config --api module_devicetree_overlays show                      # enabled now
ls /boot/dtb/overlay/ /boot/dtb/*/overlay/ 2>/dev/null | head -50              # available files
grep -E '^(overlay_prefix|overlays|user_overlays|fdtfile)=' /boot/armbianEnv.txt
```

Enable or disable overlays only after the user's yes. `i2c1` and `uart3` are example names:

```
sudo armbian-config --api module_devicetree_overlays install overlays=i2c1,uart3
sudo armbian-config --api module_devicetree_overlays remove overlays=uart3
```

- Names in `overlays=` have no prefix and no `.dtbo`. The boot script adds `overlay_prefix`:
  file `rockchip-i2c1.dtbo` with `overlay_prefix=rockchip` is `i2c1`.
- `install` checks every name against the available files and rejects the whole list if one name is unknown.
  It keeps the old file as `armbianEnv.txt.bak`.
- A reboot applies overlays. Ask first. Check after the reboot (section 3).
- Raspberry Pi images use `dtoverlay=` lines in `/boot/firmware/config.txt`. The module manages its own block there.

Own overlay from a `.dts` source: `sudo armbian-add-overlay my-sensor.dts`. It compiles the file to
`/boot/overlay-user/my-sensor.dtbo` and adds `my-sensor` to `user_overlays=`.

Overlay parameters, README files, decoding a `.dtbo`, boot errors:
`/usr/share/armbian-agent-skills/armbian-hardware/references/overlays.md`.

## 3. Check that a device exists

```
ls /dev/i2c-* /dev/spidev* /dev/ttyS* /dev/ttyAMA* /dev/ttyAML* /dev/gpiochip* 2>/dev/null
ls /sys/class/pwm/ /sys/class/leds/ /sys/class/rtc/ /sys/class/hwmon/ 2>/dev/null
sudo dmesg | grep -iE 'i2c|spi|uart|tty|pwm|overlay|firmware' | tail -40
```

U-Boot prints overlay errors on the serial console only ("Error applying DT overlays, restoring original DT").
Then no overlay is active. Check the names and the `overlay_prefix`.

## 4. GPIO, I2C, SPI, UART, PWM

| Interface | Tool | Package |
|---|---|---|
| GPIO | `gpiodetect`, `gpioinfo`, `gpioget`, `gpioset`, `gpiomon` | `gpiod` |
| I2C | `i2cdetect`, `i2cget`, `i2cset`, `i2cdump` | `i2c-tools` |
| SPI | `/dev/spidevB.C`, `spi-config`, `spi-pipe` | `spi-tools` |
| UART | `picocom`, `minicom`, `tio` | same names |
| PWM | `/sys/class/pwm/pwmchipN/` | - |
| Python | `gpiod`, `smbus2`, `spidev` modules | `python3-libgpiod`, `python3-smbus2`, `python3-spidev` |

GPIO tool syntax differs between releases. Check the version first: `gpiodetect --version`.

| Release | libgpiod | Read line 17 of chip 3 | Set it to 1 |
|---|---|---|---|
| Debian trixie, Ubuntu resolute | v2 | `gpioget -c gpiochip3 17` | `gpioset -c gpiochip3 17=1` (stays until Ctrl+C; `-z` detaches) |
| Ubuntu noble | v1 | `gpioget gpiochip3 17` | `gpioset gpiochip3 17=1` (exits at once; `--mode=wait` holds) |

Other commands, chip and line numbers, I2C, SPI, UART, PWM and 1-Wire details:
`/usr/share/armbian-agent-skills/armbian-hardware/references/buses.md`.

`gpioget` makes the line an input. Do not read a line that drives a device. v2: `gpioget --as-is` keeps the direction.
Chip numbers depend on the driver order. Find the chip by its label in `gpiodetect`.
`/sys/class/gpio` is deprecated and often disabled. Use libgpiod.
Access without root: the first-login user is in the groups `gpio`, `i2c`, `spi`, `dialout` if they exist.
If `/dev/gpiochip*` belongs to `root` only, use `sudo`.

## 5. Serial console and UART

- The serial console of the board uses one UART. Find it: `grep -o 'console=[^ ]*' /proc/cmdline`.
  Examples: `ttyS2,1500000` (many Rockchip boards), `ttyS0,115200` (Allwinner), `ttyAML0,115200` (Amlogic).
- To use that UART for a device, stop the console: set `console=display` in `/boot/armbianEnv.txt` and
  disable the login on it: `sudo systemctl disable --now serial-getty@<tty>.service`. `<tty>` is the device
  from `/proc/cmdline`, for example `ttyS2`. Ask first, reboot.
- Other UARTs need an overlay, for example `uart3`.
- USB serial adapters: `/dev/ttyUSB0` or `/dev/ttyACM0`. Check `dmesg | tail` after plugging.

## 6. LEDs, fans, temperatures, RTC, watchdog

```
ls /sys/class/leds/
cat /sys/class/leds/<led>/trigger                 # active trigger in [ ]
echo heartbeat | sudo tee /sys/class/leds/<led>/trigger
echo none | sudo tee /sys/class/leds/<led>/trigger; echo 0 | sudo tee /sys/class/leds/<led>/brightness
```

`armbian-led-state.service` saves LED settings at shutdown to `/etc/armbian-leds.conf` and restores them at boot.
A change by hand stays after a clean reboot.

Temperatures: `cat /sys/class/thermal/thermal_zone*/type /sys/class/thermal/thermal_zone*/temp` (milli-degrees C),
or `sensors` (package `lm-sensors`). Fans, RTC, watchdog, CPU frequency details:
`/usr/share/armbian-agent-skills/armbian-hardware/references/devices.md`.
Monitoring over time: `/usr/share/armbian-agent-skills/armbian-monitoring/SKILL.md`.

## 7. USB, PCIe, NVMe

```
lsusb; lsusb -t                    # devices and speed per port (480M, 5000M)
sudo lspci -nnk                    # PCIe devices and their drivers
sudo lspci -vv | grep -E 'LnkCap|LnkSta'   # PCIe link speed and width
sudo dmesg | grep -iE 'usb|pcie|nvme' | tail -30
```

- A device with no `Kernel driver in use` line has no driver. Search the ID `vvvv:dddd` with `modinfo` aliases or on the web.
- NVMe not found: check the PCIe link in `dmesg`, the power supply, and the board notes. Some boards need an overlay or a kernel branch.
- USB disks drop off under load: often low power. See `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`.

## 8. Wi-Fi, Bluetooth and other firmware

Many chips need a firmware file from `/lib/firmware`. A missing file shows in the kernel log:

```
sudo dmesg | grep -iE 'firmware|direct firmware load|brcmf|rtw|ath|mt7' | tail -20
dpkg -l | grep -E 'armbian-firmware|linux-firmware|firmware-'
```

| Package | Content |
|---|---|
| `armbian-firmware` | Default on Armbian. Firmware for common board chips. |
| `armbian-firmware-full` | All firmware. Larger. Replaces `armbian-firmware`. |

Both conflict with `linux-firmware` and some Debian `firmware-*` packages. Install one of them:
`sudo apt install armbian-firmware-full`. A reboot or a driver reload loads the new file. Ask first.

`module_armbian_firmware` in armbian-config changes the kernel, not these packages. See the `armbian` skill.
Network setup after the chip works: `/usr/share/armbian-agent-skills/armbian-network/SKILL.md`.

## 9. Kernel modules

```
lsmod | grep <name>
modinfo <name>
sudo modprobe <name>                                  # load now
echo <name> | sudo tee /etc/modules-load.d/<name>.conf   # load at boot
echo 'blacklist <name>' | sudo tee /etc/modprobe.d/blacklist-<name>.conf
ls /lib/modules/$(uname -r)/kernel/drivers/
zgrep CONFIG_<OPTION> /proc/config.gz 2>/dev/null || grep CONFIG_<OPTION> /boot/config-$(uname -r)
```

A driver that is not in this kernel: another branch may have it (`armbian` skill, kernel section).
Out-of-tree drivers (DKMS) need headers: `sudo armbian-config --api module_headers install`.

## 10. Inspect the device tree

```
sudo apt install device-tree-compiler
dtc -I fs -O dts /proc/device-tree 2>/dev/null > /tmp/live.dts     # the tree the kernel uses now
grep -n 'status = "disabled"' /tmp/live.dts | head
dtc -I dtb -O dts /boot/dtb/<fdtfile> > /tmp/board.dts
```

`fdtfile=` in `/boot/armbianEnv.txt` names the board device tree. Edit a device tree only as a last resort:
`module_devicetree_edit edit` opens an editor in a terminal. Prefer an overlay.

## 11. Problems

| Symptom | Check |
|---|---|
| Device works on the vendor image, not on Armbian | Kernel branch, overlay, firmware. `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md` |
| `i2cdetect` shows no address | Overlay on? Right bus number? Wiring, pull-ups, 3.3 V supply. |
| `gpioset` has no effect | Pin used by another function (`gpioinfo` shows `[used]` and the consumer). Wrong chip or line. |
| Random reboots, USB drops | Power supply. `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md` |
| No HDMI or display | `/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md` |

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `config/kernel.md` (overlays, device tree editor, boot environment), `user-guide/troubleshooting.md`
- Forum: board sections, for example https://forum.armbian.com/forum/175-rockchip/, https://forum.armbian.com/forum/173-allwinner-sunxi/, https://forum.armbian.com/forum/172-amlogic-meson/
- Overlay sources in the build framework: https://github.com/armbian/build/tree/main/patch/kernel/archive (`*/overlay/`)
- Kernel: https://docs.kernel.org/userspace-api/gpio/index.html, https://docs.kernel.org/i2c/index.html, https://docs.kernel.org/devicetree/overlay-notes.html
- libgpiod: https://libgpiod.readthedocs.io
