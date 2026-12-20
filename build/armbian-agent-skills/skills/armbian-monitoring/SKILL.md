---
name: armbian-monitoring
description: Monitor and tune performance on an Armbian machine - armbianmonitor (live CPU load, frequency, temperature, DC-IN voltage, disk writes, SD card test, package check), CPU frequency, governor and boost per cluster, temperature and throttling from sysfs thermal zones, tuning profiles (sbc, balanced, desktop, builder, nas), memory, zram and swap, disk usage and I/O (df, du, iostat, iotop), processes (htop, btop), network traffic (vnstat), benchmarks (sbc-bench, stress, iperf3), and monitoring stacks from armbian-config (Netdata, Prometheus, Grafana, Uptime Kuma). Use when the user asks how hot, fast or loaded the machine is, why it is slow, how much RAM or swap is used, to change the CPU governor or tuning, to benchmark, or to set up monitoring dashboards.
---

# Armbian monitoring and tuning

Read values first. Most checks need no root. Change tuning only when the user asks.
For crashes, freezes and undervoltage, use `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md`.

## Rules

- Run `sudo -n true` before a command with `sudo`. If it fails, show the command and ask the user to run it.
- Many tools run until stopped. Limit them: `timeout 30 <command>`, or batch options like `-b -n 3`.
- Benchmarks and stress tests heat the board and load it fully. Ask first. Watch the temperature.
- Never upload logs without consent. Log upload is in the `armbian-debug` skill.

## Quick overview

```
uptime
nproc; lscpu | grep -E 'Model name|MHz'
free -h
swapon --show; zramctl
df -h -x tmpfs -x devtmpfs
timeout 12 armbianmonitor -m 5
```

## armbianmonitor

| Command | Effect | Notes |
|---|---|---|
| `armbianmonitor -m [seconds]` | Scrolling lines: load, CPU use, CPU frequency, SoC temperature, PMIC temperature, DC-IN voltage | Runs until stopped. Use `timeout`. Default interval 5 s. |
| `armbianmonitor -M` | Same, fixed-line output | For a terminal, not for the agent |
| `armbianmonitor -d <disk>` | Writes to one disk, for example `mmcblk0` | Runs until stopped. Wrong name: lists valid disks. |
| `armbianmonitor -c <dir>` | SD card or disk test with `f3` and `iozone` | Not as root. Fills the free space of that filesystem. Needs packages `f3` and `iozone3` (`iozone3`: Debian `non-free`, Ubuntu `multiverse`). Ask first. |
| `sudo armbianmonitor -v` | Checks installed package files | Changed files can mean a failing SD card |
| `armbianmonitor -n` | Network traffic | Interactive, can install `net-tools`. Use `vnstat` or `ip -s link`. |

- `-u` and `-U` are deprecated. They start `armbian-debug`. See the `armbian-debug` skill.
- `-p` (cpuminer) and `-r` (RPi-Monitor) are removed.
- Values that a board does not have show as `---` or `n/a`. That is normal on x86 and in virtual machines.
- `armbian-hardware-monitor` links the sensors at boot: `/etc/armbianmonitor/datasources/soctemp`, `pmictemp`.

## Temperature and throttling

```
for z in /sys/class/thermal/thermal_zone*; do echo "$(cat $z/type): $(cat $z/temp)"; done
cat /etc/armbianmonitor/datasources/soctemp 2>/dev/null
sensors 2>/dev/null
```

- sysfs values are in millidegree Celsius: `65000` means 65 °C.
- Trip points: `cat /sys/class/thermal/thermal_zone0/trip_point_*_temp`.
- Throttling: the CPU frequency drops while the load stays high. Watch `armbianmonitor -m` under load.
- `sensors` needs the package `lm-sensors`. On boards, sysfs is often enough.
- Most SoCs throttle at about 80-90 °C. A heatsink or fan helps. Check the board's documentation.

## CPU frequency and governor

```
ls /sys/devices/system/cpu/cpufreq/
grep . /sys/devices/system/cpu/cpufreq/policy*/scaling_governor
grep . /sys/devices/system/cpu/cpufreq/policy*/scaling_cur_freq
cat /sys/devices/system/cpu/cpufreq/policy0/scaling_available_governors
```

Each `policy<n>` is one CPU cluster. big.LITTLE boards (RK3399, RK3588, S922X) have more than one.
Frequencies are in kHz. No `cpufreq` directory: no frequency scaling (common in virtual machines).

Change it with armbian-config. It writes `/etc/default/cpufrequtils`, and the change stays after reboot:

```
sudo armbian-config --api module_tuning_profile cpu status
sudo armbian-config --api module_tuning_profile cpu set all governor schedutil
sudo armbian-config --api module_tuning_profile cpu set policy4 max 1800000
sudo armbian-config --api module_tuning_profile cpu set all boost true
sudo armbian-config --api module_tuning_profile cpu reset
```

- Keys: `governor`, `min`, `max` (kHz), `boost` (`true`, `false` = kernel default, `off`), `clear`.
- Targets: `all`, or a policy list such as `policy0-3,8`.
- The module refuses a governor or frequency that the CPU does not offer.
- A higher maximum than the board default can make the board unstable. Ask first.

## Tuning profiles

A profile sets swappiness, dirty page limits, the ext4 commit interval of `/` and the CPU energy bias.
It does not change the governor.

```
sudo armbian-config --api module_tuning_profile list
sudo armbian-config --api module_tuning_profile status
sudo armbian-config --api module_tuning_profile apply nas
sudo armbian-config --api module_tuning_profile reset
```

