# Storage pools, disk images, removing a VM

Parent skill: `/usr/share/armbian-agent-skills/armbian-virtualization/SKILL.md`.
Ask before you remove a pool, a volume or a disk image.

- Default image folder: `/var/lib/libvirt/images/`. It is on the root disk: an SD card fills and wears.
- VM definitions: `/etc/libvirt/qemu/<vm>.xml`. Change them with `virsh edit`, not by hand.
- `virt-install` creates a pool for a folder at first use. List: `sudo virsh pool-list --all`, `sudo virsh vol-list <pool>`.

A pool on another disk. Mount the disk first: `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`.

```
sudo virsh pool-define-as vmdisk dir --target /mnt/disk/vm
sudo virsh pool-build vmdisk
sudo virsh pool-start vmdisk
sudo virsh pool-autostart vmdisk
```

New VMs then use `--disk pool=vmdisk,size=16`.

Move the disk of an existing VM:

1. `sudo virsh shutdown <vm>`. The command returns at once: wait until `sudo virsh domstate <vm>` prints `shut off`.
   If the guest does not stop, ask the user. Do not move the image of a running guest.
2. `sudo virsh domblklist <vm>` gives the image path.
3. Move the file with `sudo mv -n <image> <new folder>/`. `-n` does not write over a file. Check that the old path is gone.
4. `sudo virsh edit <vm>`: change the path in `<source file='...'/>`.
5. `sudo virsh start <vm>`.

## Remove a VM

Ask first. Show `sudo virsh domblklist <vm>` to the user and keep the list of paths.

1. `sudo virsh shutdown <vm>`, then wait until `sudo virsh domstate <vm>` prints `shut off`.
2. Run one of these two commands, not both:

| Choice | Command |
|---|---|
| Keep the disk images | `sudo virsh undefine <vm> --nvram` |
| Delete the disk images that the user approves | `sudo virsh undefine <vm> --nvram --storage <target>,<target>` |

- `undefine` fails when the VM has snapshots. List them with `sudo virsh snapshot-list <vm>`.
  Ask the user, then delete each one first: `sudo virsh snapshot-delete <vm> <name>`.
- `<target>` is the first column of `domblklist`, for example `vda`. Name only the disks that the user approves.
- Do not use `--remove-all-storage`: it also deletes a volume that another VM uses, for example a shared ISO.
  Check each path against the other VMs first: `sudo virsh domblklist <other-vm>`.
- libvirt deletes only images in a storage pool. For another image it prints that the volume needs manual removal.
  Read the output. Remove such a file with `sudo rm <path>` only after the user approves that path.
