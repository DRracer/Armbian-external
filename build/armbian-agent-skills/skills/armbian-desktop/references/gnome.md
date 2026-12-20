# GNOME on Armbian

Versions: Debian trixie GNOME 48, Ubuntu noble GNOME 46, Ubuntu resolute GNOME 50.

| Item | Value |
|---|---|
| armbian-config name | `gnome` |
| Display manager | gdm3 (unit `gdm.service`) |
| Session type | Wayland. GNOME 50 has no X11 session. Older releases can have an X11 session in `/usr/share/xsessions`. |
| Settings store | dconf, user database `~/.config/dconf/user` |
| Armbian defaults | `/etc/dconf/db/local.d/00-bg`, `/etc/dconf/db/local.d/00-app-folders` (profile `/etc/dconf/profile/user`) |
| Tools | `gsettings`, `dconf`, `gnome-extensions`, `gdctl` (GNOME 48 and later), `gnome-session-quit` |
| GUI | `gnome-control-center` (Settings), `gnome-tweaks` |

Run all commands as the desktop user, without `sudo`. Over SSH, see "Step 2" in SKILL.md.

## Read, change, reset

```
gsettings get <schema> <key>
gsettings range <schema> <key>          # allowed values
gsettings set <schema> <key> <value>
gsettings reset <schema> <key>          # back to the default (Armbian or GNOME)
gsettings list-recursively <schema>
gsettings writable <schema> <key>       # false: locked by the administrator
```

- A change applies at once. No restart is needed.
- A key that does not exist in this GNOME version gives `No such key`. Check with `gsettings list-keys <schema>`.
- `gsettings reset` returns to the system default. The default can differ from the value the user had before. Save the old value first.
- Reset one folder: `dconf reset -f /org/gnome/desktop/interface/`. Back up first: `dconf dump / > ~/dconf-backup-$(date +%F).ini`.
- Never delete `~/.config/dconf/user` while the session runs.

## Common tasks

| Task | Command |
|---|---|
| Dark mode | `gsettings set org.gnome.desktop.interface color-scheme prefer-dark` (light: `default` or `prefer-light`) |
| Accent colour (GNOME 47 and later) | `gsettings set org.gnome.desktop.interface accent-color orange`. Values: `blue teal green yellow orange red pink purple slate`. GNOME 50 also has `brown`. |
| GTK 3 theme (legacy apps) | `gsettings set org.gnome.desktop.interface gtk-theme 'Adwaita-dark'` |
| Icon theme | `gsettings set org.gnome.desktop.interface icon-theme 'Numix'` (Armbian default) |
| Cursor | `gsettings set org.gnome.desktop.interface cursor-theme 'Adwaita'`, `cursor-size 24` |
| Wallpaper | `gsettings set org.gnome.desktop.background picture-uri 'file:///path/img.jpg'` and the same for `picture-uri-dark`. `picture-options`: `zoom`, `scaled`, `centered`, `stretched`, `wallpaper`, `spanned`, `none`. |
| Lock screen picture | `gsettings set org.gnome.desktop.screensaver picture-uri 'file:///path/img.jpg'` |
| Fonts | `org.gnome.desktop.interface font-name 'Adwaita Sans 11'`, `document-font-name`, `monospace-font-name`, `font-antialiasing`, `font-hinting` |
| Text size | `gsettings set org.gnome.desktop.interface text-scaling-factor 1.25` |
| Display scale | `gdctl` or Settings > Displays. See `displays.md`. |
| Clock 12 or 24 hours | `gsettings set org.gnome.desktop.interface clock-format 24h` |
| Battery percent | `gsettings set org.gnome.desktop.interface show-battery-percentage true` |
| Animations off (slow GPU) | `gsettings set org.gnome.desktop.interface enable-animations false` |
| Keyboard layouts | `gsettings set org.gnome.desktop.input-sources sources "[('xkb', 'us'), ('xkb', 'de')]"`. Options: `xkb-options "['grp:alt_shift_toggle']"`. |
| Touchpad | `org.gnome.desktop.peripherals.touchpad`: `tap-to-click`, `natural-scroll`, `speed` (-1 to 1), `click-method` (`default`, `none`, `areas`, `fingers`), `disable-while-typing`, `send-events` (`enabled`, `disabled`, `disabled-on-external-mouse`) |
| Mouse | `org.gnome.desktop.peripherals.mouse`: `speed`, `left-handed`, `natural-scroll`, `accel-profile` (`default`, `flat`, `adaptive`) |
| Key repeat | `org.gnome.desktop.peripherals.keyboard`: `delay`, `repeat-interval`, `numlock-state` |
| Dock favourites | `gsettings get org.gnome.shell favorite-apps`, then `set` the full list of `.desktop` file names |
| Workspaces | `org.gnome.mutter dynamic-workspaces`, `org.gnome.desktop.wm.preferences num-workspaces` (Armbian: 4 fixed) |
| Window buttons | `gsettings set org.gnome.desktop.wm.preferences button-layout 'appmenu:minimize,maximize,close'` |
| Night light | `org.gnome.settings-daemon.plugins.color`: `night-light-enabled true`, `night-light-temperature 3500`, `night-light-schedule-automatic false`, `night-light-schedule-from 20.0`, `night-light-schedule-to 6.0` |
| Screen blank after idle | `gsettings set org.gnome.desktop.session idle-delay 600` (seconds, 0 = never) |
| Screen lock | `org.gnome.desktop.screensaver lock-enabled true`, `lock-delay 0` (seconds after blank) |
| Automatic suspend | `org.gnome.settings-daemon.plugins.power`: `sleep-inactive-ac-type 'nothing'` or `sleep-inactive-ac-timeout 0`; the same for `battery` |
| Power button | `gsettings set org.gnome.settings-daemon.plugins.power power-button-action 'interactive'` (`nothing suspend hibernate interactive`) |
| Do not disturb | `gsettings set org.gnome.desktop.notifications show-banners false` |
| Notifications on lock screen | `gsettings set org.gnome.desktop.notifications show-in-lock-screen false` |
| Notifications of one app | see "Notifications" below |
| On-screen keyboard | `gsettings set org.gnome.desktop.a11y.applications screen-keyboard-enabled true` |
| High contrast | `gsettings set org.gnome.desktop.a11y.interface high-contrast true` |

