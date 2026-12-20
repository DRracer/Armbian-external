# Kernel and U-Boot

Read this to build, configure or patch a kernel or U-Boot, and to install the packages on a board.

## Where things are

Find the values for one board in its board file and its family file. Do not guess.

| Item | Location |
|---|---|
| Kernel source, branch, patch dir, config name | `config/sources/families/<family>.conf` and `config/sources/families/include/*.inc`: `KERNELSOURCE`, `KERNELBRANCH`, `KERNEL_MAJOR_MINOR`, `KERNELPATCHDIR`, `LINUXCONFIG`, `LINUXFAMILY` |
| Kernel config | `config/kernel/<LINUXCONFIG>.config`, for example `config/kernel/linux-rockchip64-current.config` |
| Kernel patches | `patch/kernel/<KERNELPATCHDIR>/`, for example `patch/kernel/archive/rockchip64-6.18/` |
| U-Boot source and patches | `BOOTSOURCE`, `BOOTBRANCH`, `BOOTPATCHDIR` in the family or board file; patches in `patch/u-boot/<BOOTPATCHDIR>/` |
| U-Boot defconfig | `BOOTCONFIG` in the board file |
| Boot script | `BOOTSCRIPT` in the family file, file in `config/bootscripts/` |
| armbianEnv.txt template | `config/bootenv/` |

Show the resolved values without a build:

```
./compile.sh config-dump-json BOARD=<board> BRANCH=<branch> RELEASE=trixie BUILD_MINIMAL=no BUILD_DESKTOP=no KERNEL_CONFIGURE=no 2>/dev/null > /tmp/config.json
grep -oE '"(LINUXFAMILY|LINUXCONFIG|KERNELPATCHDIR|KERNELBRANCH|BOOTCONFIG|BOOTPATCHDIR|BOOTBRANCH)": *"[^"]*"' /tmp/config.json
```

Example for `orangepi5` `current`: `LINUXFAMILY` `rockchip64`, `LINUXCONFIG` `linux-rockchip64-current`,
`KERNELPATCHDIR` `archive/rockchip64-6.18`. Values change with kernel bumps.

## Build packages

```
./compile.sh kernel BOARD=<board> BRANCH=<branch>
./compile.sh uboot BOARD=<board> BRANCH=<branch>
```

Output in `output/debs/` (`output/debs-beta/` with `BETA=yes`):

| Package | Content |
|---|---|
| `linux-image-<BRANCH>-<LINUXFAMILY>_*.deb` | Kernel and modules |
| `linux-dtb-<BRANCH>-<LINUXFAMILY>_*.deb` | Device trees and overlays |
| `linux-headers-<BRANCH>-<LINUXFAMILY>_*.deb` | Headers for DKMS |
| `linux-u-boot-<BOARD>-<BRANCH>_*.deb` | U-Boot binaries and `platform_install.sh` |

## Install on a board

Copy the packages to the board. Ask the user before a kernel or bootloader change, and keep
a way back (an older kernel in the repository, or a second SD card).

```
sudo apt install ./linux-image-<BRANCH>-<LINUXFAMILY>_*.deb ./linux-dtb-<BRANCH>-<LINUXFAMILY>_*.deb
```

- A self-built kernel has a different version than the repository kernel. `apt upgrade` can
  replace it. Hold it: `sudo apt-mark hold linux-image-<BRANCH>-<LINUXFAMILY> linux-dtb-<BRANCH>-<LINUXFAMILY>`.
- A new U-Boot package does not write the bootloader by itself (except boards with
  `FORCE_UBOOT_UPDATE=yes`). After the install, write it with
  `sudo armbian-install bootloader --target <target> --yes`. `<target>` is `mtd`, `ufs` or a
  disk such as `/dev/mmcblk1`. Ask first.
- A reboot loads the new kernel. Ask first.

## Change the kernel configuration

