# Where to find answers

Use the sources in this order. Local sources are exact for this machine.
Network sources need a connection. Tell the user which source an answer comes from.

## 1. This machine

- `man <command>`, `<command> --help`, `/usr/share/doc/<package>/`
- Installed armbian-config modules: `/usr/lib/armbian-config/*.sh`
- Board and release: `/etc/armbian-release`, `/etc/os-release`
- Logs: `journalctl -b`, `journalctl --user -b`, `dmesg`

## 2. Armbian documentation

Site: https://docs.armbian.com. Read the Markdown source, it is smaller than the HTML:
`https://raw.githubusercontent.com/armbian/documentation/main/docs/<page>`. The page names below include `.md`.

| Topic | Page |
|---|---|
| First steps, update, troubleshooting | `getting-started/first-steps.md`, `getting-started/updating.md`, `getting-started/troubleshooting.md` |
| Install to eMMC/NVMe | `getting-started/install-to-internal-storage.md` |
| Networking, first boot config | `user-guide/networking.md`, `user-guide/autoconfig.md` |
| Troubleshooting, recovery, FAQ | `user-guide/troubleshooting.md` (section Recovery), `user-guide/faq.md` |
| Releases and support model | `releases/index.md`, `releases/release-model.md` |
| armbian-config: kernel, desktops, storage, access, user, updates, network, language | `config/kernel.md`, `config/desktops.md`, `config/storage.md`, `config/access.md`, `config/user.md`, `config/updates.md`, `config/network.md`, `config/localisation.md` |
| armbian-config software modules | `software/<name>.md`, for example `software/docker.md`. The list is in `mkdocs.yml`. |
| Build framework | `build-framework/getting-started.md`, `build-framework/commands/basic.md`, `build-framework/commands/advanced.md`, `build-framework/switches/*.md`, `build-framework/user-configurations.md`, `build-framework/extensions/*.md`, `build-framework/adding-a-board.md`, `build-framework/board-configuration.md`, `build-framework/testing-with-qemu.md` |

The full page list: `https://raw.githubusercontent.com/armbian/documentation/main/mkdocs.yml` (key `nav`).

## 3. Armbian forum

Site: https://forum.armbian.com. Users and developers report board problems and fixes there.

- The forum search refuses scripts (HTTP 403). Do not use it.
- Topic pages can be read: `https://forum.armbian.com/topic/<id>-<slug>/`
- Each section has an RSS feed with its newest topics: add `.xml/` to the section address.
  Examples: `https://forum.armbian.com/forum/175-rockchip.xml/`, `https://forum.armbian.com/forum/206-orange-pi-5.xml/`.
  All new topics: `https://forum.armbian.com/discover/all.xml/`
- The section list is on https://forum.armbian.com/. Board sections have the board name in the address.
- To find a topic by words, use a web search with `site:forum.armbian.com`, if you have one.

Forum answers can be old. Check the date and the kernel branch against this machine.

## 4. Armbian source and issues

- Build framework: https://github.com/armbian/build
- armbian-config: https://github.com/armbian/configng
- Documentation: https://github.com/armbian/documentation
- Extra packages (firstrun, agents, ...): https://github.com/armbian/external
- Issue and pull request search, no sign-in (10 requests per minute):
  `https://api.github.com/search/issues?q=repo:armbian/build+<words>`
- With the GitHub CLI: `gh search issues --repo armbian/build <words>`

## 5. General Linux

Armbian is Debian or Ubuntu with its own kernel and boot setup. Their documentation
applies to user space, not to the kernel and boot of a board.

- Debian wiki: https://wiki.debian.org
- Arch wiki, very complete for desktop software: https://wiki.archlinux.org. Its package names and paths can differ.
- Ubuntu documentation: https://documentation.ubuntu.com
- Upstream manuals of desktops and tools, for example https://help.gnome.org, https://userbase.kde.org
