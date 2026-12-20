# compile.sh commands and switches

Read this to choose a `compile.sh` command or a build switch.

Form of a call:

```
./compile.sh [<command>] [<config-name>] [SWITCH=value ...]
```

- Without a command, `compile.sh` runs `build`.
- `<config-name>` loads `userpatches/config-<config-name>.conf` (or `.conf.sh`).
- Switches on the command line override the config file.
- Without `BOARD`, `BRANCH`, `RELEASE` and the image type switches, `compile.sh` opens
  dialog boxes. You cannot use them. Always give all switches.

The command list is in `lib/functions/cli/commands.sh` (`ARMBIAN_COMMANDS_TO_HANDLERS_DICT`).
Check it in the checkout when a command is not in this file.

## Commands

### Images and packages

| Command | What it makes |
|---|---|
| `build` | Full image in `output/images/`. Default command. |
| `kernel` | Kernel packages (`linux-image-*`, `linux-dtb-*`, `linux-headers-*`) in `output/debs/`. |
| `uboot` | U-Boot package `linux-u-boot-<BOARD>-<BRANCH>` in `output/debs/`. |
| `rootfs` | Root filesystem cache for one release and architecture, no image. |
| `firmware`, `firmware-full` | `armbian-firmware`, `armbian-firmware-full` packages. |
| `armbian-bsp-cli` | Board support package. |
| `armbian-base-files`, `armbian-zsh`, `armbian-plymouth-theme` | These single packages. |
| `flash` | Writes an image to `CARD_DEVICE=/dev/sdX`. Erases the device. Ask the user first. |

### Kernel and U-Boot development

These commands are interactive. They stop and wait for the user. Tell the user to run
them in a terminal.

| Command | What it does |
|---|---|
| `kernel-config` | Runs `make menuconfig`. Writes `output/config/<LINUXCONFIG>.config` and copies it to the source config file. |
| `rewrite-kernel-config` | Not interactive. Normalizes the kernel config after a manual edit. Run it before a pull request. |
| `kernel-patch` | Pauses after patching. The user edits the source. Writes `output/patch/kernel-<LINUXFAMILY>-<BRANCH>.patch`. |
| `uboot-config` | Runs U-Boot `make menuconfig`. |
| `uboot-patch`, `atf-patch`, `crust-patch` | Same as `kernel-patch`, for U-Boot, ATF (TF-A), crust. |
| `kernel-dtb` | Builds only the DTBs. Writes the preprocessed DTS to `output/`. |
| `dts-check` | Not interactive. Validates the board DTS against the kernel bindings. |
| `rewrite-kernel-patches`, `rewrite-uboot-patches` | Applies the patches to git and writes them back. Not interactive. |
| `rewrite-kernel-patches-needing-rebase`, `rewrite-uboot-patches-needing-rebase` | Writes back only the patches that needed a rebase. |
| `kernel-patches-to-git`, `uboot-patches-to-git` | Applies the patches as git commits, no write back. |

### Docker and host

| Command | What it does |
|---|---|
| `docker` | Runs the build in the build container. This is also the default. |
| `docker-shell` | Interactive shell in the build container. |
| `docker-purge` | Removes the build container, its volumes and the image. Ask first. |
| `requirements` | Installs host packages for a build without Docker. |

### Information

| Command | Output |
|---|---|
| `show-extensions` | All extension hook names. `SHOW_EXTENSIONS=docs` adds their documentation. No Docker. |
| `inventory-boards` | `output/info/boards-inventory.csv`: one line per board. |
| `config-dump-json` | The configuration of one board as JSON. |
| `targets` | `output/info/git_sources.json` (release work). |

## Important switches

All switches: https://docs.armbian.com/build-framework/switches/

### Target and image type

