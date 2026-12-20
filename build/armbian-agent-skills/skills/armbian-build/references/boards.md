# Add or change a board

Read this to find a board file, to change a board, to add a new board or SoC family,
or to test an image in QEMU.

For facts about a board (hardware, support level, maintainers, downloads, install notes),
use `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`.

## Board file

One file per board: `config/boards/<board>.<status>`. The file name without the extension
is the `BOARD` value. Own boards can go to `userpatches/config/boards/`.

| Extension | Meaning | Build it? |
|---|---|---|
| `.conf` | Standard support. A maintainer ships stable images. | Yes |
| `.csc` | Community supported, or no active maintainer. | Yes, results can vary |
| `.tvb` | TV box, community supported. | Yes, results can vary |
| `.wip` | Work in progress. | For tests only |
| `.eos` | End of support. | No |

Find a board:

```
ls config/boards/ | grep -i '<words>'
grep -il 'BOARD_NAME=.*<words>' config/boards/*
./compile.sh inventory-boards    # writes output/info/boards-inventory.csv
```

## Board variables

| Variable | Meaning |
|---|---|
| `BOARD_NAME` | Product name and version, for example `"Orange Pi 5"`. |
| `BOARD_VENDOR` | Manufacturer ID, for example `xunlong`. |
| `BOARDFAMILY` | Family file `config/sources/families/<BOARDFAMILY>.conf`. |
| `BOARD_MAINTAINER` | GitHub logins, space-separated. Empty: no maintainer. |
| `INTRODUCED` | Year the board came to market. |
| `BOOTCONFIG` | U-Boot defconfig, for example `orangepi-5-rk3588s_defconfig`. |
| `BOOT_FDT_FILE` | Device tree, relative to the dtb directory, for example `rockchip/rk3588s-orangepi-5.dtb`. |
| `KERNEL_TARGET` | Kernel branches for this board, for example `current,edge,vendor`. |
| `KERNEL_TEST_TARGET` | Branches that CI tests. |
| `SERIALCON` | Serial consoles, comma-separated, optional speed: `ttyS2:1500000,ttyGS0`. |
| `HAS_VIDEO_OUTPUT` | `no` refuses desktop builds. |
| `BOOT_LOGO` | `yes` or `desktop`. |
| `OVERLAY_PREFIX`, `DEFAULT_OVERLAYS` | Overlay name prefix, overlays enabled in `armbianEnv.txt`. |
| `MODULES`, `MODULES_BLACKLIST` (also `_CURRENT`, `_EDGE`, `_LEGACY`) | Modules to load or block. |
| `IMAGE_PARTITION_TABLE` | `msdos` (default) or `gpt`. |
| `BOOTFS_TYPE`, `BOOTSIZE` | Separate boot partition type and size in MiB. |
| `CPUMIN`, `CPUMAX`, `GOVERNOR` | CPU frequency limits and governor. |
| `PACKAGE_LIST_BOARD`, `PACKAGE_LIST_BOARD_REMOVE` | Extra packages for this board. |
| `BOOTBRANCH_BOARD`, `BOOTPATCHDIR` | Other U-Boot version or patch dir than the family. |

A board file can also define hook functions, for example `post_family_config__<name>` or
`post_uboot_custom_postprocess__<name>`. Many Rockchip board files set `UBOOT_TARGET_MAP` in a hook.
More variables: `config/boards/README.md` and https://docs.armbian.com/build-framework/board-configuration/

Minimal example:

```
# Rockchip RK3588S octa core 4-32GB RAM GBE NVMe
BOARD_NAME="Example Board"
BOARD_VENDOR="example"
BOARDFAMILY="rockchip-rk3588"
BOARD_MAINTAINER=""
INTRODUCED="2025"
BOOTCONFIG="example-rk3588s_defconfig"
BOOT_FDT_FILE="rockchip/rk3588s-example.dtb"
KERNEL_TARGET="current,edge"
KERNEL_TEST_TARGET="current"
SERIALCON="ttyS2:1500000"
```