## Notifications

Per app settings use a relocatable schema. The path uses the app ID with dots changed to dashes:

```
gsettings get org.gnome.desktop.notifications application-children
gsettings set org.gnome.desktop.notifications.application:/org/gnome/desktop/notifications/application/org-gnome-ptyxis/ enable false
```

Keys: `enable`, `show-banners`, `show-in-lock-screen`, `details-in-lock-screen`, `enable-sound-alerts`.

## Extensions

```
gnome-extensions list --enabled
gnome-extensions info <uuid>
gnome-extensions disable <uuid>
gnome-extensions enable <uuid>
```

- `enable` and `disable` change the key `org.gnome.shell enabled-extensions` in the user database.
  After that, the user value overrides the Armbian default list.
- System extensions: `/usr/share/gnome-shell/extensions/`. User extensions: `~/.local/share/gnome-shell/extensions/`.
- A newly installed extension shows after the next login. On Wayland, GNOME Shell cannot restart in place.
- All user extensions off (for a test): `gsettings set org.gnome.shell disable-user-extensions true`.

Armbian enables these extensions when they are installed:

| UUID | Purpose |
|---|---|
| `appindicatorsupport@rgcjonas.gmail.com` (Debian), `ubuntu-appindicators@ubuntu.com` (Ubuntu) | Tray icons |
| `tilingshell@ferrarodomenico.com` | Window tiling layouts |
| `armbian-panel@armbian.com` | Show Apps and workspace buttons in the top bar |
| `armbian-agents@armbian.com` | AI agents panel (mid and full tiers) |

Ubuntu's `tiling-assistant@ubuntu.com` is disabled.

## Displays

GNOME 48 and later have `gdctl`. GNOME 46 (noble) does not: use Settings > Displays.
`gdctl` details are in `displays.md`. GNOME stores a saved layout in `~/.config/monitors.xml`. The file exists only after a saved change.

## Session

| Task | Command |
|---|---|
| Lock the screen | `loginctl lock-session <session-ID>` |
| Log out (ask first) | `gnome-session-quit --logout` (dialog), add `--no-prompt` to skip it |
| Open a Settings panel | `gnome-control-center <panel>`, for example `display`, `power`, `keyboard`. List: `gnome-control-center --list`. Over SSH, import the session variables first (SKILL.md, Step 2). |

## Reset GNOME settings safely

1. Back up: `dconf dump / > ~/dconf-backup-$(date +%F).ini`
2. Reset one area, for example the top bar and dock: `dconf reset -f /org/gnome/shell/`
3. Check the result. GNOME applies most keys at once.
4. Restore if needed: `dconf load / < ~/dconf-backup-<date>.ini`

A full reset (`dconf reset -f /`) also removes the keyboard layouts and app settings.
Ask the user before it.

## Sources

- GNOME help: https://help.gnome.org
- GNOME administration (dconf, locks): https://help.gnome.org/admin/system-admin-guide/stable/
- Arch wiki: https://wiki.archlinux.org/title/GNOME
- Armbian GNOME defaults: https://github.com/armbian/configng/blob/main/tools/modules/desktops/postinst/gnome.sh
