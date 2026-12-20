---
name: armbian-desktop
description: Handle the graphical desktop session on Armbian - GNOME, KDE Plasma, Plasma Mobile, Xfce, Cinnamon, COSMIC and the Armbian Hyprland session. Covers which desktop and session type runs, acting as the desktop user (also over SSH), dark mode, theme, accent colour, wallpaper, fonts, scaling, displays (resolution, refresh rate, rotation, multi-monitor, mirror), keyboard layout, touchpad, mouse, on-screen keyboard, panel and favourites, night light, screen lock, blank, idle, suspend, logout, auto-login, power profiles, notifications, and safe reset of desktop settings. Use when the user asks to change how the desktop looks or behaves, to fix a desktop or login problem, to set up a monitor or input device, or names gsettings, dconf, kwriteconfig, xfconf, xrandr, hyprctl, cosmic-randr, gdm, sddm or lightdm.
---

# Armbian desktop session

This skill covers the running desktop session of a user. To install, remove or switch
a desktop, or to change its tier or the auto-login, use `armbian-config`
(see "System tasks" below and the `armbian` skill).

## Rules

1. Desktop settings belong to the desktop user. Never run `gsettings`, `dconf`,
   `kwriteconfig6`, `xfconf-query`, `hyprctl` or `cosmic-randr` with `sudo`.
   As root, they write to the wrong account or fail.
2. Work as the user who owns the session. Check with `id -un` and `loginctl list-sessions`.
   If the agent runs as another account, show the command and ask the user to run it
   in a terminal of the desktop session.
3. Read the current value first. Save it. Then change it. Then read it again.
4. Before a reset or a bulk change, make a backup (see "Back up and restore").
5. Ask the user before: logout, restart of the display manager, auto-login changes,
   reboot, suspend or hibernate. These end or stop the running session.

## Step 1: find the desktop and the session type

In a terminal of the session:

```
echo "$XDG_CURRENT_DESKTOP $XDG_SESSION_TYPE $XDG_SESSION_DESKTOP"
```

Over SSH these variables describe the SSH login, not the desktop. Use logind and the
user service manager:

```
loginctl list-sessions
loginctl show-session <ID> -p Type -p Desktop -p Seat -p State -p Service -p Remote
systemctl --user show-environment | grep -E '^(XDG_CURRENT_DESKTOP|XDG_SESSION_TYPE|XDG_SESSION_DESKTOP|WAYLAND_DISPLAY|DISPLAY|XAUTHORITY)='
```

- The desktop session has a `Seat` (`seat0`) and `Type` `wayland` or `x11`. The SSH session has `Type=tty` and `Remote=yes`.
- `Desktop` can be empty (GDM leaves it empty). Then use `XDG_CURRENT_DESKTOP` from `systemctl --user show-environment`.
- Installed sessions: `ls /usr/share/wayland-sessions /usr/share/xsessions`.
- Desktops that armbian-config installed: `ls /etc/armbian/desktop/` (`<name>.tier` holds the tier).
- Display manager: `systemctl status display-manager --no-pager`.

| `XDG_CURRENT_DESKTOP` | armbian-config name | Display manager | Session type | Settings tool | Reference |
|---|---|---|---|---|---|
| `GNOME` | `gnome` | gdm3 | Wayland. GNOME 50 (resolute) has no X11 session. | `gsettings`, `gdctl` | `gnome.md` |
| `KDE` | `kde-plasma` | sddm | Wayland (Plasma 6). Plasma 5 on noble: X11 by default. | `kwriteconfig6`, `kscreen-doctor`, `plasma-apply-*` | `kde-plasma.md` |
| `KDE` (session `plasma-mobile`) | `plasma-mobile` | sddm | Wayland | as KDE Plasma | `plasma-mobile.md` |
| `XFCE` | `xfce` | lightdm | X11 | `xfconf-query`, `xrandr` | `xfce.md` |
| `X-Cinnamon` | `cinnamon` | lightdm | X11 | `gsettings org.cinnamon.*`, `xrandr` | `cinnamon.md` |
| `COSMIC` | `cosmic` | cosmic-greeter (greetd) | Wayland | files in `~/.config/cosmic`, `cosmic-randr` | `cosmic.md` |
| `Hyprland` | `hyprland` | sddm | Wayland | `hyprctl`, `~/.config/hypr/*.lua` | `hyprland.md` |

Check the `XDG_CURRENT_DESKTOP` value on the machine. Do not guess it from this table alone.

Release limits (from the armbian-config desktop definitions):

- GNOME, KDE Plasma, Xfce, Cinnamon: Debian trixie, Ubuntu noble, Ubuntu resolute (and others).
- COSMIC: Ubuntu noble and resolute only.
- Plasma Mobile and the Armbian Hyprland session: Debian forky only.

