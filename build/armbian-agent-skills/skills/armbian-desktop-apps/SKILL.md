---
name: armbian-desktop-apps
description: Install and set up desktop applications on Armbian - apt, Flatpak and Flathub (arm64 availability), AppImage, armbian-config software modules (OBS Studio, Steam, Heroic, Armbian Imager), web browsers on arm64 (Chromium, Firefox, Firefox ESR), default applications (xdg-mime, xdg-settings, mimeapps.list), autostart (~/.config/autostart, systemd user services), desktop entries (.desktop files), installing fonts (fc-list, fc-cache), system language and locale (localectl, locale-gen, update-locale, translations), time zone, and the user groups a desktop needs (video, render, audio, plugdev, netdev, bluetooth, lpadmin, sudo). Use when the user asks to install or remove an app, find an app for ARM, change the default browser or the app that opens a file type, start an app at login, add a menu entry, install fonts, change the language or time zone, or fix permission problems with devices.
---

# Armbian desktop applications

Install software, set default and startup applications, fonts, language, time zone and groups.
For theme, UI fonts, displays and input, use `/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`.
For `armbian-config`, use `/usr/share/armbian-agent-skills/armbian/SKILL.md`.

## Rules

1. Root commands start with `sudo`. Run `sudo -n true` first. If it fails, show the
   command and ask the user to run it.
2. User settings (default apps, autostart, user fonts, Flatpak `--user`) belong to the
   desktop user. Never run them with `sudo`.
3. Ask before you remove packages or data.
4. Check the architecture first: `dpkg --print-architecture` (`arm64`, `armhf`, `amd64`, `riscv64`).
   Many applications have no `armhf` or `riscv64` build.
5. Never install a desktop with plain `apt`. Use `module_desktops` (see the `armbian` skill).

## Choose the install method

| Method | When | Command |
|---|---|---|
| armbian-config module | A module exists for the app | `sudo armbian-config --api <module> install` |
| apt | The package exists in Debian, Ubuntu or the Armbian repository | `sudo apt install <package>` |
| Flatpak (Flathub) | No good package; the app has a build for this architecture | `flatpak install --user flathub <app-id>` |
| AppImage | The vendor ships only an AppImage | see "AppImage" |

Find an app:

```
apt-cache search <words>
apt-cache policy <package>
flatpak search <words>
```

`apt-cache policy` shows the repository. `apt.armbian.com` packages come from Armbian.

### armbian-config modules for desktop apps

All modules and commands: `/usr/share/armbian-agent-skills/armbian/references/modules.tsv`
(columns: module, command, help). Search it:

```
grep -i -E 'obs|steam|heroic|appimage' /usr/share/armbian-agent-skills/armbian/references/modules.tsv
```

| App | Module | Notes |
|---|---|---|
| OBS Studio | `module_obs` | Rockchip hardware encoder build where it exists. Check `module_obs supported` first. |
| Steam | `module_steam` | arm64: Steam beta client with FEX emulation. amd64: Valve package. |
| Heroic Games Launcher | `module_heroic` | arm64 and amd64 |
| Armbian Imager | `module_appimage` with `app=armbian-imager` | Desktop tier `mid` also installs the `armbian-imager` package |

`module_steam purge` removes games and user data. Ask first.

## Web browsers

The desktop tier `mid` installs a browser. arm64 and armhf get `chromium`, amd64 gets
`google-chrome-stable`.

| Release | arm64 browsers from apt |
|---|---|
| Debian trixie | `chromium`, `firefox-esr` (no `firefox` package) |
| Ubuntu noble, resolute | `chromium`, `firefox` from `apt.armbian.com` |

- Ubuntu's own `chromium` and `firefox` packages install a snap. Armbian has no snapd.
  `module_desktops` writes `/etc/apt/preferences.d/armbian-desktops`. It pins these
  packages to `apt.armbian.com`. Check: `apt-cache policy firefox chromium`.
- The candidate must come from `apt.armbian.com` on Ubuntu. If it comes from
  `archive.ubuntu.com`, do not install it. The pin file is missing.
- Google Chrome has no ARM build. Use Chromium.
- Flathub has Firefox and Chromium for aarch64: `org.mozilla.firefox`, `org.chromium.Chromium`.

## Flatpak and Flathub

GNOME and COSMIC (tiers `mid` and `full`) and Plasma Mobile install `flatpak` and add the
system remote `flathub`. Other desktops and tier `minimal`: `sudo apt install flatpak`.

```
flatpak remotes
arch=$(flatpak --default-arch)          # aarch64 or x86_64
flatpak remote-info --arch="$arch" flathub <app-id>
flatpak remote-ls flathub --app --arch="$arch" --columns=application
```

- `remote-info` fails when the app has no build for that architecture.
  Use `aarch64` for arm64. Flathub has no `armhf` and no `riscv64` builds.
