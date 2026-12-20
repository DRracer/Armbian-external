# Power and thermal problems

Read this for random resets, freezes under load, USB devices that disconnect,
undervoltage, overheating and throttling.

A weak power supply or a thin USB cable causes many problems that look like software
bugs: corrupt SD cards, network drops, crashes under load.

## 1. Facts

```
for z in /sys/class/thermal/thermal_zone*; do echo "$(cat $z/type): $(( $(cat $z/temp) / 1000 )) C"; done
timeout 30 armbianmonitor -m
for p in /sys/devices/system/cpu/cpufreq/policy*; do echo "$p: cur $(cat $p/scaling_cur_freq) max $(cat $p/scaling_max_freq) hw-max $(cat $p/cpuinfo_max_freq) gov $(cat $p/scaling_governor)"; done
{ dmesg 2>/dev/null || sudo -n dmesg; } | grep -iE 'under-?voltage|voltage normalised|brown|over-?current|thermal|throttl|critical temperature|usb .* disconnect|reset (high|super)-speed' | tail -n 30
ls /sys/class/power_supply/ 2>/dev/null
cat /sys/class/power_supply/*/uevent 2>/dev/null
grep -c '^### df:' /var/log/armbian-hardware-monitor.log 2>/dev/null
last -x 2>/dev/null | grep -E 'reboot|shutdown' | head
```

`sensors` (package `lm-sensors`) shows more sensors on some boards and on x86.
On trixie and resolute, `last` is in the package `wtmpdb`.

## 2. Read the facts

| Fact | Meaning |
|---|---|
| SoC temperature above 80 C under load | Near the throttle point. Add a heatsink or a fan. |
| `scaling_cur_freq` far below `cpuinfo_max_freq` under load | Throttling, or a low limit (`scaling_max_freq`). |
| `scaling_max_freq` lower than `cpuinfo_max_freq` | A limit is set in `/etc/default/cpufrequtils`. See section 4. |
| `Under-voltage detected` (Raspberry Pi) | The power supply or cable is too weak. |
| `usb ... disconnect` and `reset high-speed USB device` under load | Weak power to USB devices. Use a powered hub. |
| Reboot entries without `shutdown` before them in `last -x` | Hard resets: power drop, watchdog or kernel panic. |
| `critical temperature reached ... shutting down` | Thermal shutdown. |

Most boards do not report undervoltage. Test with another power supply: rated for the
board (often 5 V 3 A, or 12 V for larger boards) and a short, thick cable.

## 3. Load test

A load test shows power and cooling problems. Ask the user first: it heats the board.

```
sudo apt install stress-ng
stress-ng --cpu 0 --timeout 120s &
timeout 130 armbianmonitor -m
```

If the board resets during the test, suspect the power supply first, then cooling.
For a full benchmark, use `sbc-bench` from https://github.com/ThomasKaiser/sbc-bench.

## 4. Fixes

- Power: better power supply, short and thick cable, powered USB hub for disks.
- Cooling: heatsink, fan, case with air flow. Check that the fan runs.
- CPU limits: use armbian-config. It writes `/etc/default/cpufrequtils`.
  - Show: `sudo armbian-config --api module_tuning_profile cpu status`
  - Change: `sudo armbian-config --api module_tuning_profile cpu set all governor schedutil`
    First word: `all` or a policy list. Second word: `governor`, `min`, `max`, `boost` or `clear`. Then the value.
  - Remove the limits: `sudo armbian-config --api module_tuning_profile cpu reset`
  - The file has `GOVERNOR`, `MIN_SPEED`, `MAX_SPEED` and `POLICY<n>_*` keys.
    `armbian-hardware-optimize.service` applies it at boot.
- Tuning profile (memory and writeback): `sudo armbian-config --api module_tuning_profile status`.

## Sources

- Power notes: https://docs.armbian.com/user-guide/troubleshooting/ (section Powering notes)
- Board power ratings: `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`
- Kernel thermal sysfs: https://docs.kernel.org/driver-api/thermal/sysfs-api.html
- Kernel cpufreq: https://docs.kernel.org/admin-guide/pm/cpufreq.html
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
