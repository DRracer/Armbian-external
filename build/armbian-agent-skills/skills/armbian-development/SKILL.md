---
name: armbian-development
description: Use an Armbian machine to develop software - compiler toolchain (build-essential, git, cmake, pkg-config, gdb), Armbian kernel headers and out-of-tree kernel modules with DKMS, Python with venv and pipx (externally-managed-environment error), Node.js, Rust and cargo, Go, Java, cross-compiling from a PC for arm64, armhf or riscv64, running foreign binaries with qemu-user and binfmt, remote development with code-server or VS Code Remote SSH, device access groups (dialout, gpio, i2c, spi, video, render), debugging with gdb, strace and perf, and storage wear when compiling on an SD card. Use when the user asks to install a compiler or development tools, set up a development environment, install kernel headers, build a driver or kernel module, fix a DKMS error, fix "pip install" errors, install Node.js, Rust, Go or Java, cross-compile a program for the board, run VS Code on or against the board, or debug or profile a program.
---

# Software development on Armbian

Armbian user space is Debian or Ubuntu. Development tools come from the distribution packages.
The kernel is from Armbian: kernel headers and `perf` differ from Debian and Ubuntu.

Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.

Ask the user before you:

- install or remove kernel headers, or install a kernel module (it changes the running kernel),
- reboot,
- download and run an install script from the Internet,
- install Python packages outside a virtual environment,
- open a development server to the network. This includes the code-server install of section 8: it has no login.

To build Armbian images, kernels or U-Boot, read `/usr/share/armbian-agent-skills/armbian-build/SKILL.md`.
To send a fix to a project, read `/usr/share/armbian-agent-skills/armbian-contribute/SKILL.md`.

## 1. Know the machine

```
. /etc/os-release; echo "$ID $VERSION_CODENAME"
dpkg --print-architecture          # arm64, armhf, riscv64 or amd64
uname -r                           # running kernel
nproc; free -h; df -h / /tmp
findmnt -no SOURCE,FSTYPE /        # mmcblk: SD card or eMMC. nvme, sd: disk.
```

Package versions differ between releases. Check before you promise a version: `apt-cache policy <package>`.

## 2. Base toolchain

```
sudo apt update
sudo apt install build-essential git cmake pkg-config gdb
```

| Package | Gives |
|---|---|
| `build-essential` | `gcc`, `g++`, `make`, libc headers |
| `git` | Also: `sudo armbian-config --api module_git-cli install` |
| `cmake`, `ninja-build`, `meson` | Build systems |
| `pkg-config` | Compiler flags of installed libraries |
| `clang`, `lldb` | LLVM compiler and debugger |
| `ccache` | Compiler cache for repeated builds |
| `gdb`, `strace`, `ltrace`, `valgrind` | Debug tools, see part 9 |

Library headers are in `lib<name>-dev` packages. Find one: `apt-cache search <name> | grep -- -dev`.

Optional shell: `sudo armbian-config --api module_zsh install` changes the login shell of all users to zsh.
Ask the user first.

## 3. Kernel headers

A kernel module must be built against the headers of the running kernel.

Armbian kernel packages have the names `linux-image-<branch>-<family>` and `linux-headers-<branch>-<family>`.
Example: `linux-headers-current-rockchip64`. Debian and Ubuntu header packages do not fit an Armbian kernel.

Read-only checks:

```
grep -E '^(BRANCH|LINUXFAMILY)=' /etc/armbian-release
dpkg -l 'linux-image-*' 'linux-headers-*' | grep ^ii
ls -d /lib/modules/$(uname -r)/build       # exists: headers of the running kernel are installed
```

- The image package and the headers package must have the same version in `dpkg -l`.
- `uname -r` must be the kernel of the installed image package. If the kernel package was upgraded
  and the machine did not reboot, they differ. Ask the user to reboot first.

Install:

```
sudo armbian-config --api module_headers install
sudo armbian-config --api module_headers status; echo $?     # 0: installed
```

- `install` selects `linux-headers-<branch>-<family>` from `/etc/armbian-release`. It also installs `build-essential` and `git`.
- Without `/etc/armbian-release` it uses `linux-headers-` plus `uname -r` without the architecture suffix.
- The headers package compiles kernel build scripts on the machine after the install. This takes some minutes on a slow board.
- The headers are in `/usr/src/linux-headers-<kernel version>`.
- `sudo armbian-config --api module_headers remove` also removes `build-essential` and deletes `/usr/src/linux-headers*`. Ask the user first.

