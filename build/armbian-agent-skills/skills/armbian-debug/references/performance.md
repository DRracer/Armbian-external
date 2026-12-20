# Performance problems

Read this when the system is slow, the load is high, memory runs out, or a disk is slow.

Measure first. Change one setting at a time. Measure again with the same test.

## 1. Facts

```
uptime; nproc
top -b -n 1 -o %CPU | head -n 20
top -b -n 1 -o %MEM | head -n 20
free -h; swapon --show; zramctl 2>/dev/null
vmstat -w 2 5
cat /proc/pressure/cpu /proc/pressure/memory /proc/pressure/io 2>/dev/null
timeout 30 armbianmonitor -m
systemd-analyze; systemd-analyze blame | head -n 15
```

Disk activity: `iostat -x 2 5` (package `sysstat`), `sudo iotop-c -o -b -n 3` (package `iotop-c`).

## 2. Read the facts

| Fact | Meaning | Next step |
|---|---|---|
| Load above `nproc`, one process at high CPU | That process is the cause | `ps -o pid,etime,cmd -p <pid>`, its logs. |
| High load, low CPU use, high `wa` in `vmstat` | Processes wait for the disk | Slow or failing SD card. Storage reference. |
| `some avg10` high in `/proc/pressure/memory`, much swap use | Not enough RAM | Section 3. |
| CPU frequency low under load | Throttling or a limit | `/usr/share/armbian-agent-skills/armbian-debug/references/power-thermal.md`. |
| `Out of memory: Killed process` in `journalctl -k` | The kernel killed a process | Section 3. |
| Slow boot | One slow unit | `systemd-analyze blame`, `systemd-analyze critical-chain`. |

## 3. Memory

- Armbian puts swap in compressed RAM (`armbian-zram-config`). Settings:
  `/etc/default/armbian-zram-config`. `zramctl` shows the zram devices.
- A swap file on an SD card is slow and wears the card. Prefer zram, or swap on NVMe or SSD.
- Browsers and desktops need much RAM. On boards with 1 to 2 GB RAM, use a light desktop
  (XFCE) or no desktop.
- Out-of-memory kills: `journalctl -k -b | grep -i 'out of memory'`.

## 4. Disk speed

- Simple read test: `sudo hdparm -t /dev/<disk>` (package `hdparm`).
- Full SD card test: `armbianmonitor -c <dir>` (needs `f3` and `iozone3`; it refuses to run as root).
  It fills the free space of that filesystem. Ask first. Use a directory on the card under test, not the root filesystem of the running system.
- An SD card is much slower than eMMC, NVMe or SSD. Move the system with `armbian-install`.
  Read `/usr/share/armbian-agent-skills/armbian/SKILL.md` (section Install to another disk).

## 5. Tuning profiles

armbian-config has tuning profiles for swappiness, writeback and the CPU energy bias:

```
sudo armbian-config --api module_tuning_profile status
sudo armbian-config --api module_tuning_profile list
sudo armbian-config --api module_tuning_profile apply nas
```

Profiles: `sbc`, `balanced`, `desktop`, `builder`, `nas`. `list` shows the profiles of this version.

Tell the user what a profile changes before you apply it. `module_tuning_profile reset`
returns to the distribution defaults.

## 6. Benchmark

For a reproducible CPU and memory benchmark, use `sbc-bench`:
https://github.com/ThomasKaiser/sbc-bench. It also finds throttling and wrong clock speeds.

## Sources

- Tuning profiles: https://docs.armbian.com/config/storage/
- `man vmstat`, `man iostat`, `man systemd-analyze`
- Kernel PSI: https://docs.kernel.org/accounting/psi.html
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