- System installs need root or a polkit password. The agent cannot type it.
  Install for the user instead:

```
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y flathub <app-id>
flatpak run <app-id>
flatpak list --app
flatpak update --user -y
flatpak uninstall --user <app-id>
```

- A Flatpak app downloads a runtime of several hundred MB the first time. Check free space: `df -h ~`.
- File access of an app: `flatpak info --show-permissions <app-id>`.

## AppImage

An AppImage needs FUSE 2. The package is `libfuse2t64` on Debian trixie, Ubuntu noble and resolute.

```
sudo apt install libfuse2t64
```

```
chmod +x ~/Applications/<name>.AppImage
~/Applications/<name>.AppImage
```

- The AppImage must match the CPU: `aarch64` for arm64, `x86_64` for amd64.
- `module_appimage` installs only the AppImages in its own list (now `armbian-imager`)
  to `/armbian/appimages` with a menu entry:
  `sudo armbian-config --api module_appimage install app=armbian-imager`.

## Default applications

The desktop user runs these. File: `~/.config/mimeapps.list`.

```
xdg-settings get default-web-browser
xdg-settings set default-web-browser chromium.desktop
xdg-mime query filetype <file>
xdg-mime query default application/pdf
xdg-mime default org.gnome.Papers.desktop application/pdf
```

- The value is the name of a `.desktop` file. List them:
  `ls /usr/share/applications ~/.local/share/applications /var/lib/flatpak/exports/share/applications`.
- Open a file with its default app: `xdg-open <file>`.

## Desktop entries (menu items)

A menu item is a `.desktop` file. User entries go to `~/.local/share/applications/`.

```
[Desktop Entry]
Type=Application
Name=My Tool
Exec=/usr/local/bin/mytool %F
Icon=utilities-terminal
Terminal=false
Categories=Utility;
```

```
desktop-file-validate ~/.local/share/applications/mytool.desktop
update-desktop-database ~/.local/share/applications
```

`desktop-file-validate` is in `desktop-file-utils`.

## Autostart at login

Two ways. Both are per user.

1. XDG autostart: copy a `.desktop` file to `~/.config/autostart/`.
   System entries are in `/etc/xdg/autostart/`. To disable one for the user, copy it to
   `~/.config/autostart/` and add `Hidden=true`.
2. systemd user service: for programs without a window, or that must restart.

```
mkdir -p ~/.config/systemd/user
systemctl --user daemon-reload
systemctl --user enable --now <name>.service
systemctl --user status <name>.service --no-pager
journalctl --user -u <name>.service -b --no-pager
```

For a graphical program as a user service, use `WantedBy=graphical-session.target`.
The Armbian Hyprland session has its own startup list in its configuration.
See `/usr/share/armbian-agent-skills/armbian-desktop/references/hyprland.md`.

## Fonts

To choose the interface font, use the `armbian-desktop` skill (appearance).

```
fc-list : family | sort -u | less
fc-match sans-serif
apt-cache search fonts- | grep -i <name>
```

- System fonts: `sudo apt install fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji`.
- User fonts: copy the font files to `~/.local/share/fonts/`, then run `fc-cache -f`.
- Missing characters (boxes): install `fonts-noto-cjk` for Chinese, Japanese and Korean,
  `fonts-noto-color-emoji` for emoji.

## Language, locale and time zone

Read `/usr/share/armbian-agent-skills/armbian-desktop-apps/references/language.md`.
It covers locale generation (differs between Debian and Ubuntu), the system language,
desktop translations (`module_desktops translations`) and the time zone.

Quick check: `localectl status`, `timedatectl status`.

## User groups

Device access on a desktop needs group membership. Armbian adds the first user to most groups.

| Group | Gives access to |
|---|---|
| `video`, `render` | GPU, cameras, video decoders (`/dev/dri`, `/dev/video*`) |
| `audio` | Sound cards directly (PipeWire works without it in the session) |
| `input` | Input devices |
| `plugdev` | Removable devices, some USB tools |
| `netdev` | Network settings |
| `bluetooth` | Bluetooth control |
| `lpadmin` | Printer administration (CUPS) |
| `sudo` | Root commands |
| `dialout` | Serial ports |

```
id -nG
getent group render
sudo usermod -aG video,render <user>
```

- The change applies after the next login.
- New users: the `armbian-security` skill, `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.

## Sources

- Shared sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Armbian documentation: https://docs.armbian.com (`config/desktops.md`, `config/localisation.md`, `software/<name>.md`)
- Armbian forum: https://forum.armbian.com
- Flathub: https://docs.flathub.org, Flatpak: https://docs.flatpak.org
- Desktop entry, autostart and MIME specifications: https://specifications.freedesktop.org
- Debian locales: https://wiki.debian.org/Locale