| Profile | For |
|---|---|
| `sbc` | Board on an SD card, little RAM. Saves flash writes. |
| `balanced` | Distribution defaults |
| `desktop` | Desktop, fast response |
| `builder` | Compile or CI host on SSD or NVMe |
| `nas` | File server |

Read the `list` output for the exact effect of each profile on this version.
The profile file: `/etc/sysctl.d/99-zz-armbian-tuning-profile.conf`. The ext4 change goes to `/etc/fstab` with a backup.

## Memory, zram and swap

```
free -h
zramctl
swapon --show
cat /proc/sys/vm/swappiness
ps -eo pid,comm,rss --sort=-rss | head -15
```

Armbian uses zram (compressed RAM) for swap, for `/var/log`, and often for `/tmp`.
Service: `armbian-zram-config`. Settings: `/etc/default/armbian-zram-config`.

| Setting | Meaning |
|---|---|
| `SWAP=false` | No zram swap |
| `ZRAM_PERCENTAGE` | zram swap size in % of RAM. Default by RAM size: 300 up to 512 MiB, 200 up to 1 GiB, 100 up to 2 GiB, 50 above. |
| `SWAP_ALGORITHM` | `zstd` (better ratio) or `lzo` (faster). Default: zstd up to 2 GiB RAM, lzo above. |
| `SWAP_PRIORITY` | Default 5. A higher value is used first. |

armbian-config:

```
sudo armbian-config --api module_memory status; echo $?   # 0: zram swap on
sudo armbian-config --api module_memory install           # turn zram swap on
sudo armbian-config --api module_memory remove            # turn it off: disables the armbian-zram-config service
```

`module_memory tune` opens a dialog box. The user runs it in a terminal.
After a change in the settings file, `sudo systemctl restart armbian-zram-config` applies it. Swap in use must fit into RAM.
The kernel OOM killer stops processes when RAM and swap are full: `journalctl -k -g 'Out of memory'`.

## Disk usage and I/O

```
df -h -x tmpfs -x devtmpfs
sudo du -xh --max-depth=1 / 2>/dev/null | sort -h | tail -15
iostat -x 2 3
sudo iotop-c -o -b -n 3
```

- `iostat` needs the package `sysstat`. `iotop-c` is on standard images.
- High `%util` or `await` on an SD card means slow storage. A move to eMMC, NVMe or SSD helps.
- Disk health (SMART), filesystems and partitions: `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`.

## Processes

```
ps -eo pid,user,comm,%cpu,%mem --sort=-%cpu | head -15
top -b -n 1 | head -25
```

| Tool | Use | Package |
|---|---|---|
| `ps`, `top -b` | Top consumers once, batch snapshot | procps |
| `htop` | Interactive | htop (all images) |
| `btop` | Interactive, graphs | btop |

`htop` and `btop` are for the user's terminal. The agent uses `ps` and `top -b`.

## Network traffic

- `vnstat`, `vnstat -d`, `vnstat -h`: traffic per day and hour. Package `vnstat` (standard images).
- `ip -s link show <iface>`: counters since boot.
- Throughput and network tests: `/usr/share/armbian-agent-skills/armbian-network/SKILL.md`.

## Power and voltage

- `armbianmonitor -m` shows DC-IN voltage on boards with a readable PMIC.
- `grep . /sys/class/power_supply/*/{type,status,capacity,voltage_now} 2>/dev/null`: battery and supply data (`voltage_now` in microvolt).
- Undervoltage causes random crashes and USB failures. See the `armbian-debug` skill.

## Benchmarks

Ask first. Stop other jobs. Watch the temperature.

| Tool | Use | Source |
|---|---|---|
| sbc-bench | Full CPU, memory and throttling report for boards | Not a package. Script: https://github.com/ThomasKaiser/sbc-bench. Read it before you run it. |
| `stress -c $(nproc) -t 60` | Full CPU load for 60 s, with `armbianmonitor -m` in parallel | Package `stress` (standard images) |
| `stress-ng --cpu $(nproc) --timeout 60s --metrics-brief` | CPU load with numbers | Package `stress-ng` |
| `iperf3` | Network throughput | Package `iperf3` |
| `armbianmonitor -c <dir>` | Storage test | Packages `f3`, `iozone3` |

## Monitoring stacks

armbian-config installs these as Docker containers:

| Module | Default port | Purpose |
|---|---|---|
| `module_netdata` | 19999 | Live metrics in the browser |
| `module_prometheus` | 9191 | Metrics database |
| `module_grafana` | 3022 | Dashboards |
| `module_uptimekuma` | 3001 | Uptime checks of hosts and services |

```
sudo armbian-config --api module_netdata install
sudo armbian-config --api module_netdata status
sudo armbian-config --api module_netdata remove
```

- `purge` also deletes the data. Ask first.
- Containers need RAM. On a board with 1 GB or less, use Netdata alone, or none.
- All modules and commands: `/usr/share/armbian-agent-skills/armbian/references/modules.tsv`.
- Docker, ports and reverse proxy: `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`, `/usr/share/armbian-agent-skills/armbian-web/SKILL.md`.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: https://docs.armbian.com/software/monitoring/, https://docs.armbian.com/software/netdata/, https://docs.armbian.com/software/grafana/, https://docs.armbian.com/software/prometheus/, https://docs.armbian.com/software/uptime-kuma/
- Forum: https://forum.armbian.com/forum/23-using-armbian/, and the board section
- Kernel: https://docs.kernel.org/admin-guide/blockdev/zram.html
- https://wiki.archlinux.org/title/CPU_frequency_scaling, https://wiki.archlinux.org/title/Lm_sensors
