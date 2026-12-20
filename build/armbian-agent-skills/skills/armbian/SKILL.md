---
name: armbian
description: Configure this Armbian system the Armbian way. Use for any change to this machine - desktops, kernel, software, SSH, boot overlays, tuning, install to eMMC/NVMe/SATA/USB, upgrades - and for questions about its board, kernel or Armbian release.
---

# Armbian system

This machine runs Armbian. Armbian tools make changes that match its boot setup,
packages and branding. A generic Linux method can break that. Use the tools below
first. Use a generic method only when no tool covers the task.

## Facts about this machine

Read these before you answer. They need no root.

- `/etc/armbian-release`: `BOARD`, `BOARD_NAME`, `BRANCH` (kernel branch), `LINUXFAMILY`, `VERSION`, `IMAGE_TYPE`.
- `/etc/os-release`: `VERSION_CODENAME` (release, for example `trixie`, `noble`, `resolute`).
- `uname -r`, `uname -m`: running kernel and architecture.
- `lsblk -o NAME,SIZE,TYPE,MOUNTPOINTS,MODEL`: disks and the root disk.

## armbian-config

`armbian-config` is the Armbian configuration tool. Use its API: one module and
one command per call.

```
sudo armbian-config --api <module> <command> [key=value ...]
```

Root and passwords:

- armbian-config always runs as root through `sudo`.
- You cannot type a password. Run `sudo -n true` first. If it fails, do not run the command yourself.
  Show the user the exact command, and ask the user to run it, for example with `! <command>` in the agent prompt.
- Ask before a change that removes software, erases a disk, changes the kernel or reboots.

Find a command:

- The catalog of all modules and commands, with help text (tab-separated: module, command, help):
  `/usr/share/armbian-agent-skills/armbian/references/modules.tsv`. Search it: `grep -i docker <file>`.
- The installed armbian-config can be newer. Its own list: `grep -ho '\["module_[a-z0-9_-]*,desc"\]="[^"]*"' /usr/lib/armbian-config/*.sh`
- Commands of one installed module: `grep -ho '\["<module>,\(example\|help_[a-z_-]*\)"\]="[^"]*"' /usr/lib/armbian-config/*.sh`
- Do not run `<module> help`. It opens a dialog box that you cannot read.
- Commands without arguments, such as `select` or `edit`, open dialog boxes. Use the commands with arguments.

## Common tasks

### Desktops

Never install a desktop with plain `apt install`. `module_desktops` adds the
display manager, branding and settings, and it can remove them again.

- Desktops for this system (JSON): `sudo armbian-config --api module_desktops supported`
- Install: `sudo armbian-config --api module_desktops install de=<name> tier=<tier>` (`<tier>` is `minimal`, `mid` or `full`)
- Replace the current desktop: `module_desktops switch de=<name> tier=<tier>`
- Change the tier: `module_desktops set-tier de=<name> tier=<tier>`
- Status: `module_desktops status de=<name>`, `module_desktops tier de=<name>`.
  `status` prints nothing: exit code 0 means installed. `tier` prints the tier.
- Auto-login: `module_desktops auto de=<name>`, `module_desktops manual de=<name>`
- Remove: `module_desktops remove de=<name>`

Desktop names come from the YAML files in `/usr/share/armbian-config/desktops/yaml/`,
for example `gnome`, `kde-plasma`, `xfce`, `cinnamon`. Tiers: `minimal` (base desktop),
`mid` (common apps), `full` (all apps).

### Kernel

Armbian kernels come in branches: `vendor` (board vendor kernel), `current` (LTS
mainline), `edge` (newest mainline), sometimes `legacy`. Not every board has all of them.

- Installed and available kernels (JSON): `sudo armbian-config --api module_armbian_firmware list update`
- Switch the branch: `sudo armbian-config --api module_armbian_firmware install <branch>`
- Hold or release kernel upgrades: `module_armbian_firmware hold`, `module_armbian_firmware unhold`
- Kernel headers: `module_headers install`

A kernel change needs a reboot. Ask the user first.

### Software

`/usr/lib/armbian-config` has a module for many applications, for example
`module_docker`, `module_cockpit`, `module_samba`, `module_jellyfin`, `module_omv`,
`module_zfs`. Most have `install`, `remove`, `purge` and `status`.

- Install: `sudo armbian-config --api module_docker install`
- `purge` also removes the data. Ask before you use it.

