---
name: armbian-services
description: Manage services, logs, scheduled jobs and package updates on an Armbian machine - systemd units (status, start, enable, drop-in overrides, user services, linger), systemd timers and cron, journald and journalctl filters, logs in RAM (armbian-ramlog, /var/log.hdd) and how to keep logs after a reboot, logrotate, Armbian boot services (armbian-firstrun, armbian-resize-filesystem, armbian-zram-config, armbian-hardware-optimize, armbian-led-state), scheduled reboots, apt update and upgrade, armbian-upgrade, release upgrade, apt cleanup. Use when the user asks why a service fails, how to run something at boot or on a schedule, where the logs are, why logs disappear after a reboot, or how to update the system.
---

# Armbian services, logs and updates

For a failing machine, use `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md` first.
For a failing service, this skill is enough.

## Rules

- Run `sudo -n true` first. If it fails, show the command and ask the user to run it.
- Ask before: reboot or power off, disabling or masking a service, removing packages, a release upgrade.
- Do not disable the service that carries the agent connection (`ssh`, `NetworkManager`, `systemd-networkd`).
- Read the state first. Change one thing. Check the result.

## systemd units

```
systemctl --failed
systemctl status <unit> --no-pager
systemctl cat <unit>
systemctl is-enabled <unit>
journalctl -u <unit> -b --no-pager -n 100
```

| Task | Command |
|---|---|
| Start, stop, restart | `sudo systemctl start <unit>`, `sudo systemctl stop <unit>`, `sudo systemctl restart <unit>` |
| On at boot and now | `sudo systemctl enable --now <unit>` |
| Off at boot and now | `sudo systemctl disable --now <unit>` |
| Block it fully | `sudo systemctl mask <unit>` (ask first) |
| Reload unit files | `sudo systemctl daemon-reload` |
| Boot time per unit | `systemd-analyze blame`, `systemd-analyze critical-chain` |

### Change a unit

Never edit files in `/usr/lib/systemd/system/` or `/lib/systemd/system/`. A package update overwrites them.

- Drop-in: `sudo systemctl edit <unit>` opens an editor. The agent writes the file instead:
  `/etc/systemd/system/<unit>.d/override.conf`, then `sudo systemctl daemon-reload`.
- To clear a list setting such as `ExecStart=`, write an empty `ExecStart=` line first.
- Undo all local changes: `sudo systemctl revert <unit>`.

### Own service

Write `/etc/systemd/system/<name>.service`:

```
[Unit]
Description=My job
After=network-online.target
Wants=network-online.target

[Service]
ExecStart=/usr/local/bin/my-job
Restart=on-failure
User=<user>

[Install]
WantedBy=multi-user.target
```

Then `sudo systemctl daemon-reload` and `sudo systemctl enable --now <name>`.

### User services

Files in `~/.config/systemd/user/`. Commands without `sudo`: `systemctl --user ...`, `journalctl --user -u <unit>`.
User services stop at logout. To run them without a login: `sudo loginctl enable-linger <user>`.

## Scheduled jobs

Prefer a systemd timer: it has logs and catches up with `Persistent=true`.

```
# /etc/systemd/system/<name>.timer
[Timer]
OnCalendar=*-*-* 03:00:00
Persistent=true

[Install]
WantedBy=timers.target
```

- The timer starts `<name>.service`. Enable the timer, not the service: `sudo systemctl enable --now <name>.timer`.
- Check a time expression: `systemd-analyze calendar 'Mon *-*-* 03:00'`.
- All timers: `systemctl list-timers --all`.
- One-time job: `sudo systemd-run --on-active=3600 <command>`.

cron is installed on every image. User jobs: `crontab -e`, `crontab -l`. System jobs: `/etc/cron.d/`.

Armbian cron jobs:

| File | Job |
|---|---|
| `/etc/cron.d/armbian-truncate-logs` | Every 15 min: if `/var/log` is over 75 % full, save logs to disk, then truncate them |
| `/etc/cron.d/armbian-updates` | At boot and daily: count updates for the login message |
| `/etc/cron.d/armbian-check-battery` | Commented out: shutdown on low battery (some boards) |
| `/etc/cron.daily/armbian-ram-logging` | Daily: save RAM logs to disk (only if `logrotate.timer` is off) |

## Logs

```
journalctl -b -p warning --no-pager        # this boot, warnings and worse
journalctl -b -1 -e                        # last boot
journalctl --list-boots
journalctl -u <unit> --since "1 hour ago"
journalctl -k                              # kernel messages
journalctl -g '<regex>' -b
journalctl --disk-usage
```

