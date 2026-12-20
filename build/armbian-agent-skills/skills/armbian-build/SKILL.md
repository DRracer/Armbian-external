---
name: armbian-build
description: Build Armbian OS images, kernels and u-boot with the Armbian build framework (github.com/armbian/build) - compile.sh commands and switches, userpatches, customize-image.sh, extensions and hooks, extra packages, branding, kernel config and patches, new boards and families, QEMU tests, build logs and failures. Use when the user asks to build or customize an image, kernel or u-boot, add a board, patch a kernel, or fix a failed build, for example "Build desktop image for Orangepi 5".
---

# Armbian image builds

The Armbian build framework makes images for more than 450 boards. One command
makes one image.

## Check the host first

A build needs:

- An x86_64 or arm64 machine (riscv64 works too). A fast PC or server is best. A small board is very slow.
- Docker, or a native build host. Check with `docker info`.
  - With a working Docker, `compile.sh` runs the build in a container. This is the default.
  - Without Docker, `compile.sh` builds natively with `sudo`. The documented native host is
    Armbian or Debian 13 (trixie). A release that the framework does not know stops the build
    with `Unsupported build system`.
  - To build natively when Docker also works, add `PREFER_DOCKER=no`.
- At least 8 GB RAM, about 50 GB of free disk, and a network connection.
- Time: 30 minutes to several hours. The first build downloads toolchains and caches.

If the host does not have these, tell the user. Do not start the build.

## Get the framework

```
git clone --depth=1 https://github.com/armbian/build
cd build
```

## Turn the request into parameters

Find each value in the repository. Do not guess.

| Parameter | Where to find it |
|---|---|
| `BOARD` | File name in `config/boards/`, without the extension. `.conf`: supported. `.csc`: community. `.tvb`: TV box. `.wip`: work in progress. `.eos`: end of support, do not build. Match the user's words with `grep -il '<words>' config/boards/*` and with `BOARD_NAME=` in the files. |
| `BRANCH` | `KERNEL_TARGET=` in the board file, for example `current,edge,vendor`. `vendor`: the board vendor kernel, best hardware support (video, NPU). `current`: LTS mainline. `edge`: newest mainline. |
| `RELEASE` | `config/distributions/<release>/support`. Use `supported`: today `trixie` (Debian), `noble` and `resolute` (Ubuntu). |
| `DESKTOP_ENVIRONMENT` | A file name in `tools/modules/desktops/yaml/` of https://github.com/armbian/configng, without `.yaml`, for example `gnome`, `kde-plasma`, `xfce`. The build reads this list from configng. |
| `DESKTOP_TIER` | `minimal`, `mid` or `full`. |

Several boards can match the user's words. Example: "Orangepi 5" matches
`orangepi5`, `orangepi5-plus`, `orangepi5-max`, `orangepi5-ultra`, `orangepi5b`
and `orangepi5pro`. Ask the user if the words do not select one board.
Board facts (hardware, support level, what works): `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`.

Ask the user for missing choices. If the user wants the defaults, use:
the first `vendor` or `current` branch in `KERNEL_TARGET`, `RELEASE=trixie`,
`DESKTOP_ENVIRONMENT=gnome`, `DESKTOP_TIER=mid`.

## Build

Desktop image:

```
./compile.sh build BOARD=orangepi5 BRANCH=vendor RELEASE=trixie \
  BUILD_DESKTOP=yes BUILD_MINIMAL=no DESKTOP_ENVIRONMENT=gnome DESKTOP_TIER=mid \
  KERNEL_CONFIGURE=no
```

| Image type | Switches |
|---|---|
| Server (CLI) | `BUILD_DESKTOP=no BUILD_MINIMAL=no` |
| Minimal | `BUILD_DESKTOP=no BUILD_MINIMAL=yes` |
| Desktop | `BUILD_DESKTOP=yes BUILD_MINIMAL=no DESKTOP_ENVIRONMENT=<de> DESKTOP_TIER=<tier>` |

Other targets:

- Kernel packages only: `./compile.sh kernel BOARD=<board> BRANCH=<branch>`
- U-Boot only: `./compile.sh uboot BOARD=<board> BRANCH=<branch>`

Without all parameters, `compile.sh` opens dialog boxes. You cannot use them.
Always give all parameters. Always give `KERNEL_CONFIGURE=no`.

Some commands are interactive: `kernel-config`, `uboot-config`, `kernel-patch`, `uboot-patch`.
Tell the user to run them in a terminal.

## Run and report

- Run the build in the background. Send its output to a log file. Report progress from the log.
- The image goes to `output/images/` as `Armbian-*.img` (or `.img.xz`). Packages go to `output/debs/`.
- Logs go to `output/logs/`. On a failure, read the newest `log-*.log` and show the error lines.
- Write the image to an SD card or USB disk with `armbian-imager`, or with `dd` after a check of
  the target device with the user. `./compile.sh flash CARD_DEVICE=/dev/sdX` also works.
  All three erase the target device. Ask first.
- Do not use `SHARE_LOG=yes` without the user's yes: it uploads the build log.

## More tasks

Read the reference for the task:

| Task | Reference |
|---|---|
| All commands (`docker-shell`, `rootfs`, `dts-check`, `show-extensions`, `inventory-boards`, ...) and important switches | `/usr/share/armbian-agent-skills/armbian-build/references/commands.md` |
| Add packages or files, `customize-image.sh`, `userpatches/` config files, extensions and hooks, branding, first-boot presets | `/usr/share/armbian-agent-skills/armbian-build/references/customize.md` |
| Kernel config, kernel and U-Boot patches, install own kernel or U-Boot on a board, artifacts and caches | `/usr/share/armbian-agent-skills/armbian-build/references/kernel-uboot.md` |
| Board files and variables, new board or SoC family, QEMU tests | `/usr/share/armbian-agent-skills/armbian-build/references/boards.md` |
| Failed build, logs, Docker, disk space, mirrors, patch failures, build bug reports | `/usr/share/armbian-agent-skills/armbian-build/references/troubleshooting.md` |

Rules for all build tasks:

- Put changes in `userpatches/`, not in framework files, unless the user wants a pull request.
- Check each switch name in the docs or with `grep -rn '<SWITCH>' lib/ config/ extensions/`.
  Old switches can stop the build, for example `PACKAGE_LIST_ADDITIONAL` and `lib.config`.
- To debug the running board itself, use `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md`.

## Sources

Shared list of sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`

- Getting started: https://docs.armbian.com/build-framework/getting-started/
- Commands: https://docs.armbian.com/build-framework/commands/basic/, https://docs.armbian.com/build-framework/commands/advanced/
- Switches: https://docs.armbian.com/build-framework/switches/
- User configurations: https://docs.armbian.com/build-framework/user-configurations/
- Extensions: https://docs.armbian.com/build-framework/extensions/
- Adding a board: https://docs.armbian.com/build-framework/adding-a-board/
- Source and issues: https://github.com/armbian/build
- Forum, build framework section: https://forum.armbian.com