For a plain package without a module, use `apt`.

### SSH, overlays, tuning, upgrades

- Root login over SSH: `module_ssh_root_login enable|disable`
- Device tree overlays: `module_devicetree_overlays show`, `install overlays=a,b`, `remove overlays=a,b`. A reboot applies them.
- Tuning: `module_tuning_profile list`, `module_tuning_profile apply sbc|balanced|desktop|builder|nas`
- Automatic updates: `module_armbian_upgrades install|status|remove`

### Install to another disk

`armbian-install` copies this system to eMMC, NVMe, SATA, USB or UFS.
It erases the target disk.

- Target disks (one line per disk, tab-separated): `sudo armbian-install --api detect`
  Fields: name, role (`nvme`, `mmc`, `ufs`, `usb`, `sata`, `disk`), size in bytes, sector size,
  bus, rotational (`true` for a hard disk), model. An empty field is `-`. The disk of the running
  system is not listed.
- Options for one disk (JSON): `sudo armbian-install --api options --target /dev/<disk>`
- Install: `sudo armbian-install --target /dev/<disk> --boot <mode> --fs <fs> --yes` (`<fs>` is `ext4` or `btrfs`)
  - Encrypted root: add `--encrypt` and `--passphrase-file <file>`.
  - Unlock with a FIDO2 key: add `--encrypt --security-key`.

Show the user the target disk and its size. Get an explicit yes before the install.
For an interactive install, the user runs `sudo armbian-install` without arguments.

### Network

Armbian uses netplan. For static addresses, Wi-Fi, VPN and DNS, use the `armbian-network` skill.

## Other Armbian skills

Load the skill that fits the task. Each one is in `/usr/share/armbian-agent-skills/<name>/SKILL.md`.

| Skill | Use it for |
|---|---|
| `armbian-boards` | Facts about any supported board: hardware, support level, kernels, images, install notes |
| `armbian-debug` | Something is broken, slow, crashes or does not boot |
| `armbian-desktop` | Desktop session and settings: displays, input, appearance, power, per desktop |
| `armbian-desktop-media` | Audio, Bluetooth, GPU and video acceleration, cameras, screenshots |
| `armbian-desktop-apps` | Install apps, browsers, default apps, autostart, fonts, language |
| `armbian-printing` | Printers and scanners |
| `armbian-remote-desktop` | RDP, VNC and remote access to a desktop |
| `armbian-network` | Static IP, Wi-Fi, hotspot, VPN, DNS, time sync |
| `armbian-security` | SSH, users, sudo, firewall, fail2ban, updates, encryption |
| `armbian-services` | systemd services, logs, timers, apt maintenance |
| `armbian-monitoring` | Temperatures, CPU frequency, memory, disks, load |
| `armbian-storage` | Disks, partitions, filesystems, RAID, ZFS, shares, backups |
| `armbian-containers` | Docker, Podman, container apps from armbian-config |
| `armbian-web` | Web servers, reverse proxies, TLS certificates |
| `armbian-hardware` | Overlays, GPIO, I2C, SPI, UART, PWM, LEDs, fans |
| `armbian-camera` | USB and CSI cameras, capture, streaming |
| `armbian-router` | Router, Wi-Fi access point, NAT, DHCP, DNS filter |
| `armbian-virtualization` | Virtual machines: KVM, libvirt, Cockpit, Proxmox |
| `armbian-smart-home` | Home Assistant, openHAB, MQTT, Zigbee |
| `armbian-3d-printing` | Klipper and OctoPrint printer hosts |
| `armbian-kiosk` | Single-app kiosk, signage, read-only root |
| `armbian-ai` | Local AI models: Ollama, llama.cpp, Open WebUI |
| `armbian-development` | Toolchains, kernel headers, DKMS, Python, Node.js, Rust, cross-compile |
| `armbian-build` | Build images, kernels and u-boot |
| `armbian-contribute` | Turn a found problem into a pull request or an upstream patch |

## Image builds

To build an Armbian image, for this board or another one, use the `armbian-build`
skill. Do not build on a small board: a build needs Docker, about 50 GB of disk
and much CPU time.

## Reference

- Where to find answers (documentation, forum, issues): `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Documentation: https://docs.armbian.com
- armbian-config source: https://github.com/armbian/configng
- Forum: https://forum.armbian.com
