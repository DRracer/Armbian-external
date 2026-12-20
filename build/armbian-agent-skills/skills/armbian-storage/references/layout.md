# Armbian disk layout, root resize, btrfs and snapshots

## Partitions of an Armbian image

The build framework (`lib/functions/image/partitioning.sh` in armbian/build) makes these partitions:

| Partition | Label | When |
|---|---|---|
| BIOS boot | - | Some x86 images |
| EFI, FAT, on `/boot/efi` | `armbi_efi` | x86 and UEFI arm64 images |
| `/boot`, ext4 or FAT | `armbi_boot` | Images with a btrfs, encrypted or LVM root, and boards that need it |
| root, ext4, btrfs, f2fs or nilfs2 | `armbi_root` | Always, except NFS root |

Most U-Boot images: one ext4 partition. `/boot` is a directory on it.
The boot loader (U-Boot) sits in the free space before the first partition, or in SPI flash or eMMC boot areas.
Do not create a partition in the first 16 MiB of a boot disk.

Check this machine:

```
lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS
for m in / /boot /boot/efi; do findmnt -o TARGET,SOURCE,FSTYPE,OPTIONS "$m"; done
```

## armbianEnv.txt (U-Boot boards)

File: `/boot/armbianEnv.txt`. One `key=value` per line. `/boot/boot.scr` (built from `/boot/boot.cmd`) reads it.
Keys that the boot scripts read:

| Key | Meaning |
|---|---|
| `rootdev` | Root device, for example `UUID=...` or `/dev/mapper/armbian-root` |
| `rootfstype` | `ext4`, `btrfs`, ... |
| `fdtfile` | Device tree file under `/boot/dtb/` |
| `overlay_prefix`, `overlays`, `user_overlays` | Device tree overlays. See the `armbian-hardware` skill. |
| `console` | `display`, `serial` or `both` |
| `verbosity` | Kernel log level at boot, `1` to `7` |
| `bootlogo` | `true` shows the boot splash (Plymouth) in place of kernel messages |
| `extraargs` | More kernel command line options |
| `usbstoragequirks` | USB storage quirks, `vid:pid:u` |
| `docker_optimizations` | `on` adds memory cgroup options to the kernel command line |

Not every boot script reads every key. Check: `grep -o '\${[a-z_]*}' /boot/boot.cmd | sort -u`.
Some boards (Odroid with `boot.ini`) have no `armbianEnv.txt`. Raspberry Pi images use `/boot/firmware/config.txt`.

Before a change: make a backup (`sudo cp /boot/armbianEnv.txt /boot/armbianEnv.txt.bak`). A reboot applies the change. Ask first.
If the board does not boot, the user mounts the SD card on another computer and restores the backup.

## Root resize at first boot

Service: `armbian-resize-filesystem.service`. Script: `/usr/lib/armbian/armbian-resize-filesystem`.
Log: `/var/log/armbian-hardware-monitor.log`.

What it does:

1. Grows the root partition to the end of the disk. It leaves a spare area: 5% on media up to 4 GiB,
   2% up to 8 GiB, 1% on bigger media. The end is aligned to 16 MiB.
2. Grows the file system: `resize2fs` (ext4), `btrfs filesystem resize max` (btrfs), `xfs_growfs` (xfs).
3. Encrypted root: grows the partition and the LUKS container.
4. Disables itself when done. Some cases need a reboot to finish: it runs again at the next boot.

Control files. Create them on the SD card before the first boot:

| File | Effect |
|---|---|
| `/root/.no_rootfs_resize` | No resize. |
| `/root/.rootfs_resize` | One line: the new end of the root partition. `80%` of the disk, `<n>s` sectors, or `<n>B` bytes. If 1 GiB or more stays free, the script makes one more partition in it. |

The script grows only the last partition, and never shrinks.

Check the result:

```
systemctl status armbian-resize-filesystem
grep -A3 -i resize /var/log/armbian-hardware-monitor.log | tail -20
lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINTS
```

## btrfs root

Images built with `ROOTFS_TYPE=btrfs`:

- Root is the subvolume `@`, set as default subvolume. A copy made by `armbian-install` also has `subvol=@` in fstab.
- Mount options in fstab: `commit=120`. A copy made by `armbian-install` adds `compress=lzo`. Check: `findmnt -o OPTIONS /`.
- Metadata has two copies (`-m dup`).
- Extra subvolumes (`@home`, `@var`, ...) exist only if the image adds them. Check:

```
sudo btrfs subvolume list /
sudo btrfs filesystem usage /
sudo btrfs scrub start -B /          # reads all data and checks the checksums
sudo btrfs device stats /            # error counters
```

Compressed size of files: `sudo compsize -x /` (package `btrfs-compsize`). Shared and exclusive size: `sudo btrfs filesystem du -s <dir>`.

## Snapshots with armbian-snapshots

Package `armbian-snapshots` (depends on `snapper`). It does nothing on a non-btrfs root.

- At boot, service `armbian-snapshots.service` sets up the snapper config `root` and the subvolume `/.snapshots`.
- The snapper apt hook makes a snapshot before and after each package change. These are marked important: 2 to 5 stay.
  Other snapshots (one at each boot) stay from 2 to 10.
- A separate `/boot` partition is not in a btrfs snapshot. The package copies `/boot` into the root before each snapshot. A restore copies it back.
- GRUB machines: boot menu "Armbian snapshots". A snapshot boots with a RAM overlay: changes are lost at reboot.
- U-Boot boards: press S at boot to open a snapshot menu. Wait time: `SNAPSHOT_MENU_TIMEOUT` in `/etc/default/armbian-snapshots`.
  After a change, run `sudo update-initramfs -u`.

Commands:

```
sudo armbian-snapshot list
sudo armbian-snapshot create "before my change"
sudo armbian-snapshot restore            # restores the booted snapshot
sudo armbian-snapshot restore 12         # restores snapshot 12
sudo armbian-snapshot restore --with-home 12
```

Restore makes the snapshot the root again. `/home` stays as it is, unless `--with-home`.
Ask the user before a restore. Reboot after it (ask first).

If there is no snapshot config on a btrfs root: `sudo systemctl start armbian-snapshots.service`.
Plain snapper also works: `sudo snapper -c root list`.

## Encrypted root

Images with an encrypted root: `/boot` is separate and not encrypted. The root is `/dev/mapper/armbian-root`.
`armbianEnv.txt` has `cryptdevice=UUID=<luks-uuid>:armbian-root`.
Images that unlock the root with a key file (`/etc/rootfs.key`) share one LUKS key in all copies.

- Check: `sudo armbian-config --api module_luks_rekey status`. Exit code 0: the root still uses the image key.
- New keys: the user runs `sudo armbian-config --api module_luks_rekey run` in a terminal. It asks in a dialog box.
  It re-encrypts the whole root in the background. On an SD card, about 2 minutes per GiB.
- Progress: `/var/log/armbian-luks-rekey.log`.
