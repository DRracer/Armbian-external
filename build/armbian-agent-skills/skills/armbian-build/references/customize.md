# Customize an image

Read this to add packages, files, settings or branding to an image, or to write an extension.

Put all changes in `userpatches/`. Do not edit the framework files: a `git pull` keeps
`userpatches/`. The first run of `compile.sh` creates `userpatches/`.
`USERPATCHES_PATH=<dir>` selects another directory.

## userpatches layout

| Path | Use |
|---|---|
| `userpatches/config-<name>.conf` | Switches and hook functions. `./compile.sh <name>` loads it. |
| `userpatches/customize-image.sh` | Runs in a chroot of the image, before the image is closed. |
| `userpatches/customize-image-host.sh` | Runs on the build host before `customize-image.sh`. |
| `userpatches/overlay/` | Files for `customize-image.sh`. The chroot sees them in `/tmp/overlay`. |
| `userpatches/extensions/<name>.sh` | Own extensions. They win over `extensions/` with the same name. |
| `userpatches/config/boards/<board>.conf` | Own board files. |
| `userpatches/config/sources/families/<family>.conf` | Sourced after the framework family file. |
| `userpatches/kernel/<KERNELPATCHDIR>/`, `userpatches/u-boot/<BOOTPATCHDIR>/` | Own patches. |
| `userpatches/linux-<family>-<branch>.config` | Own kernel config. `userpatches/config/kernel/` also works. |
| `userpatches/bootscripts/<file>`, `userpatches/bootenv/<file>` | Own boot script or `armbianEnv.txt` template. |
| `userpatches/firstboot.conf` | Preset answers for the first-boot setup. |

`userpatches/lib.config` is not supported. The build stops if it exists.

## Config file

```
# userpatches/config-myimage.conf
BOARD="orangepi5"
BRANCH="vendor"
RELEASE="trixie"
BUILD_MINIMAL="no"
BUILD_DESKTOP="no"
KERNEL_CONFIGURE="no"
ENABLE_EXTENSIONS="ccache"
```

```
./compile.sh build myimage
```

## Add or remove packages

Use one of these methods. Do not use `PACKAGE_LIST_ADDITIONAL`: it is obsolete and the
build stops when it is set.

1. In a hook function, in a config file or an extension. `add_packages_to_image` adds
   to the image, `add_packages_to_rootfs` adds to the cached rootfs (causes a rootfs rebuild),
   `remove_packages` removes from all lists:

```
function extension_prepare_config__my_packages() {
	add_packages_to_image htop tmux
	remove_packages nano
}
```

2. In `customize-image.sh`, with apt in the chroot:

```
apt-get install -y --no-install-recommends htop tmux
```

3. In a board or family file: `PACKAGE_LIST_BOARD`, `PACKAGE_LIST_BOARD_REMOVE`,
   `PACKAGE_LIST_FAMILY`, `PACKAGE_LIST_FAMILY_REMOVE`.

`PACKAGE_LIST_RM` only controls `armbian-zsh`. Do not use it for other packages.

## customize-image.sh

The framework copies it to `/tmp/customize-image.sh` in the image and runs it in a chroot
with these arguments: `RELEASE`, `LINUXFAMILY`, `BOARD`, `BUILD_DESKTOP`, `ARCH`.
A non-zero exit code stops the build. The template is `config/templates/customize-image.sh.template`.

```
#!/bin/bash
RELEASE=$1; LINUXFAMILY=$2; BOARD=$3; BUILD_DESKTOP=$4; ARCH=$5
cp /tmp/overlay/my.conf /etc/my.conf
systemctl enable my-service
```

The chroot runs target-architecture code. On another host architecture, it uses
`qemu-user-static`. Do not start services in the chroot.

Root filesystem resize at first boot, from `customize-image.sh`:

- `touch /root/.no_rootfs_resize`: no resize.
- `echo 50% > /root/.rootfs_resize`: use half of the media. A value like `3887103s` sets the end sector.

## Extensions

An extension is a bash file with functions only. A function `<hook>__<name>` runs at
the hook `<hook>`. Two underscores. A number prefix orders them: `__100_x` runs before
`__500_y`. No number means `500`.

- Enable: `ENABLE_EXTENSIONS=a,b` on the command line, or `enable_extension "a"` in a
  config file or in another extension.
- Official extensions: `extensions/`. List: `ls extensions/`.
  Documented list: https://docs.armbian.com/build-framework/extensions/list/
- All hook names of this checkout: `./compile.sh show-extensions`.
  With documentation: `./compile.sh show-extensions SHOW_EXTENSIONS=docs`.
- A directory extension `extensions/<name>/<name>.sh` gets `${EXTENSION_DIR}`.
- Skip one hook function: `extension_hook_opt_out "<hook>__<name>"` (unsupported, at own risk).

Often used hooks:

| Hook | When |
|---|---|
| `extension_prepare_config` | Early. Set variables, add packages. |
| `post_family_config` | After the family file. Change board or family variables. |
| `custom_kernel_config` | Change kernel options. |
| `pre_customize_image` | Before `customize-image.sh`. Only distribution repositories. |
| `post_armbian_repo_customize_image` | Armbian repository is ready. |
| `post_customize_image` | After `customize-image.sh`. |
| `post_build_image` | Image file is complete. |
| `run_after_build` | End of the build. |

Example `userpatches/extensions/my-tweaks.sh`:

```
function post_customize_image__my_tweaks() {
	display_alert "my-tweaks" "set hostname" "info"
	echo "myhost" > "${SDCARD}/etc/hostname"
}
```

## Branding

| Switch | Effect |
|---|---|
| `VENDOR` | Name in `/etc/os-release`, `/etc/issue`, `/etc/armbian-release`. Default `Armbian-unofficial`. |
| `VENDORPRETTYNAME`, `VENDORURL`, `VENDORSUPPORT`, `VENDORBUGS`, `VENDORDOCS`, `VENDORPRIVACY` | Text and links in `/etc/os-release`. |
| `VENDORCOLOR`, `VENDORLOGO` | Colour and logo. |
| `MAINTAINER`, `MAINTAINERMAIL` | Package maintainer. |
| `PLYMOUTH` | Boot splash on or off. |
| `IMAGE_VERSION` | Version in the image file name and on the image. |

Details: https://docs.armbian.com/build-framework/switches/branding/

## First-boot settings

`userpatches/firstboot.conf` presets the first-boot answers (root password, user, locale,
network). Keys: https://docs.armbian.com/user-guide/autoconfig/

## Sources

- User configurations: https://docs.armbian.com/build-framework/user-configurations/
- Extensions: https://docs.armbian.com/build-framework/extensions/, hooks: https://docs.armbian.com/build-framework/extensions/hooks/
- Image contents switches: https://docs.armbian.com/build-framework/switches/image-contents/
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