If apt has no headers package with the version of the installed image, do not install a different version.
Update both packages together (`sudo apt update`, then `apt list --upgradable`), or build both: see the `armbian-build` skill.

## 4. Out-of-tree kernel module

A quick test build, in the directory of the module source:

```
make -C /lib/modules/$(uname -r)/build M=$PWD modules
sudo insmod ./<name>.ko
sudo dmesg | tail
sudo rmmod <name>
```

A bad module can crash the machine or stop the boot. Ask the user before `insmod`. Do not load it at boot before it is tested.

DKMS builds the module again for each new kernel:

```
sudo apt install dkms
dkms status
```

1. Put the source in `/usr/src/<name>-<version>/`.
2. Add a `dkms.conf` file there. Keys: `PACKAGE_NAME`, `PACKAGE_VERSION`, `BUILT_MODULE_NAME[0]`,
   `DEST_MODULE_LOCATION[0]`, `AUTOINSTALL="yes"`. Read `man dkms`, section `DKMS.CONF`.
3. Run the steps:

```
sudo dkms add -m <name> -v <version>
sudo dkms build -m <name> -v <version>
sudo dkms install -m <name> -v <version>
dkms status
sudo modprobe <name>
```

Remove: `sudo dkms remove -m <name> -v <version> --all`.

- A failed build: read `/var/lib/dkms/<name>/<version>/build/make.log`.
- DKMS options differ between releases. Ubuntu noble has DKMS 3.0. Debian trixie and Ubuntu resolute have 3.2.
  DKMS 3.0 has no `unbuild` action and no `--help` option. Read `man dkms` on the machine.
- A kernel upgrade builds all DKMS modules for the new kernel. This needs the new headers package.
  The build can fail when the new kernel changed an interface. Then the module is missing after the reboot.
- After each kernel upgrade, before the reboot, run `dkms status`. Each module must show `installed` for the new kernel.
  If the machine needs the module to boot or for the network, tell the user and do not reboot.
- Many drivers have a distribution package `<name>-dkms`. Prefer it: `apt-cache search -- -dkms`.

Kernel module problems on the board: `/usr/share/armbian-agent-skills/armbian-hardware/SKILL.md`, part "Kernel modules".

## 5. Python

Debian and Ubuntu protect the system Python (PEP 668). `pip install <name>` stops with
`error: externally-managed-environment`. This is not a fault. Choose one way:

| Need | Way |
|---|---|
| A library that the distribution has | `sudo apt install python3-<name>` (check: `apt-cache policy python3-<name>`) |
| Libraries for one project | Virtual environment, see below |
| A command-line program written in Python | `pipx install <name>` |

```
sudo apt install python3-venv python3-pip pipx
python3 -m venv ~/venv/<project>
~/venv/<project>/bin/pip install <name>
~/venv/<project>/bin/python <script>.py
```

- `pipx ensurepath` adds the pipx program directory to `PATH`. `pipx list` shows the installed programs.
- A virtual environment that must see the apt Python libraries: add `--system-site-packages` to `python3 -m venv`.
- Never run `pip install --break-system-packages`, and never run `sudo pip install`, without the user's yes.
  They can break apt packages that use Python.
- Small boards have few ready-made Python packages (wheels), most of all on armhf and riscv64.
  pip then compiles the package. This needs `build-essential` and `python3-dev`, and it can take long.
- Python versions: trixie 3.13, noble 3.12, resolute 3.14.

## 6. Node.js, Rust, Go, Java

| Language | Distribution packages | trixie | noble | resolute |
|---|---|---|---|---|
| Node.js | `nodejs`, `npm` | 20 | 18 | 22 |
| Rust | `cargo` (brings `rustc`), or `rustup` | 1.85 | 1.75 | 1.93 |
| Go | `golang-go` | 1.24 | 1.22 | 1.26 |
| Java | `default-jdk` | OpenJDK 21 | OpenJDK 21 | OpenJDK 25 |

Check the version on the machine: `apt-cache policy <package>`.

- For a newer Node.js (NodeSource, nvm) or a newer Rust (`rustup`), read `/usr/share/armbian-agent-skills/armbian-development/references/languages.md`.
- Upstream install scripts: download the script, show it to the user, run it only after the user's yes.
- Rust and C++ builds use much RAM. On a small board limit the jobs: `cargo build -j 2`, `make -j2`.
  If the kernel stops the compiler (`journalctl -k -g 'Out of memory'`), use one job and read the same reference.

## 7. Cross-compile on a PC