Per desktop details: read `/usr/share/armbian-agent-skills/armbian-desktop/references/<file>` from the table.
For example, for GNOME read `/usr/share/armbian-agent-skills/armbian-desktop/references/gnome.md`.
The other desktop references:
`/usr/share/armbian-agent-skills/armbian-desktop/references/kde-plasma.md`,
`/usr/share/armbian-agent-skills/armbian-desktop/references/plasma-mobile.md`,
`/usr/share/armbian-agent-skills/armbian-desktop/references/xfce.md`,
`/usr/share/armbian-agent-skills/armbian-desktop/references/cinnamon.md`,
`/usr/share/armbian-agent-skills/armbian-desktop/references/cosmic.md`,
`/usr/share/armbian-agent-skills/armbian-desktop/references/hyprland.md`.

Community desktops (budgie, deepin, i3-wm, lxqt, mate, cutefish) have no reference here.
Use their upstream documentation.

## Step 2: act as the desktop user from SSH

Log in over SSH as the same user who owns the desktop session. Most tools then work
directly: `gsettings`, `dconf`, `kwriteconfig6` and `xfconf-query` use the session bus.
The bus is at `/run/user/<UID>/bus`.

If `XDG_RUNTIME_DIR` or `DBUS_SESSION_BUS_ADDRESS` is empty (for example after `su`):

```
export XDG_RUNTIME_DIR=/run/user/$(id -u)
export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
```

Tools that talk to the compositor or the X server also need the display variables.
Import them from the user service manager:

```
eval "$(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|DISPLAY|XAUTHORITY|XDG_CURRENT_DESKTOP|XDG_SESSION_TYPE|HYPRLAND_INSTANCE_SIGNATURE)=' | sed 's/^/export /')"
```

If a variable is missing there, read it from a process of the session. No root is needed
for your own processes:

```
pid=$(pgrep -u "$(id -u)" -n -x 'gnome-shell|plasmashell|xfce4-session|cinnamon|cosmic-comp|Hyprland')
tr '\0' '\n' < /proc/$pid/environ | grep -E '^(WAYLAND_DISPLAY|DISPLAY|XAUTHORITY|XDG_CURRENT_DESKTOP)='
```

- The compositor process can lack `WAYLAND_DISPLAY`. Then list the sockets: `ls $XDG_RUNTIME_DIR/wayland-*`.
- Wayland tools (`gdctl`, `kscreen-doctor`, `cosmic-randr`, `hyprctl`) need `WAYLAND_DISPLAY` or their own socket. `hyprctl` finds the instance with `hyprctl instances`.
- X11 tools (`xrandr`, `xset`, `xinput`, `setxkbmap`) need `DISPLAY` and `XAUTHORITY`.
- A program started this way opens its windows on the desktop. Tell the user.

## System tasks: armbian-config

These need root. Run `sudo -n true` first. If it fails, show the command and ask the user to run it.
The `armbian` skill describes `armbian-config` in full.

| Task | Command |
|---|---|
| Desktops for this system (JSON) | `sudo armbian-config --api module_desktops supported` |
| Install | `sudo armbian-config --api module_desktops install de=<name> tier=<tier>` |
| Replace the current desktop | `sudo armbian-config --api module_desktops switch de=<name> tier=<tier>` |
| Tier: show | `sudo armbian-config --api module_desktops tier de=<name>` |
| Tier: change | `sudo armbian-config --api module_desktops set-tier de=<name> tier=<tier>` |
| Auto-login: on | `sudo armbian-config --api module_desktops auto de=<name>` |
| Auto-login: off | `sudo armbian-config --api module_desktops manual de=<name>` |
| Auto-login status (exit code 0 = on) | `sudo armbian-config --api module_desktops login de=<name>` |
| Display manager: off | `sudo armbian-config --api module_desktops disable` |
| Display manager: on | `sudo armbian-config --api module_desktops enable`, then check `systemctl is-active display-manager`. If it fails: the `armbian-kiosk` skill, part "Leave the kiosk and undo" |
| Translations of the system language | `sudo armbian-config --api module_desktops translations` |

`<tier>` is one of `minimal`, `mid`, `full`.

- `auto` and `manual` restart the display manager. This ends the running desktop session. Ask first.
- `disable` stops the display manager. `switch` removes the other desktops. Both can end the running desktop session. Ask first.
- Do not edit `/etc/gdm3/*.conf`, `/etc/sddm.conf.d/autologin.conf` or `/etc/lightdm/lightdm.conf.d/22-armbian-autologin.conf` by hand. `module_desktops` owns these files.
- Never install a desktop with plain `apt install`. `module_desktops` adds the display manager, branding and defaults.

## Task index

