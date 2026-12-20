---
name: armbian-virtualization
description: Virtual machines on an Armbian board or PC - check that KVM works (/dev/kvm, kvm-ok, EL2 on arm64), choose between libvirt with virsh and virt-install, Cockpit with the machines plugin, virt-manager and Proxmox VE, packages per architecture (qemu-system-arm, qemu-system-x86, qemu-efi-aarch64, ovmf, libvirt-daemon-system, virtinst), create a UEFI guest from a cloud image or an ISO, NAT and bridged guest networks, storage pools and disk images, everyday virsh commands (list, start, shutdown, console, autostart, snapshot), run an Armbian UEFI image as a guest, slow emulation of another architecture, memory limits on small boards, the groups libvirt and kvm. Use when the user asks to run or create a virtual machine or VM, asks about KVM, QEMU, libvirt, virsh, virt-install, virt-manager, Cockpit, Proxmox, a hypervisor, a Windows or Linux guest, "/dev/kvm missing", or why a VM is slow or does not start.
---

# Armbian virtualization

Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.

Ask the user before you:

- install Proxmox VE or Cockpit (`module_proxmox`, `module_cockpit`): they change the network setup and want a reboot,
- change the network that the agent's connection uses (a bridge on the LAN port),
- remove a VM, a snapshot, a disk image or a storage pool,
- change the kernel or the boot settings, or reboot.

Containers are not virtual machines. For Docker and Podman read
`/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.

## 1. Does KVM work on this machine

```
uname -m                                   # aarch64, x86_64, armv7l, riscv64
ls -l /dev/kvm                             # must exist; group kvm
free -h                                    # RAM for guests
command -v virsh virt-install qemu-img
sudo dmesg | grep -iE 'kvm|started at EL'
sudo apt install cpu-checker               # trixie, noble, resolute: amd64 and arm64
sudo kvm-ok
```

| Result | Meaning |
|---|---|
| `/dev/kvm` exists | KVM works. Guests of the same architecture run at near native speed. |
| arm64: `CPU: All CPU(s) started at EL2` and `kvm [1]: ... initialized successfully` | The boot loader starts the kernel in EL2. KVM works. |
| arm64: `started at EL1`, or `kvm [1]: HYP mode not available` | The boot loader starts the kernel in EL1. KVM cannot work. No user space fix. |
| x86: no `/dev/kvm`, `kvm-ok` says "KVM acceleration can NOT be used" | Enable Intel VT-x or AMD-V in the firmware setup. The user does it. |
| No `kvm` line at all | The kernel has no KVM. `zgrep -E 'CONFIG_KVM[= ]' /proc/config.gz` if that file exists. |

- The fix for EL1 is a boot loader or kernel change. Ask the user. Read
  `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md` for the board.
- 32-bit ARM (`armv7l`): the mainline kernel has no KVM host since Linux 5.7. Only emulation.
- Inside a VM: KVM needs nested virtualization on the outer host.
- The Armbian `cloud` kernel of the UEFI images is a guest kernel. Its arm64 configuration has no KVM host.

## 2. Choices

| Tool | Use it for | Install |
|---|---|---|
| libvirt with `virsh` and `virt-install` | Command line, scripts, headless boards. Start here. | Section 3 |
| Cockpit with the machines plugin | Web interface for VMs on one host. Uses libvirt. | Section 9 |
| virt-manager | Desktop application. Uses libvirt, local or over SSH. | `sudo apt install virt-manager` |
| Proxmox VE | A full hypervisor platform with its own web interface. Takes over the host. | Section 9 |
| `module_armbian_kvmtest` | Armbian test VMs for developers, x86 hosts. | Section 6 |

Use one of libvirt (with Cockpit, virt-manager) or Proxmox VE on a host. Do not mix them.

## 3. Install libvirt and QEMU

The package names are the same on Debian trixie, Ubuntu noble and Ubuntu resolute.

| Host (`dpkg --print-architecture`) | QEMU package | UEFI firmware for guests |
|---|---|---|
| `arm64` | `qemu-system-arm` | `qemu-efi-aarch64` (files in `/usr/share/AAVMF/`) |
| `amd64` | `qemu-system-x86` | `ovmf` (files in `/usr/share/OVMF/`) |

First line: arm64 host. Second line: amd64 host. Run one.

```
sudo apt install qemu-system-arm qemu-efi-aarch64 qemu-utils libvirt-daemon-system libvirt-clients virtinst
sudo apt install qemu-system-x86 ovmf qemu-utils libvirt-daemon-system libvirt-clients virtinst
```

- `qemu-utils` has `qemu-img`. `libvirt-clients` has `virsh`. `virtinst` has `virt-install`.
- `qemu-kvm` is not a real package on these releases. Do not install it.
- `qemu-system` installs the emulators of all architectures. It is large.
- arm64 guests boot through UEFI only. They need `qemu-efi-aarch64`.

Check:

```
systemctl is-active libvirtd.socket libvirtd       # the socket starts libvirtd on demand
sudo virsh version
sudo virsh domcapabilities | grep -A3 '<os '        # firmware "efi" must be in the list
```

### Users and groups

`sudo virsh` and `sudo virt-install` use the system connection `qemu:///system`. This skill uses it.
Without `sudo`, `virsh` can use the per-user connection `qemu:///session`. That one has other VMs and no NAT network.

