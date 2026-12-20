# RAID, LVM and ZFS on Armbian

All commands below erase or change disks. Ask the user before each one that creates,
adds or removes a device. Show `lsblk -o NAME,SIZE,MODEL,FSTYPE,MOUNTPOINTS` first.

Small boards: put RAID disks on SATA or NVMe, not on one shared USB hub. USB disks
reset under load and drop out of an array. A board without enough power for two disks
drops a disk at spin-up.

## mdadm software RAID

Package `mdadm`.

```
cat /proc/mdstat                                       # state of all arrays
sudo mdadm --detail /dev/md0
```

Create a RAID 1 of two empty partitions:

```
sudo mdadm --create /dev/md0 --level=1 --raid-devices=2 /dev/sda1 /dev/sdb1
sudo mkfs.ext4 -L raid /dev/md0
sudo mdadm --detail --scan | sudo tee -a /etc/mdadm/mdadm.conf
sudo update-initramfs -u
```

Mount `/dev/md0` by UUID with `nofail` in `/etc/fstab`.

Replace a failed disk:

```
sudo mdadm /dev/md0 --fail /dev/sdb1 --remove /dev/sdb1
# change the disk, partition it like the other one
sudo mdadm /dev/md0 --add /dev/sdb1
watch cat /proc/mdstat
```

Mail on failure: `MAILADDR` in `/etc/mdadm/mdadm.conf`.

## LVM

Package `lvm2`.

```
sudo pvs; sudo vgs; sudo lvs                           # state
sudo pvcreate /dev/sdb1
sudo vgcreate data /dev/sdb1
sudo lvcreate -n files -L 100G data
sudo mkfs.ext4 /dev/data/files
```

Grow a volume and its file system in one step: `sudo lvextend -r -L +50G /dev/data/files`.
Add a disk to the group: `sudo pvcreate /dev/sdc1`, then `sudo vgextend data /dev/sdc1`.

## btrfs RAID

Package `btrfs-progs`.

```
sudo mkfs.btrfs -L pool -d raid1 -m raid1 /dev/sda /dev/sdb
sudo mount /dev/sda /mnt/pool                         # any member device
sudo btrfs filesystem usage /mnt/pool
sudo btrfs device stats /mnt/pool
```

Add a disk to an existing btrfs and convert to RAID 1:

```
sudo btrfs device add /dev/sdb /mnt/pool
sudo btrfs balance start -dconvert=raid1 -mconvert=raid1 /mnt/pool
```

Do not use btrfs RAID 5 or 6 for data you need: the btrfs documentation marks them unstable.
Scrub once a month: `sudo btrfs scrub start -B /mnt/pool`.

## ZFS

Install with armbian-config. It installs the kernel headers, then `zfs-dkms` and `zfsutils-linux`:

```
sudo armbian-config --api module_zfs install
sudo armbian-config --api module_zfs status            # exit code 0: installed
```

- DKMS builds the module for the running kernel. This takes many minutes on a small board.
- A new kernel can be too new for the ZFS version. Check before a kernel change:
  `sudo armbian-config --api module_zfs kernel_max` prints the newest kernel that the available `zfs-dkms` supports
  (it reads the OpenZFS release data from the network). `module_zfs zfs_installed_version` prints the installed ZFS version.
  Compare `kernel_max` with the new kernel version. See the `armbian` skill for kernel changes.
- ZFS uses up to half of the RAM for its cache (ARC). On boards with 4 GB RAM or less, limit it.
  `module_zfs tune` opens a dialog box: the user runs it. Settings go to `/etc/modprobe.d/zfs.conf`.
- 32-bit boards (armhf): the module does not support them.

Basic use:

```
sudo zpool create -o ashift=12 tank mirror /dev/disk/by-id/<disk1> /dev/disk/by-id/<disk2>
sudo zfs create -o compression=lz4 tank/data
zpool status
zfs list
sudo zpool scrub tank
```

Use `/dev/disk/by-id/` names for pool members: `sda` names can change.
Import a pool from another machine: `sudo zpool import` (list), then `sudo zpool import <name>`.

## Sources

- Debian wiki: https://wiki.debian.org/SoftwareRAID, https://wiki.debian.org/LVM, https://wiki.debian.org/ZFS
- btrfs: https://btrfs.readthedocs.io (pages "Volume management", "Status")
- OpenZFS: https://openzfs.github.io/openzfs-docs/
- Armbian: `config/storage.md` (ZFS)
