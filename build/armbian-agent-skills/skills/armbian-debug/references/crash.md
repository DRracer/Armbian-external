# Crashes, oops, panic and freezes

Read this when a program crashes, the kernel shows an oops or a panic, or the
machine freezes.

## 1. Program crash

```
journalctl -b -p err --no-pager | grep -iE 'segfault|core dumped|signal' | tail -n 20
coredumpctl list 2>/dev/null | tail -n 10
```

- `coredumpctl` needs package `systemd-coredump`. Install it, then reproduce the crash.
- Details of the last crash: `coredumpctl info`. A stack trace: `coredumpctl debug` (needs `gdb`).
- Service crash: `systemctl status <unit>`, `journalctl -b -u <unit>`.
- Crashes in many unrelated programs point to hardware: bad RAM, a corrupt SD card or
  weak power. Run `sudo armbianmonitor -v` and read the power reference.

## 2. Kernel oops and warnings

```
journalctl -k -b --no-pager | grep -iE -A 30 'Oops|BUG:|WARNING:|Unable to handle|Call trace' | head -n 120
cat /proc/sys/kernel/tainted
```

- The first oops is the important one. Later messages are often results of the first.
- The call trace names the driver. Search the forum and the issues with the driver name
  and the board. Read `/usr/share/armbian-agent-skills/armbian-debug/references/reporting.md`.
- Test another kernel branch. Read `/usr/share/armbian-agent-skills/armbian-debug/references/boot.md`, section Kernel rollback.

## 3. Panic and hard freeze

After a panic or a freeze, the logs of that boot are often lost. These help:

| Method | How |
|---|---|
| Serial console | Shows the panic text. Read the serial console part of the boot reference. |
| More kernel messages | `verbosity=7` in `/boot/armbianEnv.txt`. |
| Logs of the previous boot | `journalctl -b -1 -k`. Works only if the journal reached the disk. |
| ramlog copy | Armbian keeps `/var/log` in RAM and copies it to `/var/log.hdd`. Read `/var/log.hdd/` after a hard reset. |
| pstore / ramoops | If the kernel and device tree support it, the panic text stays in RAM across a warm reset. |

pstore:

```
ls /sys/fs/pstore/ 2>/dev/null
ls /var/lib/systemd/pstore/ 2>/dev/null
journalctl -b -u systemd-pstore --no-pager
```

`systemd-pstore.service` moves the files from `/sys/fs/pstore` to `/var/lib/systemd/pstore`.
An empty `/sys/fs/pstore` after a panic means the board has no ramoops area, or the
power was cut. Do not add a ramoops area to the device tree without the user's yes.

A watchdog can reset a frozen board. Then the board reboots without a panic message.

## 4. Freeze tests

- Power and temperature first: `/usr/share/armbian-agent-skills/armbian-debug/references/power-thermal.md`.
- RAM test in user space: `sudo apt install memtester`, then `sudo memtester 256M 1`.
  Use less than the free RAM.
- Freeze only with the desktop: test without it (`systemd.unit=multi-user.target`).
- Freeze after some hours: run `armbianmonitor -m` into a file and read the last lines after the freeze.
  Example: `nohup armbianmonitor -m > ~/monitor.log 2>&1 &`

## Sources

- systemd-coredump: `man coredumpctl`, `man systemd-coredump`
- Kernel oops: https://docs.kernel.org/admin-guide/bug-hunting.html
- Tainted kernels: https://docs.kernel.org/admin-guide/tainted-kernels.html
- pstore: https://docs.kernel.org/admin-guide/ramoops.html, `man systemd-pstore.service`
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
