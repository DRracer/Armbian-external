# Debug and profile a program

Read this to debug a program with `gdb`, `strace` or `valgrind`, and to profile it with `perf`.

| Tool | Use | Example |
|---|---|---|
| `gdb` | Debug a program. Build it with `-g`. | `gdb --args ./<program> <arguments>`, attach: `sudo gdb --pid=<pid>` |
| `strace` | System calls of a process | `strace -f -o trace.txt ./<program>`, attach: `sudo strace -f -p <pid>` |
| `valgrind` | Memory errors. Very slow on small boards. | `valgrind ./<program>` |
| `perf` | CPU profile | See below |

`perf` belongs to the kernel source. The Armbian kernel packages do not contain it.

| Release | Package | Notes |
|---|---|---|
| Debian trixie | `linux-perf` | `/usr/bin/perf` from the Debian kernel source (6.12) |
| Ubuntu resolute | `linux-perf` | `/usr/bin/perf` from the Ubuntu kernel source (7.0) |
| Ubuntu noble | `linux-tools-common` | `/usr/bin/perf` is a wrapper. It looks for a `linux-tools` package of the running kernel. Armbian kernels have none. |

A `perf` of another kernel version can lack features. Check on the machine: `perf --version`, then `perf stat true`.
If it fails, tell the user. Do not promise that `perf` works on this board and kernel.
