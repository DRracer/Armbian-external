---
name: armbian-debug
description: Debug an Armbian machine end to end - collect facts, find the cause, fix one thing at a time, report. Covers no boot and boot loops, serial console, armbianEnv.txt, kernel rollback, SD card and eMMC failures, read-only filesystem, no network or Wi-Fi, black screen and login loop, undervoltage and overheating, broken apt and dpkg, slow system, crashes, kernel oops and panic, armbian-debug and armbianmonitor logs, forum posts and GitHub issues. Use when the user says something does not work, is broken, slow, crashes, freezes, does not boot, or asks for help to debug or report a problem.
---

# Debug an Armbian machine

Work in this order. Do not skip a step.

1. Collect facts. Use read-only commands only.
2. Make hypotheses. Order them from most likely to least likely.
3. Test one hypothesis. Make one change at a time.
4. Check the result. If the change did not help, undo it.
5. Report the cause, the fix and the proof to the user.

Most "does not work" problems on boards come from a bad SD card or a weak power
supply. Check these two early.

## Rules

- Commands that need root start with `sudo`. Run `sudo -n true` first. If it fails,
  show the command and ask the user to run it, for example with `! <command>`.
- Ask the user before you: erase or repartition a disk, run `fsck` on a disk, remove
  packages, change the kernel or the bootloader, reboot or power off, change the network
  that your connection uses, upload logs.
- Back up a file before you edit it: `sudo cp -a <file> <file>.bak`.
- Never run desktop setting tools with `sudo`.
- Tell the user which facts support your conclusion.

## Step 1: first facts

Run this block. It needs no root. Some systems allow `dmesg` only with root: the block then tries `sudo -n`.

```
cat /etc/armbian-release; grep -E '^(PRETTY_NAME|VERSION_CODENAME)=' /etc/os-release
uname -a; uptime
systemctl --failed --no-pager
journalctl -b -p err --no-pager | tail -n 50
{ dmesg -l err,warn 2>/dev/null || sudo -n dmesg -l err,warn; } | tail -n 50
df -h -x tmpfs -x devtmpfs; free -h
lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINTS,MODEL
cat /proc/cmdline
for z in /sys/class/thermal/thermal_zone*; do echo "$(cat $z/type): $(( $(cat $z/temp) / 1000 )) C"; done
cat /sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq 2>/dev/null | sort -u
{ dmesg 2>/dev/null || sudo -n dmesg; } | grep -iE 'under-?voltage|brown|throttl|over-?current|I/O error|EXT4-fs error|mmc.*(error|timeout)' | tail -n 20
findmnt -n -o OPTIONS /
```

What to look for:

| Fact | Meaning |
|---|---|
| `BRANCH`, `LINUXFAMILY`, `BOARD` in `/etc/armbian-release` | Kernel package names: `linux-image-<BRANCH>-<LINUXFAMILY>`, `linux-dtb-<BRANCH>-<LINUXFAMILY>`. |
| `ro` in the root mount options | The kernel remounted root read-only after an error. Read the storage reference. |
| `I/O error`, `mmc ... timeout`, `EXT4-fs error` | Failing SD card, eMMC or cable. Read the storage reference. |
| `under-voltage`, resets under load | Power problem. Read the power and thermal reference. |
| Temperature above 80 C, low CPU frequency | Overheating and throttling. |
| Failed units | Read `journalctl -b -u <unit>` for each. |
| Root disk at 100 % | Full disk breaks apt, logins and desktops. |

Logs of the previous boot: `journalctl -b -1 -p err`. This works only with a persistent
journal. Armbian keeps `/var/log` in RAM (`armbian-ramlog`) and copies it to
`/var/log.hdd` at shutdown. After a crash, recent logs can be missing.

## Armbian debug tools

| Tool | What it does |
|---|---|
| `sudo armbian-debug` | Collects dmesg, the hardware monitor log, packages, modules, lsusb, lspci, install logs, vm settings, interrupts. On a terminal it uploads the result to `paste.armbian.com` and prints a URL. IPv4 addresses are partly masked, IPv6 addresses fully. |
| `armbianmonitor -m` | CPU frequency, load, CPU use and SoC temperature, one line per interval. Runs until Ctrl-C: use `timeout 30 armbianmonitor -m`. `-M`: fixed-line output. |
| `armbianmonitor -n` | Network traffic per interval (`-N`: fixed-line). |
| `armbianmonitor -c <dir>` | SD card or disk test with `f3write`/`f3read` and `iozone` in `<dir>`. Needs packages `f3` and `iozone3`. Takes long. It refuses to run as root: do not use `sudo`. It fills the free space of that filesystem: ask first, and never use the root filesystem of the running system. |
| `sudo armbianmonitor -d <device>` | Shows writes to a disk, for example `mmcblk0`. Runs until Ctrl-C: use `timeout`. |
| `sudo armbianmonitor -v` | `dpkg --verify` of all packages. Changed files point to a corrupt card or a bad image write. |
| `/var/log/armbian-hardware-monitor.log` | Boot-time facts of each boot, written by `armbian-hardware-monitor.service`. |