| Task | Read |
|---|---|
| Resolution, refresh rate, scaling, rotation, several monitors, primary, mirror | `/usr/share/armbian-agent-skills/armbian-desktop/references/displays.md` |
| Keyboard layout (desktop and console), touchpad, mouse, on-screen keyboard | `/usr/share/armbian-agent-skills/armbian-desktop/references/input.md` |
| Dark mode, theme, accent colour, icons, cursor, wallpaper, fonts | `/usr/share/armbian-agent-skills/armbian-desktop/references/appearance.md` |
| Login, auto-login, lock, idle, blank, suspend, hibernate, logout, user switch, power profiles | `/usr/share/armbian-agent-skills/armbian-desktop/references/session-power.md` |
| Panel, dock, favourites, notifications, night light, reset of one desktop | the desktop reference from the table in Step 1 |

## Back up and restore

Make a backup before a reset or a change to many keys. Keep it in the home folder.

| Desktop | Back up | Restore |
|---|---|---|
| GNOME, Cinnamon (dconf) | `dconf dump / > ~/dconf-backup-$(date +%F).ini` | `dconf load / < ~/dconf-backup-<date>.ini` |
| KDE Plasma, Plasma Mobile | the command below the table | log out, `tar xzf <file> -C ~`, log in |
| Xfce | `tar czf ~/xfce-config-$(date +%F).tgz -C ~ .config/xfce4` | log out, `tar xzf <file> -C ~`, log in |
| COSMIC | `tar czf ~/cosmic-config-$(date +%F).tgz -C ~ .config/cosmic` | log out, `tar xzf <file> -C ~`, log in |
| Hyprland | `tar czf ~/hypr-config-$(date +%F).tgz -C ~ .config/hypr` | `tar xzf <file> -C ~`, `hyprctl reload` |

KDE backup:

```
(cd ~ && ls -d .config/kdeglobals .config/kwinrc .config/kcminputrc .config/kxkbrc .config/plasma-org.kde.plasma.desktop-appletsrc .config/plasmashellrc .config/powerdevilrc .config/kscreenlockerrc 2>/dev/null | tar czf ~/kde-config-$(date +%F).tgz -T -)
```

A fresh KDE account does not have all these files. `ls -d` gives `tar` only the files that exist. A file that exists and cannot be read fails the backup.
Check the archive before a reset: `tar tzf <file>` must list the files.

Armbian defaults come from system files, not from the home folder:

- GNOME and Cinnamon: `/etc/dconf/db/local.d/` (profile `/etc/dconf/profile/user`). A reset of a user key returns to the Armbian value.
- New users get files from `/etc/skel/` (Xfce, COSMIC, Hyprland).

## Troubleshooting

| Symptom | Check |
|---|---|
| Black screen or back at the login screen | `journalctl -b -u $(systemctl show -p Id --value display-manager) --no-pager -n 50`, `journalctl --user -b --no-pager -n 100` |
| X11 session errors | `~/.xsession-errors` |
| No Wayland session offered | `ls /usr/share/wayland-sessions`; the GPU driver: `ls /dev/dri`, `journalctl -b -k --no-pager -g drm` |
| A setting does not stay | It has a system default or lock: `gsettings writable <schema> <key>`; for Xfce, `xfconf-query -c <channel> -l -v` |
| The desktop is slow on a board | Check `uname -r` and the kernel branch in `/etc/armbian-release`. Some boards have GPU acceleration only on a `vendor` or `edge` kernel. Ask on the forum (see Sources). |

Desktop logs of the user: `journalctl --user -b`. System logs need the group `adm` or `sudo`.

## Related skills

- `armbian-desktop-media`: audio, Bluetooth, GPU acceleration, video playback, screen capture.
- `armbian-desktop-apps`, `armbian-remote-desktop`, `armbian-printing`: applications, remote access, printers.
- `armbian-boards`: facts about the board (SoC, GPU, kernel branches).
- `armbian-hardware`: device tree overlays for DSI panels and touchscreens.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian desktops (armbian-config): https://docs.armbian.com/config/desktops/ (Markdown: `https://raw.githubusercontent.com/armbian/documentation/main/docs/config/desktops.md`)
- Desktop definitions and branding: https://github.com/armbian/configng/tree/main/tools/modules/desktops
- Forum, software and userspace: https://forum.armbian.com/forum/203-software-applications-userspace/ (RSS: add `.xml/`)
- Board forum sections: see `sources.md`. Display and GPU problems are often board specific.
- GNOME: https://help.gnome.org; KDE: https://userbase.kde.org, https://docs.kde.org; Xfce: https://docs.xfce.org; Hyprland: https://wiki.hypr.land; COSMIC: https://github.com/pop-os/cosmic-epoch
- Arch wiki (good for all desktops; package names differ): https://wiki.archlinux.org/title/GNOME, https://wiki.archlinux.org/title/KDE, https://wiki.archlinux.org/title/Xfce, https://wiki.archlinux.org/title/Cinnamon, https://wiki.archlinux.org/title/COSMIC, https://wiki.archlinux.org/title/Hyprland
