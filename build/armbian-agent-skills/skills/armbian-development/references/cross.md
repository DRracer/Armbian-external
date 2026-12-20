# Cross-compile and run foreign binaries

Read this to build programs for the board on a PC, and to run binaries of another architecture.

## Cross-compile on a PC

A PC is much faster than a board. These packages are for a Debian or Ubuntu PC (amd64), not for the board.

| Board architecture | Package | Compiler |
|---|---|---|
| arm64 | `crossbuild-essential-arm64` (compiler only: `gcc-aarch64-linux-gnu`) | `aarch64-linux-gnu-gcc` |
| armhf | `crossbuild-essential-armhf` (compiler only: `gcc-arm-linux-gnueabihf`) | `arm-linux-gnueabihf-gcc` |
| riscv64 | `crossbuild-essential-riscv64` (compiler only: `gcc-riscv64-linux-gnu`) | `riscv64-linux-gnu-gcc` |

```
sudo apt install crossbuild-essential-arm64
aarch64-linux-gnu-gcc -o hello hello.c
file hello                                  # must show the board architecture
scp hello <user>@<board>:
```

- The program needs the same or an older libc than the board has. Build on the same release as the board, or link with `-static`.
- Remote debug: `gdbserver` on the board, `gdb-multiarch` on the PC. Read `man gdbserver`.
- Kernel modules and kernels: use the Armbian build framework, see the `armbian-build` skill.

Run binaries of another architecture with QEMU user emulation. It is slow but needs no board.

| Release | Install |
|---|---|
| Ubuntu noble | `sudo apt install qemu-user-static` |
| Debian trixie | `sudo apt install qemu-user-binfmt` (`qemu-user-static` is a transitional package for it) |
| Ubuntu resolute | `sudo apt install qemu-user-binfmt` (there is no `qemu-user-static` package) |

The packages register the binary formats through `/usr/lib/binfmt.d/`. Check: `ls /proc/sys/fs/binfmt_misc/`
shows entries such as `qemu-aarch64`. Then an arm64 container runs on a PC: `docker run --rm --platform linux/arm64 debian:trixie uname -m`.