| Method | Use |
|---|---|
| `./compile.sh kernel-config BOARD=<board> BRANCH=<branch>` | Interactive `menuconfig`. The user runs it in a terminal. Result: `output/config/<LINUXCONFIG>.config`, also copied to the source config file. |
| `KERNEL_MENUCONFIG=nconfig` | Other menu front-end for `kernel-config`. |
| Edit `config/kernel/<LINUXCONFIG>.config`, then `./compile.sh rewrite-kernel-config BOARD=<board> BRANCH=<branch>` | Small change, non-interactive. `rewrite-kernel-config` normalizes the file. |
| `userpatches/<LINUXCONFIG>.config` | Own config, framework file stays untouched. |
| Hook `custom_kernel_config` in a config file or extension | Set options from code (below). |

`KERNEL_CONFIGURE=yes` on other commands stops the build with an error. Use `KERNEL_CONFIGURE=no`.

Hook example:

```
function custom_kernel_config__my_options() {
	opts_y+=("BTRFS_FS")
	opts_m+=("USB_SERIAL_CH341")
	opts_n+=("DEBUG_INFO_BTF")
	opts_val["HZ"]="1000"
}
```

## Patches

- Framework patches: `patch/kernel/<KERNELPATCHDIR>/`, `patch/u-boot/<BOOTPATCHDIR>/`, `patch/atf/<ATFPATCHDIR>/`.
- Own patches: same path below `userpatches/`. A file with the same name replaces the framework
  patch. An empty file with the same name disables it. Names end with `.patch`.
- Make a patch: `./compile.sh kernel-patch BOARD=<board> BRANCH=<branch>`. The build stops; the
  user edits the source in the shown directory and presses Enter. The patch goes to
  `output/patch/kernel-<LINUXFAMILY>-<BRANCH>.patch`. Copy it into the patch directory.
  `uboot-patch`, `atf-patch` and `crust-patch` work the same way.
- New device tree files for U-Boot belong in the `dt` directory, new defconfigs in `configs`,
  below `patch/u-boot/<BOOTPATCHDIR>/`.
- Refresh a patch set after a kernel version change:
  `./compile.sh rewrite-kernel-patches BOARD=<board> BRANCH=<branch>` (all patches) or
  `rewrite-kernel-patches-needing-rebase` (only changed ones). U-Boot: `rewrite-uboot-patches`.
  Set `MAINTAINER` and `MAINTAINERMAIL` for U-Boot rewrites.
- See why a patch fails: `DEBUG_PATCHING=yes`.
- Test without Armbian patches: `DISABLE_KERNEL_PATCHES=yes`.
- Device tree check: `./compile.sh dts-check BOARD=<board> BRANCH=<branch>`.

## Kernel source download

| Switch | Use |
|---|---|
| `KERNEL_GIT=shallow` | One stable branch. Small download. For small hosts. |
| `KERNEL_GIT=full` | All stable branches. Better for many kernels on one host. |

Armbian keeps daily exports of the kernel git tree on ghcr.io. The build fetches only the
difference from upstream.

## Artifacts and cache

The framework builds kernel, U-Boot, firmware, BSP and rootfs as "artifacts". Each artifact
has a version made from hashes of its inputs (source commit, patches, config, hooks).

- If the same version exists in the OCI registry (`OCI_SERVER=ghcr.io`, `OCI_PATH=armbian/os`),
  the build downloads it instead of compiling. A change to patches or config makes a new hash
  and a local build.
- `ARTIFACT_IGNORE_CACHE=yes` builds from source and ignores the cache.
- Local caches: `cache/sources` (git trees), `cache/rootfs` (rootfs), `cache/ccache` (with the
  `ccache` extension), `output/packages-hashed`.
- `CLEAN_LEVEL=make-kernel` forces a full kernel rebuild. It is slow.
- Faster rebuilds: `ENABLE_EXTENSIONS=ccache`. `USE_CCACHE=yes` has no effect anymore.

## Sources

- Kernel and U-Boot switches: https://docs.armbian.com/build-framework/switches/kernel-uboot/
- Patching switches: https://docs.armbian.com/build-framework/switches/patching/
- Patch commands: https://docs.armbian.com/build-framework/commands/advanced/
- User patches: https://docs.armbian.com/build-framework/user-configurations/
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
