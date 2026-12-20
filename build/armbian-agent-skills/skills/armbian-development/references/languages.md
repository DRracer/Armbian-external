# Node.js, Rust, Go and Java on Armbian

Read this for language toolchains that are newer than the distribution packages, and for builds on boards with little RAM.
Package versions differ between releases. Check first: `apt-cache policy <package>`.

## Node.js

| Release | `nodejs` package |
|---|---|
| Debian trixie | 20 |
| Ubuntu noble | 18 |
| Ubuntu resolute | 22 |

```
apt-cache policy nodejs
sudo apt install nodejs npm
```

Node.js 18 has no upstream support. If the project needs a newer version, use an upstream source.
Both sources below use an install script. Download it, show it to the user, and run it only after the user's yes.

| Source | Scope | Steps as upstream documents them |
|---|---|---|
| NodeSource apt repository | System-wide `nodejs` package | Download `https://deb.nodesource.com/setup_lts.x` to a file. Run the file with `sudo -E bash <file>`. Then `sudo apt install nodejs`. A number selects a version: `setup_22.x`. |
| nvm | One user, in the home directory, no root | Read the install part of the nvm README. The script address contains the nvm version. Then `nvm install --lts` and `nvm use --lts`. |

NodeSource lists the Debian and Ubuntu releases that it supports. Check that list for this release first.
It adds an apt repository: this is a change of the package sources.
Do not run `sudo npm install -g`. Use a project directory, or nvm.

## Rust

| Way | Packages | Notes |
|---|---|---|
| Distribution compiler | `sudo apt install cargo` (brings `rustc`) | Rust 1.85 on trixie, 1.75 on noble, 1.93 on resolute |
| `rustup` from the distribution | `sudo apt install rustup`, then `rustup default stable` | In trixie, noble (universe) and resolute (universe). Newest Rust, per user. |
| `rustup` from upstream | Install script from https://rustup.rs | Download it, show it to the user, run it only after the user's yes. |

The `rustup` package and the `cargo` package both contain `/usr/bin/cargo`. Install one of them.

Rust builds use much RAM. On a board with little RAM:

- Limit the jobs: `cargo build -j 2`. Use `-j 1` if the kernel stops the compiler (`journalctl -k -g 'Out of memory'`).
- Check swap: `swapon --show; zramctl`. Armbian uses zram swap. Settings: `/usr/share/armbian-agent-skills/armbian-monitoring/SKILL.md`.
- Slow or frozen machine during a build: `/usr/share/armbian-agent-skills/armbian-debug/references/performance.md`.
- The same limit helps C and C++ builds: `make -j2`.

## Go and Java

| Language | Package | Version |
|---|---|---|
| Go | `golang-go` | 1.24 on trixie, 1.22 on noble, 1.26 on resolute |
| Java | `default-jdk` (no GUI libraries: `default-jdk-headless`) | OpenJDK 21 on trixie and noble, 25 on resolute |

Other OpenJDK versions: `apt-cache search --names-only '^openjdk-.*-jdk$'`. Check: `go version`, `java -version`.