To work without `sudo`, add the user to the groups, then log in again:

```
sudo usermod -aG libvirt,kvm <user>
virsh --connect qemu:///system list --all
```

- Or set `LIBVIRT_DEFAULT_URI=qemu:///system` in the environment of the user.
- A member of `libvirt` can control all VMs and host disks. It is equal to root access. Tell the user.
- `kvm` gives access to `/dev/kvm`. A plain `qemu-system-*` command without libvirt needs it.

## 4. Networks for guests

| Network | Guest address | Reachable from the LAN |
|---|---|---|
| NAT network `default` (bridge `virbr0`, DHCP from libvirt) | Private, from libvirt | No. The guest reaches the LAN and the internet. |
| Bridge to the LAN, for example `br0` | From the LAN router | Yes |

Start the NAT network and keep it at boot:

```
sudo virsh net-start default
sudo virsh net-autostart default
sudo virsh net-list --all
sudo virsh net-dhcp-leases default          # guest addresses
```

Bridge: create `br0` with netplan. The host address moves from the LAN port to the bridge.
The connection of the agent can drop: ask first. Read
`/usr/share/armbian-agent-skills/armbian-network/references/netplan.md`, section "Bridge".
Then use `--network bridge=br0` in `virt-install`. A Wi-Fi client interface cannot be a bridge port.

## 5. Create a VM with virt-install

Check the options on this machine first: `virt-install --help`, `virt-install --boot=?`, `man virt-install`.
Names of guest systems: `virt-install --osinfo list`. `linux2022` and `debian13` exist on all three releases.

Give a guest less memory than the host has free. See section 10.

### From a disk image (cloud image, Armbian UEFI image)

Put the image in `/var/lib/libvirt/images/`. One image file per VM: copy it, do not share it.

```
sudo qemu-img info /var/lib/libvirt/images/armbian-vm.qcow2
sudo qemu-img resize /var/lib/libvirt/images/armbian-vm.qcow2 +10G
sudo virt-install \
  --name armbian-vm \
  --memory 2048 \
  --vcpus 2 \
  --boot uefi,firmware.feature0.name=secure-boot,firmware.feature0.enabled=no \
  --import \
  --disk /var/lib/libvirt/images/armbian-vm.qcow2,bus=virtio \
  --osinfo linux2022 \
  --network network=default \
  --graphics vnc \
  --noautoconsole
```

- `--import` boots the existing disk. No installer runs.
- `--boot uefi` selects the UEFI firmware. It is the default on an arm64 host.
  On an amd64 host the default is BIOS: keep `--boot uefi` for UEFI images.
- The `firmware.feature0` keys turn Secure Boot off. With plain `--boot uefi`, an Armbian image can stop at "Access Denied".
- `--graphics vnc` listens on localhost of the host. `sudo virsh domdisplay armbian-vm` shows the address.
  Use `--graphics none` for a guest with a serial console.
- Add `--autostart` to start the VM at host boot.
- Add `--dry-run` to test the command. It creates nothing.

For an installer ISO, cloud-init data and Secure Boot, read
`/usr/share/armbian-agent-skills/armbian-virtualization/references/guests.md`.

## 6. Armbian UEFI image as a guest, test VMs

- Boards `uefi-arm64` and `uefi-x86` have `cloud` images with the `.img.qcow2` ending. Import them as in section 5.
- Their console is `tty1`, the screen. `virsh console` shows no login prompt. Use VNC or SSH.
- Developers on x86 hosts: `module_armbian_kvmtest` creates Armbian test VMs.

For download links, first login, image resize and the test VM module, read
`/usr/share/armbian-agent-skills/armbian-virtualization/references/guests.md`.

## 7. Everyday virsh commands

Check a command first: `virsh help <command>`.