| Switch | Values |
|---|---|
| `BOARD` | File name in `config/boards/` without the extension. |
| `BRANCH` | `vendor`, `legacy`, `current`, `edge`. Must be in `KERNEL_TARGET` of the board. |
| `RELEASE` | `supported` in `config/distributions/<release>/support`: today `trixie`, `noble`, `resolute`. |
| `BUILD_MINIMAL`, `BUILD_DESKTOP` | `no`/`no`: server image. `yes`/`no`: minimal. `no`/`yes`: desktop. |
| `DESKTOP_ENVIRONMENT`, `DESKTOP_TIER` | Desktop name from configng `tools/modules/desktops/yaml/`, tier `minimal`, `mid`, `full`. |
| `KERNEL_CONFIGURE` | Use `no`. `yes` works only with the `kernel-config` command. |
| `NETWORKING_STACK` | `network-manager`, `systemd-networkd`, `none`. |
| `TUNING_PROFILE` | `sbc`, `balanced`, `desktop`, `builder`, `nas`, `none`. |

### Image contents

| Switch | Use |
|---|---|
| `ENABLE_EXTENSIONS=a,b` | Enables extensions from `extensions/` or `userpatches/extensions/`. |
| `INSTALL_HEADERS=yes` | Kernel headers in the image (for DKMS). |
| `BOARD_FIRMWARE_INSTALL=-full` | `armbian-firmware-full` instead of `armbian-firmware`. |
| `EXTRAWIFI=no` | No out-of-tree Wi-Fi drivers. |
| `BSPFREEZE=yes` | Holds kernel, U-Boot and BSP packages in the image. |
| `ROOTFS_TYPE` | `ext4` (default), `btrfs`, `f2fs`, `xfs`, `nilfs2`, `nfs`. |
| `CRYPTROOT_ENABLE=yes` | Encrypted root. Also needs `CRYPTROOT_PASSPHRASE` (or `CRYPTROOT_AUTOUNLOCK=yes`). |
| `FIXED_IMAGE_SIZE` | Image size in MiB. |
| `COMPRESS_OUTPUTIMAGE` | `sha,img` (default), add `xz` or `zstd` to compress. |
| `ROOTPWD`, `CONSOLE_AUTOLOGIN` | Root password (default `1234`), console auto-login. Put secrets in a config file. |
| `VENDOR` | Name in `/etc/os-release`. Unset: `Armbian-unofficial`. |

### Kernel and U-Boot

| Switch | Use |
|---|---|
| `KERNEL_GIT` | `shallow` (small download) or `full`. |
| `KERNEL_BTF` | `no` on hosts with little RAM. |
| `KERNEL_COMPILER=clang` | Build the kernel with clang. |
| `DISABLE_KERNEL_PATCHES=yes` | No Armbian kernel patches. Tests if a bug is in mainline too. |
| `KERNEL_CVE_PATCHES=yes` | Adds CVE fixes from armbian/cve to stable kernels. |
| `UBOOT_LOGLEVEL` | `0` to `9`. Higher shows more on the boot console. |

### Host, cache and logs

| Switch | Use |
|---|---|
| `PREFER_DOCKER=no` | Build without Docker (host must be Debian trixie or Armbian trixie). |
| `CLEAN_LEVEL` | What to delete before the build: `make-kernel`, `make-uboot`, `debs`, `images`, `cache`, `sources`, `oldcache`. |
| `ARTIFACT_IGNORE_CACHE=yes` | Build artifacts from source. Do not use the cache or ghcr.io. |
| `OFFLINE_WORK=yes` | No network. Uses only the cache. |
| `USERPATCHES_PATH` | Other `userpatches` directory. |
| `CPUTHREADS` | `make -j` value. |
| `REGIONAL_MIRROR=china`, `DOWNLOAD_MIRROR` | Mirrors for slow regions. |
| `DEBUG=yes`, `SHOW_LOG=yes` | More output. |
| `SHARE_LOG=yes` | Uploads the build log to `paste.armbian.com`. Ask the user first. |

## Sources

- Commands: https://docs.armbian.com/build-framework/commands/basic/, https://docs.armbian.com/build-framework/commands/advanced/
- Switches: https://docs.armbian.com/build-framework/switches/
- Source: https://github.com/armbian/build/blob/main/lib/functions/cli/commands.sh
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
