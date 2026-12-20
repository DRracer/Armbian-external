# GPIO, I2C, SPI, UART, PWM and 1-Wire on Armbian

Enable the bus with an overlay first: `/usr/share/armbian-agent-skills/armbian-hardware/references/overlays.md`. Then check the device node.
Ask the user before you drive an output pin or write to a device.

## GPIO with libgpiod

Package `gpiod`. Version: `gpiodetect --version`. v1 on Ubuntu noble, v2 on Debian trixie and Ubuntu resolute.

Read-only:

```
gpiodetect                       # chips: gpiochip0 [name] (lines)
gpioinfo                         # all lines, names, used or unused, consumer
gpioinfo -c gpiochip3            # one chip, v2
gpioinfo gpiochip3               # one chip, v1
```

`gpioget` makes the line an input. Do not read a line that drives a device (a relay, a reset pin, a
power switch): its state can change. On v2, `gpioget --as-is` keeps the direction. v1 has no such option:
on v1, read only lines that `gpioinfo` shows as `input`. An unused line can still be an output.

v2 commands:

```
gpioinfo PIN_7                                  # find a line by name (if the device tree names lines)
gpioget -c gpiochip3 17                         # read; prints "17"=active or inactive; sets input
gpioget --as-is -c gpiochip3 17                 # read, keep the direction
gpioget --numeric -c gpiochip3 17               # prints 0 or 1
gpioset -c gpiochip3 17=1                       # set; holds until Ctrl+C
gpioset -z -c gpiochip3 17=1                    # set and detach; kill the process to release
gpioset -t 500ms -c gpiochip3 17=1              # toggle every 500 ms
gpiomon -c gpiochip3 17                         # print edges
gpioget -b pull-up -c gpiochip3 17              # read with pull-up
```

v1 commands:

```
gpiofind PIN_7                                  # find a line by name
gpioget gpiochip3 17
gpioset gpiochip3 17=1                          # sets, then exits: the line can fall back
gpioset --mode=wait gpiochip3 17=1              # holds until Enter
gpioset --mode=time --sec=5 gpiochip3 17=1
gpiomon gpiochip3 17
gpioget -B pull-up gpiochip3 17
```

A line keeps its value only while the process that set it runs. For a permanent state, use a systemd
service that runs `gpioset` (v2 without `-z`), or a device tree overlay (`gpio-hog`, `gpio-leds`).

### Pin name to chip and line

| SoC family | Pin name | Chip | Line |
|---|---|---|---|
| Rockchip | `GPIO3_C1` | the chip with label `gpio3` in `gpiodetect` (often `gpiochip3`, not always) | group A=0, B=1, C=2, D=3: `2*8 + 1 = 17` |
| Allwinner | `PH12` | main `pio` chip (often `gpiochip0`; check the label with `gpiodetect`) | letter A=0, B=1, ... H=7: `7*32 + 12 = 236` |
| Allwinner | `PL5` | `r_pio` chip (separate) | L is the first bank of that chip: `0*32 + 5 = 5` |
| Raspberry Pi | `GPIO17` | `gpiochip0` (Pi 5: `gpiochip4` on older kernels, check `gpiodetect`) | 17 |

Amlogic and other families: use the line names from `gpioinfo` and the schematic. Header pin number
(1 to 40) is not a line number: take the SoC pin name from the pinout.

Old global numbers (`/sys/class/gpio/gpio<N>`): do not use. Many kernels disable the sysfs interface.

## I2C

Package `i2c-tools`.

```
i2cdetect -l                     # buses with names
sudo i2cdetect -y 1              # scan bus 1; shows addresses of devices
sudo i2cget -y 1 0x68 0x00       # read register 0x00 of device 0x68
sudo i2cdump -y 1 0x68
```

- `i2cdetect` writes to the bus to probe. Some devices react badly. Ask first on buses with unknown devices.
- `UU` in the scan: a kernel driver uses that address.
- Bus numbers in `/dev/i2c-N` need not match the overlay name `i2cN`. Check `ls -l /sys/bus/i2c/devices/` and `i2cdetect -l`.
- A kernel driver for a sensor: add a device in an overlay, or at run time:
  `echo ds1307 0x68 | sudo tee /sys/bus/i2c/devices/i2c-1/new_device`.

## SPI

```
ls /dev/spidev*                  # spidevB.C: bus B, chip select C
```

- `/dev/spidev*` appears only with a spidev overlay (for example `spidev0`, or `spi-spidev` with `param_spidev_spi_bus`).
- A display or other SPI device with a kernel driver needs its own overlay, not spidev.
- Test loopback: connect MOSI to MISO, then `echo -n abc | spi-pipe -d /dev/spidev0.0 | od -c` (package `spi-tools`).
- Python: package `python3-spidev`.

## UART

```
ls /dev/ttyS* /dev/ttyAMA* /dev/ttyAML* 2>/dev/null
grep -o 'console=[^ ]*' /proc/cmdline       # the console UART: do not use it for devices
picocom -b 115200 /dev/ttyS3                # exit: Ctrl+A, Ctrl+X
```

- Access: group `dialout`. Check with `ls -l /dev/ttyS3` and `id`.
- The console UART runs `serial-getty@<tty>.service`. A device on that UART gets login prompts.
- A UART overlay can need pins that another function uses. Check the pinout and `dmesg`.

## PWM

```
ls /sys/class/pwm/
echo 0 | sudo tee /sys/class/pwm/pwmchip0/export
echo 1000000 | sudo tee /sys/class/pwm/pwmchip0/pwm0/period       # ns: 1 kHz
echo 500000  | sudo tee /sys/class/pwm/pwmchip0/pwm0/duty_cycle   # 50%
echo 1 | sudo tee /sys/class/pwm/pwmchip0/pwm0/enable
```

Set `period` before `duty_cycle`. `duty_cycle` must not be greater than `period`.
Enable the PWM with an overlay first (for example `pwm1`). The chip number need not match the overlay number:
check `ls -l /sys/class/pwm/`.

## 1-Wire

Overlay `w1-gpio` (pin set by `param_w1_pin` on Allwinner, or fixed in the overlay). Then:

```
ls /sys/bus/w1/devices/
cat /sys/bus/w1/devices/28-*/temperature     # DS18B20, milli-degrees C
```

## Sources

- libgpiod: https://libgpiod.readthedocs.io, `gpioset --help`
- Kernel: https://docs.kernel.org/userspace-api/gpio/index.html, https://docs.kernel.org/i2c/index.html,
  https://docs.kernel.org/driver-api/pwm.html, https://docs.kernel.org/spi/spidev.html
- Arch wiki: https://wiki.archlinux.org/title/I2C
