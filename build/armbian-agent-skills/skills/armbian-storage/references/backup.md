# Backups on Armbian

Keep a backup on another device than the source. A copy on the same SD card is no backup.
Test a restore before the user depends on a backup.

## Files with rsync

```
sudo rsync -aAXH --delete --dry-run /home/ /mnt/backup/home/
sudo rsync -aAXH --delete /home/ /mnt/backup/home/
```

- `-aAXH`: keep permissions, ACLs, extended attributes and hard links.
- `--delete` removes files in the target that are gone in the source. Show the dry run first.
- A trailing `/` on the source copies its content, not the directory itself.
- Over SSH: `rsync -aAXH /home/ user@host:/backup/home/`.

Whole root to a backup disk (the system runs):

```
sudo rsync -aAXH --delete --exclude='/dev/*' --exclude='/proc/*' --exclude='/sys/*' --exclude='/run/*' \
  --exclude='/tmp/*' --exclude='/mnt/*' --exclude='/media/*' --exclude='/lost+found' / /mnt/backup/root/
```

Each path has its own `--exclude`: this works in every shell.

To copy the system to a new boot disk, use `armbian-install`, not rsync: it also writes the boot loader.

## Versioned backups

| Tool | Package | Note |
|---|---|---|
| BorgBackup | `borgbackup` | Deduplication, encryption, local or SSH target |
| restic | `restic` | Deduplication, encryption, many cloud targets |
| Duplicati | `sudo armbian-config --api module_duplicati install` | Web interface on port 8200, container |
| btrbk | `btrbk` | Scheduled btrfs snapshots and `btrfs send` |

Duplicati: the module asks for an encryption key and a web interface password in dialog boxes.
It mounts the whole root read-only in the container as `/source`. Its data is in `/armbian/duplicati/`.

## btrfs snapshots and send

A snapshot is on the same disk. It protects against mistakes, not against a disk failure.
`btrfs send` copies a read-only snapshot to another btrfs disk.

```
sudo mkdir -p /.snaps
sudo btrfs subvolume snapshot -r / /.snaps/root-1
sudo btrfs send /.snaps/root-1 | sudo btrfs receive /mnt/backup/
```

Next time, send only the changes against the previous snapshot:

```
sudo btrfs subvolume snapshot -r / /.snaps/root-2
sudo btrfs send -p /.snaps/root-1 /.snaps/root-2 | sudo btrfs receive /mnt/backup/
```

The target must be btrfs. Keep the parent snapshot on both sides.
A snapshot does not contain nested subvolumes. List them: `sudo btrfs subvolume list /`. If `/home` or another
path is a subvolume of its own, make a snapshot of it and send it too. Else the backup has no files from it.
On a root with `armbian-snapshots`, use `armbian-snapshot` for system snapshots. See `layout.md` in this directory:
`/usr/share/armbian-agent-skills/armbian-storage/references/layout.md`.

## Full disk image

Copies every block, also the boot loader. The source must not be in use: boot the board from another medium,
or read the SD card in another computer.

The user must be able to write the target directory. On a root-owned disk, make a private one first:
`sudo install -d -m 700 -o "$USER" /mnt/backup/$USER`.

```
bash -o pipefail -c 'sudo dd if=/dev/mmcblk1 bs=4M status=progress | gzip > /mnt/backup/$USER/board.img.gz' &&
	gzip -t /mnt/backup/$USER/board.img.gz && echo "image OK"
```

Only `dd` runs as root. The user's shell writes the image file. Accept the image only when the command prints `image OK`. With `pipefail`, a read error of `dd` fails the command.

Restore writes over the whole target disk. Ask first, check the device name twice:

```
sudo gzip -t /mnt/backup/$USER/board.img.gz &&
	bash -o pipefail -c 'sudo gunzip -c /mnt/backup/$USER/board.img.gz | sudo dd of=/dev/sdX bs=4M status=progress conv=fsync'
```

`gzip -t` checks the image first: a damaged image must not reach the disk.

Armbian also ships `ddbr`: an interactive tool that backs up and restores the eMMC to `/ddbr`.
The user runs it in a terminal.

## Sources

- Man pages: `man rsync`, `man btrfs-send`, `man btrfs-receive`, `man dd`
- Armbian: `software/duplicati.md`
- BorgBackup: https://borgbackup.readthedocs.io, restic: https://restic.readthedocs.io
- Arch wiki: https://wiki.archlinux.org/title/Rsync#Full_system_backup