```
sudo virsh list --all                       # all VMs and their state
sudo virsh start <vm>
sudo virsh shutdown <vm>                    # clean shutdown through ACPI
sudo virsh destroy <vm>                     # power cut, no data removed; use when shutdown hangs
sudo virsh autostart <vm>                   # start at host boot
sudo virsh autostart --disable <vm>
sudo virsh console <vm>                     # serial console; leave with Ctrl+]
sudo virsh domifaddr <vm>                   # guest addresses
sudo virsh domblklist <vm>                  # disk images of the VM
sudo virsh dumpxml <vm>                     # full definition
sudo virsh edit <vm>                        # change the definition; applies at next start
sudo virsh setmaxmem <vm> 4G --config       # memory, VM shut off
sudo virsh setmem <vm> 4G --config
```

Snapshots:

```
sudo virsh snapshot-create-as <vm> --name before-upgrade
sudo virsh snapshot-list <vm>
sudo virsh snapshot-revert <vm> before-upgrade      # loses the newer state: ask first
sudo virsh snapshot-delete <vm> before-upgrade      # ask first
```

- Snapshots need qcow2 disk images.
- A snapshot of a running UEFI guest can fail with a message about pflash firmware.
  Then shut the VM down and take the snapshot again, or copy the disk image as a backup.
- Remove a VM (`virsh undefine`): ask first, then read `/usr/share/armbian-agent-skills/armbian-virtualization/references/storage.md`.

A VM does not start: `sudo virsh start <vm>` prints the error. Logs: `/var/log/libvirt/qemu/<vm>.log`,
`sudo journalctl -u libvirtd -b --no-pager | tail -50`.

## 8. Storage pools and disk images

- Default image folder: `/var/lib/libvirt/images/`. It is on the root disk: an SD card fills and wears.
- List pools and volumes: `sudo virsh pool-list --all`, `sudo virsh vol-list <pool>`.

For a pool on another disk, moving the disk of a VM and removing a VM, read
`/usr/share/armbian-agent-skills/armbian-virtualization/references/storage.md`.

## 9. Cockpit and Proxmox VE

| Platform | Command | Notes |
|---|---|---|
| Cockpit | `sudo armbian-config --api module_cockpit install` | Port 9890. amd64, arm64, armhf. Asks for a reboot. |
| Proxmox VE | `sudo armbian-config --api module_proxmox install` | Port 8006. Debian trixie only, amd64 or arm64. Keeps the Armbian kernel. Takes over the host. |

- Both ask in dialog boxes. The user runs them in a terminal. Ask first.
- `status` returns exit code 0 when the platform is installed. `purge` deletes VMs and data: ask first.

Before an install, a remove or a purge, read what each module does:
`/usr/share/armbian-agent-skills/armbian-virtualization/references/platforms.md`.

## 10. Speed and memory

- Same architecture with KVM: near native speed. Check that the VM uses it: `sudo virsh dumpxml <vm> | grep '<domain type'` shows `kvm`.
- Another architecture (x86 guest on an arm64 board, arm64 guest on a PC) runs in emulation (TCG).
  It is many times slower. Use it for tests, not for services. It needs the other QEMU package,
  `--arch` and `--virt-type qemu`; check `virt-install --help`.
- No `/dev/kvm`: same-architecture guests also run in emulation, slowly.
- Guest memory comes from host RAM. Keep about 1 GB for the host. Sum the memory of all running VMs.
- A board with 4 GB RAM runs one or two small guests. With 2 GB or less, use containers instead.
- The host kills QEMU when memory runs out: `sudo dmesg | grep -i oom`. Host memory and zram:
  `/usr/share/armbian-agent-skills/armbian-monitoring/SKILL.md`.
- big.LITTLE boards: a guest on mixed core types can fail or be slow. Pin the VM to one core type
  with the `cpuset` key of `--vcpus` (`virt-install --vcpus=?`). Core numbers: `lscpu -e`.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `software/cockpit.md`, `software/proxmox-ve.md`, `build-framework/testing-with-qemu.md`
- Forum: https://forum.armbian.com/forum/203-software-applications-userspace/
- libvirt: https://libvirt.org/docs.html, https://libvirt.org/manpages/virsh.html, https://libvirt.org/kbase/secureboot.html
- virt-install and virt-manager: https://virt-manager.org, `man virt-install`
- QEMU: https://www.qemu.org/docs/master/
- Debian wiki: https://wiki.debian.org/KVM
- Cockpit: https://cockpit-project.org/guide/latest/
- Proxmox VE: https://pve.proxmox.com/wiki/Install_Proxmox_VE_on_Debian_13_Trixie
