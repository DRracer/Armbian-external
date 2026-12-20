---
name: armbian-storage
description: Disks, partitions and file systems on Armbian - lsblk, blkid, fdisk, parted, grow a partition, root resize at first boot, /boot and armbianEnv.txt, ext4 or btrfs root, btrfs subvolumes and snapshots (armbian-snapshot), fstab with UUID and nofail, USB disks, SMART, NVMe, SD card health, RAID (mdadm, btrfs), LVM, ZFS, NFS, Samba, read-only root (overlayroot), encrypted data disks (LUKS), backups (rsync, btrfs send, Duplicati), wipe a disk. Use when the user asks about a disk, partition, mount, "disk full", a new drive, a share, a backup, a snapshot, RAID, NAS or SD card problems.
---

# Armbian storage

Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.

Ask the user before you:

- create, delete or change a partition, or format (`mkfs`) a device,
- wipe, erase or overwrite a disk, or remove data,
- change `/etc/fstab`, `/etc/crypttab` or `/boot/armbianEnv.txt`,
- reboot.

Show the device name, its size and model, and its current content before the user agrees.
A wrong device name destroys data. The root disk is never a target.

## 1. Look at the disks

No root needed:

```
lsblk -o NAME,SIZE,TYPE,FSTYPE,LABEL,MOUNTPOINTS,MODEL
lsblk -f                      # file systems and UUIDs
findmnt /                     # root device, file system and options
df -hT                        # free space per file system
cat /etc/fstab
```

With root: `sudo blkid`, `sudo fdisk -l /dev/<disk>`, `sudo parted /dev/<disk> unit MiB print`.

Device names:

| Name | Device |
|---|---|
| `mmcblk0`, `mmcblk1` | SD card or eMMC. The number can change between kernels: check `MODEL` and size. `mmcblk*boot0` are eMMC boot areas: never touch them. |
| `nvme0n1` | NVMe disk. Partitions: `nvme0n1p1`. |
| `sda`, `sdb` | SATA, USB or UFS disk. Partitions: `sda1`. |
| `zram0`, `zram1` | Compressed RAM: swap and `/var/log`. Not a disk. |
| `mtdblock0` | SPI flash. It often holds the boot loader. Do not write to it. |

## 2. Armbian disk layout

- Root file system label: `armbi_root`. A separate `/boot` partition has the label `armbi_boot`; an EFI partition has `armbi_efi`.
- Most U-Boot boards have one partition: root, with `/boot` as a directory in it.
  Images with a btrfs or encrypted root, and some boards, have a separate `/boot` partition.
- x86 and UEFI arm64 images: EFI partition on `/boot/efi`, GRUB.
- U-Boot boards: `/boot/armbianEnv.txt` holds boot settings (`rootdev=`, `rootfstype=`, `overlays=`, `extraargs=`).
  `/boot/boot.cmd` says "DO NOT EDIT". A bad `armbianEnv.txt` can stop the boot: ask first, keep a copy.
- At first boot `armbian-resize-filesystem.service` grows the root partition and file system to the disk.

For resize details, btrfs subvolumes, snapshots and the boot layout, read
`/usr/share/armbian-agent-skills/armbian-storage/references/layout.md`.

## 3. A new data disk

1. Find the disk: `lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINTS,MODEL`. Ask the user which disk.
2. If it has partitions with data, ask again. Then partition and format it:

```
sudo wipefs -a /dev/sdX                                  # erases signatures: ask first
sudo parted -s /dev/sdX mklabel gpt mkpart data ext4 0% 100%
sudo mkfs.ext4 -L data /dev/sdX1
```

3. Mount it with its UUID in `/etc/fstab` (section 4).

File system choice:

| File system | Use |
|---|---|
| ext4 | Default. Robust. Good for SD cards and single disks. |
| btrfs | Snapshots, compression, checksums, RAID 1. Package `btrfs-progs`. |
| xfs | Large files. Cannot shrink. Package `xfsprogs`. |
| exfat | USB sticks shared with Windows or macOS. Package `exfatprogs`. No Linux permissions. |
| ZFS | Pools with checksums. Needs DKMS and much RAM. See RAID, LVM and ZFS below. |

