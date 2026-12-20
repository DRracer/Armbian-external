# Boot problems

Read this when the machine does not boot, boots in a loop, stops at the logo, or
when the user wants a serial console or a kernel rollback.

Changes to the kernel, the bootloader or the boot files need the user's yes.
Back up each boot file before you edit it.

## 1. Find the stage that fails

| What the user sees | Likely stage | First checks |
|---|---|---|
| No LED, no output at all | Power or bootloader | Other power supply and cable. Another SD card with a fresh image. |
| Bootloader text on serial, then nothing | Bootloader cannot load kernel, initrd or device tree | Serial log. Files in `/boot`. `armbianEnv.txt`. |
| Kernel text, then stops or `Gave up waiting for root device` | Root device not found | `rootdev=` in `armbianEnv.txt`, UUID in `/etc/fstab`, initramfs. |
| Boot loop | Power drop, kernel panic, watchdog | Serial log. Power supply. Older kernel. |
| Boots, but no screen output | Display or desktop | Use `/usr/share/armbian-agent-skills/armbian-debug/references/desktop.md`. |
| Boots to `emergency mode` | `/etc/fstab` entry or filesystem error | `journalctl -xb`, `systemctl --failed`. |

The serial console shows all stages. Without it, you guess.

## 2. Find the boot method of this board

| Files | Method | Where the kernel command line comes from |
|---|---|---|
| `/boot/boot.scr`, `/boot/boot.cmd`, `/boot/armbianEnv.txt` | U-Boot with an Armbian boot script | `boot.cmd` builds it from `armbianEnv.txt` |
| `/boot/extlinux/extlinux.conf` | U-Boot distro boot | `append` line in `extlinux.conf` |
| `/boot/efi/EFI`, `/boot/grub/grub.cfg` | UEFI with GRUB (x86, UEFI arm64, riscv64) | `/etc/default/grub` and `/etc/default/grub.d/*.cfg`, then `sudo update-grub` |
| `/boot/boot.ini` | Odroid boot.ini (some Odroid boards) | the `.ini` file |

```
ls -la /boot /boot/extlinux /boot/efi 2>/dev/null
cat /boot/armbianEnv.txt 2>/dev/null
cat /proc/cmdline
```

The boot scripts come from `config/bootscripts/boot-<name>.cmd` in
https://github.com/armbian/build. Each family selects one with `BOOTSCRIPT=` in
`config/sources/families/`.

## 3. Serial console

Get the console device and speed from this machine. Do not guess:

```
tr ' ' '\n' < /proc/cmdline | grep '^console='
grep -o 'console=[a-zA-Z0-9${}]*,[0-9]*' /boot/boot.cmd 2>/dev/null | sort -u
```

Typical values in the Armbian boot scripts:

| SoC family | Device | Speed |
|---|---|---|
| Rockchip 64-bit (RK3328, RK3399, RK356x), RK3588 | `ttyS2` | 1500000 |
| Rockchip RK3576 | `ttyS0` | 1500000 |
| Rockchip vendor kernel on some boards | `ttyFIQ0` | 1500000 |
| Rockchip 32-bit (RK3288) | `ttyS2` | 115200 |
| Allwinner (sunxi, sun50i) | `ttyS0` | 115200 |
| Amlogic (meson64) | `ttyAML0` | 115200 |
| Marvell (mvebu), SpacemiT, most others | `ttyS0` | 115200 |

Board pins and exceptions are in `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`.

Connect a 3.3 V USB serial adapter: GND to GND, adapter TX to board RX, adapter RX
to board TX. Do not connect VCC. A 5 V adapter can damage the board.
On the other computer:

```
sudo apt install picocom
picocom -b 1500000 /dev/ttyUSB0
```

Exit picocom with Ctrl-A, then Ctrl-X. Many cheap adapters fail at 1500000 baud.
Adapters with a CP2102 or FT232 chip work best.

## 4. armbianEnv.txt

U-Boot reads `/boot/armbianEnv.txt` with `key=value` lines. Back it up first:
`sudo cp -a /boot/armbianEnv.txt /boot/armbianEnv.txt.bak`.

| Key | Values | Use |
|---|---|---|
| `verbosity` | `1` (quiet) to `7` (all kernel messages) | Set `7` to see why the boot stops. |
| `console` | `display`, `serial`, `both` | Where the kernel console goes. |
| `bootlogo` | `true`, `false` | `false` shows boot text instead of the logo. |
| `earlycon` | `on`, `off` | Kernel messages before the console driver starts. |
| `extraargs` | kernel arguments | For example `extraargs=systemd.unit=multi-user.target` boots without a desktop. |
| `overlays`, `user_overlays` | overlay names | A wrong overlay can stop devices. Remove it to test. |
| `rootdev` | `UUID=<uuid>` or `/dev/...` | Must match `blkid` of the root partition. |
| `fdtfile` | `<vendor>/<file>.dtb` | Device tree file below `/boot/dtb/`. |

Not every boot script reads every key. Find the key in `/boot/boot.cmd` before you rely on it.
If an overlay fails, the Armbian boot scripts load the original device tree again.

