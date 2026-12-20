---
name: armbian-boards
description: Facts about every board that Armbian supports - name, vendor, SoC and hardware, support level, maintainers, kernel branches, install notes (NVMe, SPI, eMMC), pinouts, schematics, images to download, test results. Use when the user asks about a board, which board to buy or pick, what works on a board, which image or kernel to use, or where its downloads, pinout or forum section are.
---

# Armbian boards

Armbian runs on more than 450 boards. This skill has a catalog of all of them. Network sources
add install notes, images, test results and forum topics.

Data in this skill comes from the Armbian build framework and https://github.armbian.com.
It can be some weeks old. For the newest state, use the network sources below.

## 1. Find the board

The catalog: `/usr/share/armbian-agent-skills/armbian-boards/references/boards.tsv`.
One line per board, tab-separated. Columns:

| Column | Meaning |
|---|---|
| `board` | Board ID. Armbian uses it everywhere: `BOARD=` of builds, download addresses, file names. |
| `support` | `supported`, `community`, `wip`, `tvbox` or `eos`. See "Support levels". |
| `name`, `vendor` | Board name and vendor. |
| `family` | SoC family in the build framework, for example `rockchip-rk3588`, `meson-g12b`, `sun50iw9`. |
| `kernel_branches` | Kernel branches that Armbian builds for the board: `vendor`, `current`, `edge`, sometimes `legacy`. |
| `maintainers` | GitHub names of the board maintainers. Empty: no maintainer. |
| `hardware` | Short hardware summary: SoC, CPU, RAM, storage, network. |
| `instructions`, `pinout`, `schematic` | `yes` if Armbian has install notes, a pinout image, a schematic. |

Search by any words the user gives. Search is case-insensitive:

```
grep -i 'orange pi 5' /usr/share/armbian-agent-skills/armbian-boards/references/boards.tsv
grep -i 'rk3588' /usr/share/armbian-agent-skills/armbian-boards/references/boards.tsv | cut -f1-3,6
```

Board names often have variants (`orangepi5`, `orangepi5-plus`, `orangepi5-max`, ...).
If the words match more than one board, show the matches and ask.

On an Armbian machine, the board of this machine is `BOARD=` in `/etc/armbian-release`.

## 2. Install notes

If `instructions` is `yes`, read the install notes of the board. They tell how to install to
NVMe, eMMC, SATA or SPI flash, and board-specific steps and problems:

```
curl -sL https://cache.armbian.com/board-instructions/<board>.md
```

The address redirects to a mirror: keep `-L`.

## 3. Images and downloads

The image index lists every published image. It is a large JSON file (about 5 MB).
Never read it whole. Filter it:

```
curl -s https://github.armbian.com/armbian-images.json |
  jq -r '.assets[] | select(.board_slug=="orangepi5")
    | [.distro, .branch, .variant, .kernel_version, .armbian_version, .redi_url] | @tsv'
```

Useful fields: `distro` (release), `branch` (kernel branch), `variant` (`minimal`, `gnome`,
`kde-plasma`, ...; `-crypt` means an encrypted root), `kernel_version`, `file_size`, `file_date`,
`redi_url` (stable download address for the newest image of this kind), `board_pinout`,
`board_schematic`, `company_website`, `board_introduced`.

If `jq` is missing, use `python3 -c` with the `json` module.

Web pages:

- Board page with downloads: `https://armbian.com/boards/<board>`
- Download folder: `https://dl.armbian.com/<board>/`
- Pinout image: `https://cache.armbian.com/board-pinouts/<board>.png`
- Schematic (PDF): `https://cache.armbian.com/board-schematics/<board>.pdf`

To write an image to an SD card, use `armbian-imager`, or `dd` after a check of the target
device with the user. Check the `.sha` file of the image.

## 4. Kernel branches

| Branch | Meaning |
|---|---|
| `vendor` | Kernel from the board or SoC vendor. Often best for video, NPU and camera. Older base. |
| `legacy` | An older kernel that some boards keep. |
| `current` | Long-term mainline kernel. Recommended for most use. |
| `edge` | Newest mainline kernel. New features, more risk. |

To switch the branch on a running board, use the `armbian` skill (`module_armbian_firmware`).

## 5. Support levels

| `support` | Level | Meaning |
|---|---|---|
| `supported` | Standard support | A maintainer tests releases. Images for each release. |
| `community` | Community maintained | Only the community supports it. Weekly community builds. It can be removed. |
| `wip` | Staging | A maintainer works on it. No stable images yet. |
| `tvbox` | TV box | Community maintained TV boxes. Expect problems. |
| `eos` | End of support | No new images. Do not recommend it. |

Some boards have Platinum support: a business relationship with Armbian. The image index
shows it in the field `platinum`.

Rules: https://raw.githubusercontent.com/armbian/documentation/main/docs/contribute/board-support-rules.md

## 6. Deeper facts

Read these on demand. They need the network.

- Board config: `https://raw.githubusercontent.com/armbian/build/main/config/boards/<board>.<ext>`
  (`<ext>` is `conf`, `csc`, `wip`, `tvb` or `eos`, from the `support` column: supported=conf,
  community=csc, wip=wip, tvbox=tvb, eos=eos). It has the device tree file, boot setup,
  serial console and enabled features.
- Family config: `https://raw.githubusercontent.com/armbian/build/main/config/sources/families/<family>.conf`
- Kernel config: `config/kernel/linux-<linuxfamily>-<branch>.config` in the same repository.
- Test results of the Armbian test fleet: `https://raw.githubusercontent.com/armbian/documentation/main/docs/status/board-tests.md`
  (large; search it for the board ID).
- Wi-Fi throughput per board and chip: `https://raw.githubusercontent.com/armbian/documentation/main/docs/status/wifi-performance.md`
- Open issues: `https://api.github.com/search/issues?q=repo:armbian/build+<board>+is:open`

## 7. Forum

Each popular board or SoC family has a forum section. Find it on https://forum.armbian.com/.
Read its newest topics through its RSS feed: the section address plus `.xml/`.
Examples:

- Orange Pi 5: `https://forum.armbian.com/forum/206-orange-pi-5.xml/`
- Rockchip: `https://forum.armbian.com/forum/175-rockchip.xml/`
- Allwinner: `https://forum.armbian.com/forum/173-allwinner-sunxi/` (add `.xml/` for RSS)
- Amlogic: `https://forum.armbian.com/forum/172-amlogic-meson/`
- TV boxes: `https://forum.armbian.com/forum/190-tv-boxes-running-armbian/`

The forum search refuses scripts. See the sources page for other ways.

## How to answer

- Say which source each fact comes from: catalog, install notes, image index, forum.
- For "which board should I buy", compare boards with `supported` level and a maintainer first.
  Mention the kernel branches and what the user needs (NVMe, video, NPU, Wi-Fi).
- Do not guess hardware facts that the sources do not show. Say that you do not know, and
  point to the vendor website (`company_website` in the image index) or the schematic.

## Sources

- Shared sources page: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Downloads: https://www.armbian.com/download
- Board support rules: https://docs.armbian.com (contribute/board-support-rules)
- Build framework board files: https://github.com/armbian/build/tree/main/config/boards