## 4. fstab

Always mount data disks by `UUID=`. Device names like `sda1` can change at boot.
Add `nofail` to every data disk: without it, a missing disk stops the boot in emergency mode.

```
UUID=<uuid>  /mnt/data  ext4  defaults,noatime,nofail,x-systemd.device-timeout=10s  0  2
```

USB disk that is not always connected: mount it on first access.

```
UUID=<uuid>  /mnt/usb  ext4  defaults,nofail,noauto,x-systemd.automount,x-systemd.idle-timeout=300  0  0
```

Apply and check. Do this before any reboot:

```
sudo cp /etc/fstab /etc/fstab.bak
sudo mkdir -p /mnt/data
sudoedit /etc/fstab
sudo findmnt --verify
sudo systemctl daemon-reload
sudo mount -a
findmnt /mnt/data
```

If `findmnt --verify` or `mount -a` fails, fix or restore the backup before a reboot.

## 5. USB disks and the desktop user

- On a desktop, the user mounts USB disks without root: `udisksctl mount -b /dev/sdX1`.
- Before unplugging: `udisksctl unmount -b /dev/sdX1`, then `udisksctl power-off -b /dev/sdX`.
- Many USB-SATA bridges on boards need more power than a USB port gives. Errors in `dmesg`
  such as `reset high-speed USB device` often mean low power. Use a powered hub or disk.
- USB-SATA bridges with UAS problems: Armbian boot scripts pass `usb-storage.quirks=${usbstoragequirks}`.
  Set `usbstoragequirks=<vid>:<pid>:u` in `/boot/armbianEnv.txt` (IDs from `lsusb`). Ask first, then reboot.

## 6. Grow a file system

The root grows at first boot. To grow later (for example after a disk copy to a bigger disk):

```
sudo growpart /dev/mmcblk0 1           # disk, partition number; package cloud-guest-utils
sudo resize2fs /dev/mmcblk0p1          # ext4, online
sudo btrfs filesystem resize max /     # btrfs, online; use the mount point
sudo xfs_growfs /                      # xfs, online
```

`growpart` works only if the partition is the last one on the disk.
Shrinking needs an unmounted ext4 file system: boot from another medium.

## 7. Disk health

```
sudo smartctl -H -i /dev/sda           # health and model; package smartmontools
sudo smartctl -a /dev/sda              # all attributes, error log
sudo smartctl -t short /dev/sda        # self-test; read the result later with -a
sudo nvme list                         # package nvme-cli
sudo nvme smart-log /dev/nvme0
```

- USB enclosures can hide SMART. Try `sudo smartctl -d sat -a /dev/sda`.
- SD cards and eMMC have no SMART. Check the kernel log: `dmesg | grep -iE 'mmc|i/o error|ext4-fs error|btrfs'`.
- SD card speed and fake capacity: `armbianmonitor -c /path/on/card` (needs packages `f3` and `iozone3`).
  `f3write` and `f3read` test free space without data loss. `f3probe --destructive` erases the card: ask first.
- Write activity to a disk: `sudo timeout 60 armbianmonitor -d mmcblk0`. It runs until Ctrl+C: `timeout` stops it.
- Armbian keeps `/var/log` in RAM (`armbian-ramlog`, settings in `/etc/default/armbian-ramlog`) to reduce SD card wear.

## 8. Move the system to another disk

Use `armbian-install` (eMMC, NVMe, SATA, USB). It erases the target. See the `armbian` skill:
`/usr/share/armbian-agent-skills/armbian/SKILL.md`, section "Install to another disk".
Some boards boot from NVMe only with a boot loader in SPI flash or eMMC. Board notes are in
`/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`.

## 9. RAID, LVM, ZFS, network shares, read-only root