Members of group `systemd-journal` (the first user) read all logs without `sudo`.

Important for Armbian:

- `armbian-ramlog` puts `/var/log` in RAM (zram or tmpfs, 50 MB). It saves the logs to `/var/log.hdd` daily and at shutdown.
- After a crash or power loss, the logs since the last save are lost.
- Ubuntu images set `Storage=volatile` in `/etc/systemd/journald.conf`: the journal is lost at each reboot.
- `armbian-zram-config` sets `SystemMaxUse=20M` for the journal.

To keep logs across reboots, or to debug a crash, read
`/usr/share/armbian-agent-skills/armbian-services/references/logs.md`.

## Armbian services

| Unit | Job |
|---|---|
| `armbian-firstrun` | First boot: new SSH host keys, hostname, tuning profile. Disables itself. |
| `armbian-resize-filesystem` | First boot: grows the root partition and filesystem. Disables itself. |
| `armbian-zram-config` | zram swap, zram for `/var/log`, and for `/tmp` if nothing else mounts `/tmp`. Settings: `/etc/default/armbian-zram-config`. |
| `armbian-ramlog` | `/var/log` in RAM. Settings: `/etc/default/armbian-ramlog`. |
| `armbian-hardware-monitor` | Links temperature sensors to `/etc/armbianmonitor/datasources/`. Log: `/var/log/armbian-hardware-monitor.log`. |
| `armbian-hardware-optimize` | Board tweaks at boot: IO scheduler, IRQ affinity, CPU frequency limits from `/etc/default/cpufrequtils`. |
| `armbian-led-state` | Saves LED triggers at shutdown to `/etc/armbian-leds.conf` and restores them at boot. |
| `armbian-console-loglevel` | Kernel console log level from the kernel command line |
| `armbian-kernel-switch`, `armbian-desktop-switch` | Run once when the first-run wizard selected another kernel or desktop |
| `armbian-luks-rekey` | New keys for an encrypted root. See the `armbian-security` skill. |

The scripts are in `/usr/lib/armbian/`. A unit that is `disabled` after the first boot is normal for the one-time units.
Suspend and hibernate are off on Armbian: `/etc/systemd/sleep.conf.d/00-disable.conf`.

## Reboot and power off

Ask the user first. Tell the user that the agent session ends.

```
sudo shutdown -r +5 "Reboot for kernel update"
sudo shutdown -r 03:00
sudo shutdown -c                 # cancel
ls /var/run/reboot-required 2>/dev/null && cat /var/run/reboot-required.pkgs
```

A daily reboot: a timer with `OnCalendar=*-*-* 04:00:00` that starts a service with `ExecStart=/usr/bin/systemctl reboot`.

## Package updates

```
sudo apt update
apt list --upgradable
sudo apt upgrade              # no removals
sudo apt full-upgrade         # can remove packages: show the list, ask first
```

- `armbian-upgrade` runs `apt-get update`, `upgrade`, `clean` and `autoremove` in one step.
- A kernel update needs a reboot. Kernel branch and hold: `module_armbian_firmware`, see the `armbian` skill.
- Automatic updates: `module_armbian_upgrades`, see `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.
- Broken dpkg or apt: `sudo dpkg --configure -a`, then `sudo apt -f install`.

Release upgrade (for example bookworm to trixie). It changes all sources and can take an hour. Ask first.
Back up first. The user runs it in a terminal, not over an unstable connection.

```
sudo armbian-config --api release_upgrade stable verify; echo $?   # 0: a newer supported release exists
sudo armbian-config --api release_upgrade stable
```

`rolling` instead of `stable` moves to the testing release. Releases and upgrade paths: `/etc/armbian-distribution-status`.

## Free disk space

```
df -h /
sudo apt clean
sudo apt autoremove           # show the list, ask first
sudo journalctl --vacuum-size=50M
dpkg-query -Wf '${Installed-Size}\t${Package}\n' | sort -n | tail -20
```

Old kernels: `dpkg -l 'linux-image-*' | grep ^ii`. Keep the running kernel (`uname -r`).
For disks, partitions and big directories, see `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: https://docs.armbian.com/getting-started/updating/, https://docs.armbian.com/config/updates/
- Forum: https://forum.armbian.com/forum/203-software-applications-userspace/
- systemd: https://www.freedesktop.org/software/systemd/man/latest/systemd.timer.html, https://www.freedesktop.org/software/systemd/man/latest/journald.conf.html
- https://wiki.debian.org/systemd, https://wiki.archlinux.org/title/Systemd/Timers