If `boot.cmd` was changed, compile it again (package `u-boot-tools`):

```
sudo mkimage -C none -A arm -T script -d /boot/boot.cmd /boot/boot.scr
```

## 5. Rescue a system that does not boot

Option A: edit the boot files from another computer.

1. Power off the board. Put its SD card (or the eMMC in a USB adapter) into another Linux computer.
2. Find the partitions: `lsblk -o NAME,SIZE,FSTYPE,LABEL`. Most Armbian images label root `armbi_root`. Check it.
3. Ask the user, then check the filesystem before you mount it: `sudo fsck -f /dev/sdX1`.
4. Mount it: `sudo mount /dev/sdX1 /mnt`. Edit `/mnt/boot/armbianEnv.txt` or `/mnt/etc/fstab`.
5. Run `sudo umount /mnt`. Move the card back.

Option B: boot the board from a second SD card with a fresh Armbian image. Then repair the
system on eMMC or NVMe in a chroot:

```
sudo mount /dev/<root-partition> /mnt
for d in dev proc sys run; do sudo mount --bind /$d /mnt/$d; done
sudo chroot /mnt /bin/bash
# repair here: apt, update-initramfs, edit files
exit
for d in run sys proc dev; do sudo umount /mnt/$d; done; sudo umount /mnt
```

A chroot needs the same CPU architecture. On another architecture, the host needs
`qemu-user-static` and binfmt support.

Option C: the U-Boot shell. Press a key at `Hit any key to stop autoboot` on the serial
console. `printenv` shows the variables. Add `init=/bin/bash` to the kernel arguments to
get a root shell without services.

## 6. Kernel rollback

A new kernel can break the boot. Old kernel packages stay in the Armbian repository.

- Installed and available kernels (JSON): `sudo armbian-config --api module_armbian_firmware list update`
- Install a branch: `sudo armbian-config --api module_armbian_firmware install <branch>`
- Install one version of a branch: `sudo armbian-config --api module_armbian_firmware install <branch> <version>`
- Versions in the repository: `apt-cache policy linux-image-<BRANCH>-<LINUXFAMILY>`
- Stop kernel upgrades: `sudo armbian-config --api module_armbian_firmware hold`

In a chroot (section 5, option B), install the old version with apt. Use the image
and the dtb package of the same version:

```
apt install linux-image-<BRANCH>-<LINUXFAMILY>=<version> linux-dtb-<BRANCH>-<LINUXFAMILY>=<version>
```

On UEFI boards, GRUB shows older kernels below "Advanced options" at boot.

Kernel switch at first boot: a system installed from a live ISO can switch the kernel at
its first start (`armbian-kernel-switch.service`). The request is in
`/etc/armbian/kernel/switch`. After 3 failures, `/etc/armbian/kernel/failed` exists and the
login message shows the command to switch by hand. Logs: `journalctl -u armbian-kernel-switch`.

## 7. Initramfs and kernel files

On U-Boot boards, `/boot/uInitrd`, `/boot/Image` (arm64) or `/boot/zImage` (armhf) and
`/boot/dtb` are symlinks to the files of the installed kernel. A broken symlink stops the boot.

```
ls -la /boot/uInitrd /boot/Image /boot/zImage /boot/dtb 2>/dev/null
sudo update-initramfs -u
```

`update-initramfs` also makes `uInitrd`, through `/etc/initramfs/post-update.d/99-uboot`.

## 8. Root filesystem not resized

At first boot, `armbian-resize-filesystem.service` grows the root partition and filesystem.

```
systemctl status armbian-resize-filesystem --no-pager
journalctl -b -u armbian-resize-filesystem --no-pager
lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINTS
ls -la /root/.no_rootfs_resize /root/.rootfs_resize 2>/dev/null
```

- `/root/.no_rootfs_resize` stops the resize. `/root/.rootfs_resize` sets a size, for example `50%`.
- The resize can need a reboot to finish. Then `/var/run/resize2fs-reboot` exists.
- A manual resize changes the partition table. Ask the user first. Then run
  `sudo growpart /dev/mmcblk0 1` (package `cloud-guest-utils`) and `sudo resize2fs /dev/mmcblk0p1`.
  Use the real disk and partition number from `lsblk`.

## 9. Bootloader

- Write the bootloader of the running system again. This overwrites the bootloader. Ask first:
  `sudo armbian-install bootloader --target <target> --yes`. `<target>` is `mtd`, `ufs` or a disk such as `/dev/mmcblk1`.
- The bootloader package is `linux-u-boot-<BOARD>-<BRANCH>`. Its files are in
  `/usr/lib/linux-u-boot-*` and `/usr/lib/u-boot/platform_install.sh`.
- Some boards boot from SPI flash before the SD card. An old bootloader in SPI flash can then
  break the boot. Check the board notes in the armbian-boards skill.

## Sources

- Recovery: https://docs.armbian.com/user-guide/troubleshooting/ (section Recovery)
- Boot scripts: https://github.com/armbian/build/tree/main/config/bootscripts
- Kernel switch: https://docs.armbian.com/config/kernel/
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