## Family file

`config/sources/families/<family>.conf` holds what all boards of one SoC family share.
Many families source a common file from `config/sources/families/include/`, for example
`rockchip64_common.inc`, `sunxi64_common.inc`, `meson64_common.inc`.

| Variable or function | Meaning |
|---|---|
| `LINUXFAMILY` | Kernel package family name. |
| `KERNELSOURCE`, `KERNELBRANCH`, `KERNEL_MAJOR_MINOR` | Kernel source per `BRANCH`. |
| `KERNELPATCHDIR`, `LINUXCONFIG` | Patch directory and kernel config name. |
| `BOOTSOURCE`, `BOOTBRANCH`, `BOOTPATCHDIR` | U-Boot source and patches. |
| `BOOTSCRIPT` | `boot-<x>.cmd:boot.cmd` from `config/bootscripts/`. |
| `BOOTENV_FILE` | `armbianEnv.txt` template from `config/bootenv/`. |
| `ARCH` | `arm64`, `armhf`, `riscv64`, `amd64`, `loong64`. |
| `write_uboot_platform` | Writes U-Boot to a disk. Used by the image build and `armbian-install`. |
| `family_tweaks`, hooks | Family changes to the image. |

A new board in a known family needs only a board file. A new SoC needs a family file,
a kernel config, patches, a boot script and U-Boot support.
Example of a full new family: https://github.com/armbian/build/pull/10674

Kernel and U-Boot details: `/usr/share/armbian-agent-skills/armbian-build/references/kernel-uboot.md`.

## Test a board change

1. Build: `./compile.sh build BOARD=<board> BRANCH=<branch> RELEASE=trixie BUILD_MINIMAL=yes BUILD_DESKTOP=no KERNEL_CONFIGURE=no`
2. Check the device tree: `./compile.sh dts-check BOARD=<board> BRANCH=<branch>`
3. Write the image to an SD card. Boot it with a serial console.
4. Check the hardware: network, USB, storage, display, Wi-Fi.
5. Do this for each branch in `KERNEL_TARGET`.

## Test in QEMU

Three board targets boot in QEMU: `qemu-uefi-x86`, `qemu-uboot-x86`, `qemu-uboot-arm64`.
Add `ENABLE_EXTENSIONS=image-output-qcow2` to get a `.img.qcow2` file:

```
./compile.sh build BOARD=qemu-uboot-arm64 BRANCH=current RELEASE=trixie \
  BUILD_MINIMAL=yes BUILD_DESKTOP=no KERNEL_CONFIGURE=no ENABLE_EXTENSIONS=image-output-qcow2
```

Run it (packages `qemu-system-arm` or `qemu-system-x86`; `ovmf` for UEFI):

```
qemu-system-aarch64 -m 2048 -machine virt -nographic -cpu cortex-a72 \
  -bios <version>.u-boot.bin \
  -nic user,model=virtio-net-pci \
  -drive if=none,media=disk,id=drive0,file=<version>.img.qcow2,discard=unmap,detect-zeroes=unmap \
  -device virtio-blk-pci,drive=drive0,bootindex=0
```

For `qemu-uboot-x86` use `qemu-system-x86_64 -machine q35,vmport=off -bios <version>.u-boot.rom`,
add `-accel kvm` on a Linux x86 host. Log in on the serial console: `root`, password `1234`.
QEMU tests boot and user space, not board hardware.

## Submit

Open a pull request at https://github.com/armbian/build. Name the tested boards and branches.
Board support rules: https://docs.armbian.com/contribute/board-support-rules/

## Sources

- Adding a board: https://docs.armbian.com/build-framework/adding-a-board/
- Board configuration: https://docs.armbian.com/build-framework/board-configuration/
- Testing with QEMU: https://docs.armbian.com/build-framework/testing-with-qemu/
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
