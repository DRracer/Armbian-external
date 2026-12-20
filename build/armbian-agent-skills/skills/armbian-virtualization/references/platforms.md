# Cockpit and Proxmox VE

Parent skill: `/usr/share/armbian-agent-skills/armbian-virtualization/SKILL.md`.
Both installs change the host and want a reboot or change the network. Ask the user first.

## Cockpit with the machines plugin

```
sudo armbian-config --api module_cockpit status          # exit code 0: installed
sudo armbian-config --api module_cockpit install
```

What `install` does (amd64, arm64, armhf):

- Installs `cockpit`, `cockpit-machines`, `cockpit-storaged`, `virtinst`, `qemu-utils`, `qemu-system`, `dnsmasq`
  and the UEFI firmware of the host architecture. On a desktop also `virt-manager`.
- Sets the Cockpit port to 9890, not the upstream 9090: `https://<address>:9890`. Login: a system user.
- Defines a libvirt network `hostbridge-<name>` for each existing bridge `br0`, `br1`, ...
- On amd64 it adds the hook `/etc/libvirt/hooks/qemu`: new x86 guests without a firmware choice boot through UEFI.
- It asks for a reboot at the end in a dialog box. The user runs the install in a terminal.

`remove` removes the packages. `purge` also deletes all VMs, their disks, all libvirt networks and
`/var/lib/libvirt`: ask first.

## Proxmox VE

```
sudo armbian-config --api module_proxmox status          # exit code 0: installed
sudo armbian-config --api module_proxmox install
```

Facts from the module:

- Debian trixie only. Architecture amd64 or arm64. Other releases: the install stops.
- It keeps the running Armbian kernel. An apt pin keeps the Proxmox kernel packages out.
- It adds the Proxmox `pve-no-subscription` repository and runs a full upgrade of the system.
- It installs `pve-manager`, `postfix`, `open-iscsi`, `chrony`, and ZFS through `module_zfs`.
  ZFS builds a kernel module with DKMS: that takes time and needs the kernel headers.
- Proxmox VE has its own QEMU build and its own network tools. It takes over the host.
  The network setup can change and the connection can drop. Ask first. Use a fresh system.
- The hostname must resolve to a LAN address, not to `127.0.0.1`. Check: `hostname --ip-address`.
- The install asks in dialog boxes. The user runs it in a terminal.
- Web interface: `https://<address>:8006`, user `root` with the system password.
- `remove` removes the packages and the repository. `purge` also deletes `/etc/pve` and the Proxmox data: ask first.
