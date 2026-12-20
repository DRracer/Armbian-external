# Guests: installer ISO, cloud images, Armbian images

Parent skill: `/usr/share/armbian-agent-skills/armbian-virtualization/SKILL.md`. Install libvirt first (its section 3).
Ask before you remove a VM or a disk image.

## Guest from an installer ISO

```
sudo virt-install \
  --name debian-vm \
  --memory 2048 \
  --vcpus 2 \
  --boot uefi \
  --cdrom /var/lib/libvirt/images/<installer>.iso \
  --disk size=16 \
  --osinfo debian13 \
  --network network=default \
  --graphics vnc \
  --noautoconsole
```

- `--disk size=16` creates a new 16 GiB image in the default location.
- The ISO must match the guest architecture: an `arm64` ISO on an arm64 host.
- Use the installer over VNC (through an SSH tunnel), or in virt-manager, or in Cockpit.

## Cloud-init and Secure Boot

An unsigned guest system does not boot with Secure Boot firmware. Plain `--boot uefi` can select that firmware.
An Armbian UEFI image then stops at "Access Denied". For such a guest use the form from `man virt-install`:
`--boot uefi,firmware.feature0.name=secure-boot,firmware.feature0.enabled=no`.

Cloud images of Debian and Ubuntu need cloud-init data for the first login.
`virt-install --cloud-init=?` lists the keys, for example `root-ssh-key=<public key file>`.
A password belongs in a file with mode 600 (`root-password-file=`), never on the command line.

## Run an Armbian UEFI image as a guest

- Boards `uefi-arm64` and `uefi-x86` have images for virtual machines. Download pages:
  https://www.armbian.com/uefi-arm64/ and https://www.armbian.com/uefi-x86/.
- Take the `cloud` image with the `.img.qcow2` ending. A raw `.img` also works after
  `qemu-img convert -f raw -O qcow2 <file>.img <file>.qcow2`.
- A stable link that redirects to the current file: `https://dl.armbian.com/uefi-arm64/Trixie_cloud_minimal-qcow2`.
  Use `uefi-x86` for an amd64 host. Check that the link answers before you use it.

```
f=/var/lib/libvirt/images/armbian-vm.qcow2
sudo test -e "$f" && echo "file exists: use another name" ||
	{ t=$(sudo mktemp "$f.XXXXXX") && sudo curl -fL -o "$t" https://dl.armbian.com/uefi-arm64/Trixie_cloud_minimal-qcow2 &&
		sudo ln "$t" "$f" && echo "download OK"; sudo rm -f "$t"; }
sudo qemu-img info /var/lib/libvirt/images/armbian-vm.qcow2      # file format must be qcow2
```

The file can be the disk of a VM that exists: a download over it destroys that VM. Use one file name for each VM.
Then run the `--import` command of section 5 of the parent skill with that file name.

- The console of these images is `tty1`, the screen. `virsh console` shows no login prompt. Use VNC or SSH.
- Find the address: `sudo virsh net-dhcp-leases default`. Then `ssh root@<address>`.
- The first login is the same as on a board: user `root`, password `1234`, then a new password and a user.
- The root file system does not grow at the first boot: the image defers the resize until the first login.
  Resize the image before the first boot.
- A VM test proves the image, not the hardware of a board.

Images from your own build: add `ENABLE_EXTENSIONS=image-output-qcow2` to the build command.
Read `/usr/share/armbian-agent-skills/armbian-build/SKILL.md`.

## Armbian test VMs (module_armbian_kvmtest)

Armbian test VMs, for developers, x86 host. The module downloads Armbian cloud images and creates VMs
with `kvmtest` in the name, for example `01-kvmtest-Forky_cloud_minimal`:

```
sudo armbian-config --api module_armbian_kvmtest help
sudo armbian-config --api module_armbian_kvmtest list
```

`install` gives the guests a known default password: test use only. `remove` deletes all VMs with
`kvmtest` in the name and their disks: ask first. `save`, `restore` and `drop` handle a snapshot named `initial-state`.
