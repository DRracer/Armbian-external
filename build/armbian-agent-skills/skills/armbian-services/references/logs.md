# Logs in RAM and persistent logs on Armbian

## How armbian-ramlog works

Armbian protects SD cards and eMMC from many small writes. `armbian-ramlog` keeps `/var/log` in RAM.

- At boot, `armbian-zram-config` makes a zram device with the label `log2ram`.
  `armbian-ramlog start` mounts it on `/var/log`. Without that device, it mounts a tmpfs.
- Size: `SIZE=50M` in `/etc/default/armbian-ramlog`.
- The real disk directory stays reachable at `/var/log.hdd` (a bind mount).
- `armbian-ramlog start` copies the logs from `/var/log.hdd` into RAM. Old rotated files (`*.gz`, `*.1`) stay on disk.
- `armbian-ramlog write` copies RAM logs to `/var/log.hdd`. It runs:
  - before each `logrotate.service` run (Armbian override in `/etc/systemd/system/logrotate.service`),
  - from `/etc/cron.daily/armbian-ram-logging` when `logrotate.timer` is off,
  - from `armbian-truncate-logs` when `/var/log` is 75 % full,
  - at shutdown (`armbian-ramlog stop`).
- `armbian-truncate-logs` (cron, every 15 min): at 75 % use, it saves, rotates, truncates `*.log` and
  deletes rotated files in `/var/log`. It also shrinks the journal to 5 MB if `/var/log/journal` exists.

Check the state:

```
systemctl is-active armbian-ramlog
findmnt /var/log /var/log.hdd
df -h /var/log
zramctl
grep -v '^#' /etc/default/armbian-ramlog | grep .
```

## journald on Armbian

- Ubuntu images: `Storage=volatile` in `/etc/systemd/journald.conf`. The journal is in `/run/log/journal` and is lost at reboot.
- Debian images: Armbian does not change `Storage=`. Check what this machine does:

```
grep -rh '^Storage\|^SystemMaxUse' /etc/systemd/journald.conf /etc/systemd/journald.conf.d/ 2>/dev/null
journalctl --list-boots | tail -3
journalctl --disk-usage
```

One boot in `--list-boots` means: no journal from earlier boots.

## Keep the journal across reboots

Use this to debug a crash or a reboot loop. Ask the user first: it writes more to the boot medium.

```
sudo mkdir -p /etc/systemd/journald.conf.d
printf '[Journal]\nStorage=persistent\nSystemMaxUse=100M\n' | sudo tee /etc/systemd/journald.conf.d/90-agent-persistent.conf
sudo systemctl restart systemd-journald
```

- A drop-in wins over `journald.conf`.
- With armbian-ramlog on, the journal first goes to `/var/log/journal` in RAM.
  `armbian-ramlog write` moves it to `/var/log.hdd/journal` and makes `/var/log/journal` a link to it.
  Run `sudo /usr/lib/armbian/armbian-ramlog write` once to do that now.
- `armbian-truncate-logs` can still shrink the journal to 5 MB when `/var/log` in RAM is full.
- If `journald.conf` itself has no `Storage=volatile` line (Debian), `armbian-ramlog write` and
  `armbian-truncate-logs` run `journalctl --relinquish-var`. journald then writes to `/run` again
  until the next save. A crash loses those entries.
- To catch a crash or a freeze, also turn off logs in RAM (next part).
- Check after the next reboot: `journalctl --list-boots`, then `journalctl -b -1 -e`.
- Undo: `sudo rm /etc/systemd/journald.conf.d/90-agent-persistent.conf` and restart `systemd-journald`.

## Turn off logs in RAM

All logs then go to disk directly. More writes to the SD card. Ask the user first.

1. Save the RAM logs to disk: `sudo /usr/lib/armbian/armbian-ramlog write`.
   With `ENABLED=false`, the shutdown does not save them.
2. Set `ENABLED=false` in `/etc/default/armbian-ramlog`.
3. Reboot (ask first).
   Entries written between step 1 and the reboot can still be lost: with `ENABLED=false` the shutdown does not save
   them. Keep that window short: reboot right after step 2.
4. Check: `findmnt /var/log` shows no zram or tmpfs.

Other settings in `/etc/default/armbian-ramlog`:

- `SIZE=`: tmpfs size. Also change the zram size in `/etc/default/armbian-zram-config`.
- `HDD_LOG=`: long-term log directory on another disk, for example NVMe.

## Text logs

`rsyslog` is installed on standard images. It writes `/var/log/syslog`, `/var/log/auth.log` (Ubuntu), and more.
Other logs: `/var/log/apt/history.log`, `/var/log/dpkg.log`, `/var/log/unattended-upgrades/`.

## logrotate

- Settings: `/etc/logrotate.conf`, `/etc/logrotate.d/<package>`.
- Test without changes: `sudo logrotate -d /etc/logrotate.conf`.
- Run now: `sudo systemctl start logrotate.service`. It saves RAM logs first.

## Sources

- https://www.freedesktop.org/software/systemd/man/latest/journald.conf.html
- `man journalctl`, `man logrotate`
- Script: `/usr/lib/armbian/armbian-ramlog`, `/usr/lib/armbian/armbian-truncate-logs`