A PC is much faster than a board. Cross compilers are packages for a Debian or Ubuntu PC, not for the board:
`crossbuild-essential-arm64`, `crossbuild-essential-armhf`, `crossbuild-essential-riscv64`.

For the compiler names, remote debug, and running foreign binaries with QEMU and binfmt,
read `/usr/share/armbian-agent-skills/armbian-development/references/cross.md`.

## 8. Remote development

| Way | What it needs |
|---|---|
| Editor on the PC, files over SSH (VS Code Remote SSH and others) | A working SSH login on the board. SSH setup and keys: `/usr/share/armbian-agent-skills/armbian-security/references/ssh.md`. Board requirements: the VS Code documentation in "Sources". |
| VS Code in a browser (code-server) | Docker. arm64 or x86-64 only. |

The install opens port 8443 on all interfaces with no login. Each person who reaches the port gets a shell in the container.
Tell the user this and get a yes before the install. The module has no option for a password.

```
sudo armbian-config --api module_code-server install
sudo armbian-config --api module_code-server status; echo $?
```

- Container `code-server`, image `lscr.io/linuxserver/code-server`. The module installs Docker if it is missing.
- Web page: `http://<board address>:8443`.
- Data and projects: `/armbian/code-server/config` on the board is `/config` in the container. The editor sees only this directory.
- The module sets no password. The image then has no login: each person who reaches port 8443 gets a shell in the container.
  Tell the user. Use it only on a trusted network, or put a password in front of it.
- A password needs a container with the variable `PASSWORD` or `HASHED_PASSWORD`. The module does not set them.
  Containers: `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.
- `remove` deletes the container and the image. `purge` also deletes `/armbian/code-server`. Ask the user before `purge`.

## 9. Device access and debugging

Access to a device node goes through its group. Check: `ls -l /dev/<node>` and `id -nG`.

| Group | Devices |
|---|---|
| `dialout` | Serial ports: `/dev/ttyUSB*`, `/dev/ttyACM*`, `/dev/ttyS*` |
| `gpio`, `i2c`, `spi` | `/dev/gpiochip*`, `/dev/i2c-*`, `/dev/spidev*`, if the group exists on the image |
| `video`, `render` | Cameras and video devices (`/dev/video*`), GPU render nodes (`/dev/dri/renderD*`) |

The Armbian first login adds the first user to these groups, if they exist. Add another user:
`sudo usermod -aG dialout <user>`. The user must log in again. Do not use `chmod 666` on device nodes.
Buses, pins and overlays: `/usr/share/armbian-agent-skills/armbian-hardware/SKILL.md`.

For `gdb`, `strace`, `valgrind` and `perf` (its package differs between releases),
read `/usr/share/armbian-agent-skills/armbian-development/references/debug.md`.

## 10. Storage wear and speed

Compiling writes many small files. This wears an SD card and is slow on it.

- Find the disk under the build directory: `findmnt -no SOURCE,FSTYPE --target <directory>`.
- Best: a build directory on NVMe, SATA or a USB disk. See `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`.
- Small builds: use a RAM file system. Check `findmnt /tmp`: `tmpfs` or `zram` means RAM. The size is limited: `df -h /tmp`.
  Files there are lost at power off. Keep the source on the disk and only the build output in RAM.
- Rust: `CARGO_TARGET_DIR=<directory> cargo build` puts the build output in another directory.
- CMake: `cmake -S . -B <directory>` does the same.
- Large projects: cross-compile on a PC, see part 7.

## Sources

Shared sources page: `/usr/share/armbian-agent-skills/armbian/references/sources.md`

- This machine: `man dkms`, `man gdb`, `man strace`, `/usr/lib/armbian-config/*.sh`
- armbian-config kernel and headers: https://docs.armbian.com/config/kernel/
- code-server module: https://docs.armbian.com/software/code-server/, image: https://github.com/linuxserver/docker-code-server
- Kernel module builds: https://docs.kernel.org/kbuild/modules.html
- DKMS: https://github.com/dell/dkms
- Python and PEP 668: https://packaging.python.org/en/latest/specifications/externally-managed-environments/, pipx: https://pipx.pypa.io
- Node.js: https://github.com/nodesource/distributions, https://github.com/nvm-sh/nvm
- Rust: https://rustup.rs, https://doc.rust-lang.org/cargo/
- Cross toolchains: https://wiki.debian.org/CrossToolchains, QEMU user emulation: https://wiki.debian.org/QemuUserEmulation
- VS Code Remote SSH: https://code.visualstudio.com/docs/remote/ssh
- perf: https://perfwiki.github.io
- Forum: https://forum.armbian.com
