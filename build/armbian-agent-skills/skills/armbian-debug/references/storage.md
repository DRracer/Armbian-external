# Storage problems

Read this for SD card or eMMC errors, a read-only root filesystem, a full disk,
or a disk that the system does not find.

Ask the user before `fsck` on a disk, before a repair, and before you erase anything.

## 1. Facts

```
lsblk -o NAME,SIZE,TYPE,FSTYPE,LABEL,MOUNTPOINTS,MODEL
findmnt -n -o SOURCE,FSTYPE,OPTIONS /
df -h -x tmpfs -x devtmpfs; df -i /
{ dmesg 2>/dev/null || sudo -n dmesg; } | grep -iE 'mmc|nvme|sd[a-z]|ata|usb-storage|uas|I/O error|EXT4-fs|BTRFS|F2FS|read-only' | tail -n 40
journalctl -b -k -p warning --no-pager | grep -iE 'mmc|nvme|I/O|EXT4|BTRFS' | tail -n 20
```

## 2. Causes and fixes

| Symptom | Likely cause | What to do |
|---|---|---|
| `ro` in root mount options, `EXT4-fs error ... remounting read-only` | Filesystem error, often from a failing card or a power cut | Back up data first. Then `fsck` from another system (section 3). |
| `mmc0: Timeout`, `I/O error, dev mmcblk0` | Failing or fake SD card, bad contact, weak power | Test the card (section 4). Replace it. Check power. |
| Files changed or programs crash at random | Corrupt card or bad image write | `sudo armbianmonitor -v` lists changed package files. Write a fresh image to a good card. |
| Disk full (100 % in `df -h`) | Logs, apt cache, user data | Section 5. |
| `No space left on device` with free space | No free inodes | `df -i`. Remove many small files. |
| NVMe not in `lsblk` | PCIe disabled, needs an overlay, kernel branch, power | `lspci`, `dmesg | grep -i nvme`. Board notes in the armbian-boards skill. |
| USB disk resets, `uas` errors | Weak power, bad UAS support in the adapter | Powered USB hub. Disable UAS for the adapter (section 6). |

## 3. Filesystem check

Never run `fsck` on a mounted filesystem.

- Root filesystem: boot the board from another SD card, or put the card into another Linux
  computer. Then run `sudo fsck -f /dev/<partition>` on the unmounted partition.
- Other filesystems: `sudo umount <mountpoint>`, then `sudo fsck -f /dev/<partition>`.
- btrfs: do not use `fsck`. Use `sudo btrfs scrub start -B <mountpoint>` on the mounted
  filesystem. `btrfs check` only on an unmounted filesystem, and without `--repair` unless the user agrees.
- FAT (boot partitions on some boards): `sudo fsck.vfat -a /dev/<partition>`.

After a repair, look for package damage: `sudo armbianmonitor -v`.

## 4. Test an SD card or a disk

A fake card reports more space than it has. Data written after the real size is lost.

- Full test: `armbianmonitor -c <directory on the card>`. It refuses to run as root: do not use `sudo`.
  It runs `f3write`, `f3read` and `iozone`. Install `f3` and `iozone3` first. It takes long. iozone3 is in Debian
  `non-free` and Ubuntu `multiverse`.
- Only f3: `f3write <dir>` then `f3read <dir>` (package `f3`).
- Both tests fill all free space of that filesystem with test files. Ask first. Do not run them on the
  root filesystem of a running system: services fail without space. Use an empty directory on the card.
  Remove the test files after the test: `sudo sh -c 'rm -- "$1"/*.h2w' sh "<dir>"`.
- Health of SATA, USB and NVMe disks: `sudo smartctl -a /dev/<disk>` (package `smartmontools`),
  `sudo nvme smart-log /dev/nvme0` (package `nvme-cli`).
- eMMC wear: `cat /sys/block/mmcblk*/device/life_time 2>/dev/null` (if the driver shows it).
- Writes to the card: `sudo timeout 60 armbianmonitor -d mmcblk0` prints the number of pages written to the card.

Armbian reduces writes to flash: `armbian-ramlog` keeps `/var/log` in RAM and
`armbian-zram-config` puts swap in compressed RAM. Their settings are in
`/etc/default/armbian-ramlog` and `/etc/default/armbian-zram-config`.

## 5. Full disk

Find the big directories. Read-only:

```
sudo du -xh --max-depth=2 / 2>/dev/null | sort -h | tail -n 20
journalctl --disk-usage
du -sh /var/cache/apt /var/log /var/log.hdd 2>/dev/null
```

Fixes. Ask before you delete data:

- apt cache: `sudo apt clean`
- Journal: `sudo journalctl --vacuum-size=100M`
- Old kernels and unused packages: `sudo apt autoremove --purge`. Show the list to the user first.
- `/var/log` in RAM is full (`armbian-ramlog`, `SIZE=` in `/etc/default/armbian-ramlog`):
  find the program that writes much, and fix it.
- Docker data: `docker system df`. `docker system prune` removes data, so ask first.

## 6. USB disk with UAS problems

Find the adapter ID with `lsusb`, for example `152d:0578`. Armbian boot scripts pass
`usb-storage.quirks=${usbstoragequirks}`. Add the ID with the `u` flag to `armbianEnv.txt`:

```
usbstoragequirks=152d:0578:u
```

Check that `/boot/boot.cmd` uses `usbstoragequirks` first. On other boot methods, add
`usb-storage.quirks=152d:0578:u` to the kernel command line. A reboot applies it.

## Sources

- SD cards: https://docs.armbian.com/getting-started/sd-cards/
- Hardware troubleshooting: https://docs.armbian.com/user-guide/troubleshooting/
- Install to eMMC/NVMe: https://docs.armbian.com/getting-started/install-to-internal-storage/
- Storage skill: `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- `man fsck`, `man e2fsck`, `man btrfs-scrub`, `man smartctl`