`armbianmonitor -u` is deprecated. It starts `armbian-debug`. Images older than
`armbian-debug` have only `armbianmonitor -u`.

Use `armbian-debug` locally first. When you run it without a terminal, it prints the
report and does not upload:

```
f=$(mktemp)
sudo armbian-debug < /dev/null > "$f" 2>&1
```

`mktemp` makes a file that only this user can read. Remove it after the review: `rm "$f"`.

Read the report yourself. Upload it only after the user agrees, because it contains
system details: package list, hardware, logs, partial IP addresses. To upload, ask
the user to run `sudo armbian-debug` in a terminal and to post the URL.

## Step 2 and 3: find and fix the cause

Read the reference for the symptom. Each one lists checks, causes and fixes.

| Symptom | Reference |
|---|---|
| No boot, boot loop, stuck at boot logo, serial console, armbianEnv.txt, rescue from another SD card, kernel rollback, initramfs, root not resized | `/usr/share/armbian-agent-skills/armbian-debug/references/boot.md` |
| SD card or eMMC errors, read-only root, fsck, disk full, NVMe or USB disk not found | `/usr/share/armbian-agent-skills/armbian-debug/references/storage.md` |
| No IP address, no Wi-Fi, firmware missing, DNS fails, slow network | `/usr/share/armbian-agent-skills/armbian-debug/references/network.md` |
| Black screen, login loop, no desktop, GPU driver, Wayland or X11 problems | `/usr/share/armbian-agent-skills/armbian-debug/references/desktop.md` |
| Random resets, undervoltage, USB devices drop, overheating, throttling | `/usr/share/armbian-agent-skills/armbian-debug/references/power-thermal.md` |
| apt or dpkg errors, held packages, mirror or key errors, broken upgrade | `/usr/share/armbian-agent-skills/armbian-debug/references/packages.md` |
| Slow system, high load, memory or swap pressure, slow disk | `/usr/share/armbian-agent-skills/armbian-debug/references/performance.md` |
| Program crash, core dump, kernel oops, panic, freeze | `/usr/share/armbian-agent-skills/armbian-debug/references/crash.md` |
| Write a forum post or a GitHub issue, find known issues | `/usr/share/armbian-agent-skills/armbian-debug/references/reporting.md` |

Other skills:

- Board facts, known problems, install notes, serial pins:
  `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`
- armbian-config, kernel switch, desktops, install to eMMC/NVMe:
  `/usr/share/armbian-agent-skills/armbian/SKILL.md`
- All armbian-config modules and commands (tab-separated):
  `/usr/share/armbian-agent-skills/armbian/references/modules.tsv`
- Build a fixed kernel or image: `/usr/share/armbian-agent-skills/armbian-build/SKILL.md`
- Network, Wi-Fi, firewall: `/usr/share/armbian-agent-skills/armbian-network/SKILL.md`
- Disks, filesystems, backups: `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`
- Desktop settings and sessions: `/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`
- SSH, users, updates, hardening: `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`
- GPIO, I2C, SPI, UART, overlays, fans: `/usr/share/armbian-agent-skills/armbian-hardware/SKILL.md`
- Services, logs, updates: `/usr/share/armbian-agent-skills/armbian-services/SKILL.md`
- Temperatures, CPU frequency, memory, load: `/usr/share/armbian-agent-skills/armbian-monitoring/SKILL.md`

## Step 4: check the result

- Run the same check that showed the problem. Compare before and after.
- For a boot change, ask the user before the reboot. After it, run the first facts again.
- If the problem stays, undo the change: restore the `.bak` file, or reinstall the old package.

## Step 5: report

Tell the user, in short sentences:

- The symptom and the facts that you found.
- The cause, or the most likely causes if you are not sure.
- What you changed, and how to undo it.
- The check that shows the fix works.

If you cannot fix it, help the user to report it. Read the reporting reference.

## Sources

Shared list of sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`

- Troubleshooting: https://docs.armbian.com/getting-started/troubleshooting/
- Hardware troubleshooting and recovery: https://docs.armbian.com/user-guide/troubleshooting/
- SD cards: https://docs.armbian.com/getting-started/sd-cards/
- Forum: https://forum.armbian.com (board sections have RSS feeds, see `sources.md`)
- Issues: https://github.com/armbian/build/issues
- systemd journal: `man journalctl`, `man systemd.journal-fields`
