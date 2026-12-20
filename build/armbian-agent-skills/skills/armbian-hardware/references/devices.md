# Fans, temperatures, CPU frequency, RTC, watchdog

## Temperatures

```
for z in /sys/class/thermal/thermal_zone*; do echo "$(cat $z/type) $(cat $z/temp)"; done   # milli-degrees C
sensors                                   # package lm-sensors
cat /sys/class/thermal/thermal_zone0/trip_point_*_temp
```

Most ARM SoCs throttle at 80 to 95 degrees C. A heatsink or fan helps under constant load.
Long-time monitoring: `armbianmonitor -m` and the `armbian-monitoring` skill.

## Fans

ARM boards: the device tree defines a `pwm-fan` or `gpio-fan` and the kernel controls it from thermal trip points.

```
ls /sys/class/hwmon/; grep . /sys/class/hwmon/hwmon*/name
grep . /sys/class/thermal/cooling_device*/type
grep . /sys/class/thermal/cooling_device*/cur_state
```

- No fan entry: the board device tree has no fan, or it needs an overlay. Check the board notes in the `armbian-boards` skill.
- Fan speed by hand (if the hwmon has `pwm1`): `echo 128 | sudo tee /sys/class/hwmon/hwmonN/pwm1` (0 to 255).
  The kernel thermal control can overwrite it.
- x86 and boards with a hwmon PWM: package `fancontrol`, set up with `sudo pwmconfig` (interactive; the user runs it).

## CPU frequency

```
grep . /sys/devices/system/cpu/cpufreq/policy*/scaling_governor /sys/devices/system/cpu/cpufreq/policy*/scaling_cur_freq
```

Armbian sets the governor and limits with tuning profiles: `sudo armbian-config --api module_tuning_profile list`,
then `module_tuning_profile apply <profile>`. See the `armbian` skill.

## RTC (real-time clock)

```
ls /sys/class/rtc/; cat /sys/class/rtc/rtc0/name
timedatectl                               # shows "RTC time"
sudo hwclock -r                           # package util-linux-extra
sudo hwclock -w                           # system time to RTC
```

- Many boards have an RTC without a battery: it loses the time at power off. NTP sets the clock at boot.
- An external I2C RTC (DS1307, DS3231, PCF8563) needs an overlay, for example `ds1307` on Rockchip (`rockchip-ds1307.dtbo`).
  Check the overlay names on this machine: `/usr/share/armbian-agent-skills/armbian-hardware/references/overlays.md`.
- With two RTCs, `rtc0` is the first that registered. Check `name` of each.

## Watchdog

The hardware watchdog resets the board when the system hangs.

```
ls /dev/watchdog*
sudo wdctl                                # package util-linux (Ubuntu resolute: util-linux-extra)
systemd-analyze cat-config systemd/system.conf | grep -i watchdog
```

Enable it with systemd. Create `/etc/systemd/system.conf.d/watchdog.conf`:

```
[Manager]
RuntimeWatchdogSec=30s
RebootWatchdogSec=2min
```

Then `sudo systemctl daemon-reexec`. Check: `sudo wdctl` shows the timeout. Ask first: a wrong setting can cause reboot loops.
The `watchdog` package is a second, older method. Do not use both.

## USB and PCIe power and speed

- `lsusb -t` shows the speed of each port: `480M` is USB 2, `5000M` and more is USB 3.
- A USB 3 device on a USB 2 speed: cable, port, or a board that shares the lane with PCIe.
- Disable USB autosuspend for one device: find its path with `lsusb -t` and `ls /sys/bus/usb/devices/`, then
  `echo on | sudo tee /sys/bus/usb/devices/<port>/power/control`. This lasts until reboot or unplug.
- Keep it after reboot with a udev rule in `/etc/udev/rules.d/70-usb-power.rules` (IDs from `lsusb`):
  `ACTION=="add", SUBSYSTEM=="usb", ATTR{idVendor}=="<vid>", ATTR{idProduct}=="<pid>", TEST=="power/control", ATTR{power/control}="on"`
  The number 70 is necessary: the systemd rule `60-autosuspend.rules` can set `auto` again after a lower number.
  The rule matches all devices with these IDs. For one of two equal devices, add `ATTR{serial}=="<serial>"`.
  Read the serial of the device itself: `cat /sys/bus/usb/devices/<port>/serial`.
  If that file is missing or empty, match the port in place of the serial: `KERNELS=="<port>"`.
- For all USB devices: kernel option `usbcore.autosuspend=-1` in `extraargs=` of `/boot/armbianEnv.txt`. Ask first.
- PCIe link: `sudo lspci -vv | grep -E 'LnkCap|LnkSta'`. `LnkSta` lower than `LnkCap` means a slower link than possible.

## Sources

- Kernel: https://docs.kernel.org/driver-api/thermal/sysfs-api.html, https://docs.kernel.org/hwmon/sysfs-interface.html,
  https://docs.kernel.org/watchdog/watchdog-api.html
- Man pages: `man hwclock`, `man wdctl`, `man systemd-system.conf`