| Task | Tool |
|---|---|
| Software RAID 1/5/6/10 | `mdadm` |
| Flexible volumes, grow online | LVM (`lvm2`) |
| Mirror with checksums | btrfs RAID 1 |
| ZFS pools | `sudo armbian-config --api module_zfs install` (installs headers, `zfs-dkms`, `zfsutils-linux`) |
| Mount an NFS share | `sudo armbian-config --api module_nfs install` (installs `nfs-common`), then fstab |
| NFS server | package `nfs-kernel-server`, exports in `/etc/exports.d/` |
| Windows share (SMB) server | `sudo armbian-config --api module_samba install` |
| Mount an SMB share | package `cifs-utils`, fstab type `cifs` |
| Read-only root, changes in RAM | `sudo armbian-config --api module_overlayfs install` |

For RAID, LVM and ZFS, read `/usr/share/armbian-agent-skills/armbian-storage/references/raid-lvm-zfs.md`.
For NFS, Samba, SMB mounts and overlayroot, read `/usr/share/armbian-agent-skills/armbian-storage/references/shares.md`.

## 10. Encrypted data disk (LUKS)

The root encryption of Armbian images is set at install time (`armbian-install --encrypt`).
For a data disk:

```
sudo cryptsetup luksFormat /dev/sdX1          # erases the partition: ask first
sudo cryptsetup open /dev/sdX1 data
sudo mkfs.ext4 -L data /dev/mapper/data
```

Unlock at boot: add `data UUID=<luks-uuid> none luks,nofail` to `/etc/crypttab` and
`/dev/mapper/data /mnt/data ext4 defaults,nofail 0 2` to `/etc/fstab`. The boot then asks for the passphrase.
`<luks-uuid>` is the UUID of `/dev/sdX1` from `sudo blkid`. The user types passphrases, never the agent.

## 11. Backups and snapshots

- Files: `sudo rsync -aAXH --delete /source/ /backup/target/`. Test with `--dry-run` first.
- btrfs root with package `armbian-snapshots`: snapshots before and after each apt change.
  `sudo armbian-snapshot list`, `sudo armbian-snapshot create "<text>"`. Restore: ask first.
- Web based backup: `sudo armbian-config --api module_duplicati install` (container, port 8200).

For a full disk image, btrfs send and restore steps, read
`/usr/share/armbian-agent-skills/armbian-storage/references/backup.md`.

## 12. Wipe a disk

Ask the user. Show `lsblk` of the disk. Get an explicit yes with the device name.

```
sudo wipefs -a /dev/sdX                   # removes partition table and file system signatures
sudo blkdiscard /dev/sdX                  # SSD, NVMe, eMMC: discards all blocks, fast
sudo dd if=/dev/zero of=/dev/sdX bs=4M status=progress   # any disk, slow
```

## 13. Disk full

```
df -hT
sudo du -xh --max-depth=1 / | sort -h | tail -15
sudo journalctl --disk-usage
sudo apt clean
```

btrfs: `sudo btrfs filesystem usage /`. Old snapshots use space: `sudo armbian-snapshot list`.
Docker data is in `/var/lib/docker`: see `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.
Swap and zram: see `/usr/share/armbian-agent-skills/armbian-monitoring/SKILL.md`.
Disk errors in logs: see `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md`.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `config/storage.md` (install, read-only FS, NFS, ZFS, memory), `getting-started/install-to-internal-storage.md`,
  `user-guide/troubleshooting.md` (SD cards, power)
- Forum: https://forum.armbian.com (board sections)
- Man pages: `man fstab`, `man systemd.mount`, `man lsblk`, `man parted`, `man cryptsetup`, `man crypttab`
- Debian wiki: https://wiki.debian.org/fstab, https://wiki.debian.org/Btrfs, https://wiki.debian.org/SoftwareRAID, https://wiki.debian.org/LVM
- Arch wiki: https://wiki.archlinux.org/title/Fstab, https://wiki.archlinux.org/title/Dm-crypt
- btrfs: https://btrfs.readthedocs.io, OpenZFS: https://openzfs.github.io/openzfs-docs/
