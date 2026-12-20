# Cinnamon on Armbian

Versions: Debian trixie Cinnamon 6.4, Ubuntu resolute Cinnamon 6.4, Ubuntu noble Cinnamon 6.0.

| Item | Value |
|---|---|
| armbian-config name | `cinnamon` |
| Display manager | lightdm with slick-greeter (`lightdm.service`) |
| Session | X11 (`cinnamon`). `cinnamon-wayland` is experimental. Armbian uses X11. |
| `XDG_CURRENT_DESKTOP` | `X-Cinnamon` |
| Settings store | dconf (as GNOME), schemas `org.cinnamon.*` |
| Armbian defaults | `/etc/dconf/db/local.d/00-desktop` (profile `/etc/dconf/profile/user`) |
| Applet settings | `~/.config/cinnamon/spices/<applet-uuid>/` (JSON) |
| Tools | `gsettings`, `dconf`, `xrandr`, `cinnamon-session-quit`, `cinnamon-screensaver-command` |
| GUI | `cinnamon-settings` (one module: `cinnamon-settings <module>`, for example `display`, `themes`) |

Run all commands as the desktop user, never with `sudo`.
`gsettings` use is the same as in `gnome.md` (get, set, reset, range, writable).

## Common tasks

| Task | Command |
|---|---|
| Application theme (dark mode) | `gsettings set org.cinnamon.desktop.interface gtk-theme 'Adwaita-dark'` (list: `ls /usr/share/themes`) |
| Desktop (panel and menu) theme | `gsettings set org.cinnamon.theme name '<theme>'` |
| Window border theme | `gsettings set org.cinnamon.desktop.wm.preferences theme '<theme>'` |
| Dark mode for GTK 4 apps | also `gsettings set org.gnome.desktop.interface color-scheme prefer-dark` |
| Icons | `org.cinnamon.desktop.interface icon-theme` (Armbian: `Numix`) |
| Cursor | `org.cinnamon.desktop.interface cursor-theme`, `cursor-size` |
| Wallpaper | `gsettings set org.cinnamon.desktop.background picture-uri 'file:///path/img.jpg'`; `picture-options`: `none wallpaper centered scaled stretched zoom spanned` |
| Fonts | `org.cinnamon.desktop.interface font-name`; window titles: `org.cinnamon.desktop.wm.preferences titlebar-font` |
| Text scale | `org.cinnamon.desktop.interface text-scaling-factor` |
| User interface scale | `org.cinnamon.desktop.interface scaling-factor` (0 = auto, 1, 2) |
| Clock | `org.cinnamon.desktop.interface clock-use-24h`, `clock-show-date`, `clock-show-seconds` |
| Keyboard layouts | `gsettings set org.gnome.libgnomekbd.keyboard layouts "['us', 'de']"`; switch keys: `gsettings set org.gnome.libgnomekbd.keyboard options "['grp\tgrp:alt_shift_toggle']"`. The X11 session does not use `org.cinnamon.desktop.input-sources`. |
| Touchpad | `org.cinnamon.desktop.peripherals.touchpad`: `tap-to-click`, `natural-scroll`, `speed`, `click-method`, `disable-while-typing`, `two-finger-scrolling-enabled`, `send-events` |
| Mouse | `org.cinnamon.desktop.peripherals.mouse`: `speed`, `left-handed`, `natural-scroll`, `accel-profile` |
| Night light (Cinnamon 6.4, not noble) | `org.cinnamon.settings-daemon.plugins.color`: `night-light-enabled`, `night-light-temperature`, `night-light-schedule-mode` (`auto`, `manual`), `night-light-schedule-from`, `night-light-schedule-to` |
| Notifications | `org.cinnamon.desktop.notifications display-notifications false` turns them off; `notification-duration`, `bottom-notifications` |
| Screen blank | `org.cinnamon.desktop.session idle-delay` (s); `org.cinnamon.settings-daemon.plugins.power sleep-display-ac`, `sleep-display-battery` (s) |
| Lock | `org.cinnamon.desktop.screensaver lock-enabled`, `lock-delay` |
| Suspend after idle | `org.cinnamon.settings-daemon.plugins.power sleep-inactive-ac-timeout`, `sleep-inactive-battery-timeout` (s, 0 = never) |
| Lid and power button | `org.cinnamon.settings-daemon.plugins.power lid-close-ac-action`, `button-power` |
| Desktop effects | `gsettings set org.cinnamon desktop-effects false` (Armbian default: off) |
| Workspaces | `org.cinnamon.desktop.wm.preferences num-workspaces` (Armbian: 2) |
| On-screen keyboard | `org.cinnamon.desktop.a11y.applications screen-keyboard-enabled true` |

## Panel and applets

```
gsettings get org.cinnamon enabled-applets
gsettings get org.cinnamon panels-height
gsettings get org.cinnamon panels-autohide
gsettings get org.cinnamon favorite-apps        # favourites in the menu
```

- `enabled-applets` entries have the form `panel1:<zone>:<order>:<uuid>:<id>`. Change it only with a backup.
- Pinned apps of the window list: Armbian sets them in
  `/usr/share/cinnamon/applets/grouped-window-list@cinnamon.org/settings-override.json`.
  User changes are in `~/.config/cinnamon/spices/grouped-window-list@cinnamon.org/`.
- Edit the panel in the GUI: right-click the panel > Panel edit mode.

## Displays

`xrandr` changes the layout until logout. Save it in `cinnamon-settings display`.
Cinnamon stores it in `~/.config/cinnamon-monitors.xml`. Details in `displays.md`.

## Session

| Task | Command |
|---|---|
| Lock | `cinnamon-screensaver-command --lock`, or `loginctl lock-session <ID>` |
| Log out (ask first) | `cinnamon-session-quit --logout` (dialog); `--no-prompt` skips it |
| Switch user | `dm-tool switch-to-greeter` |
| Session errors | `~/.xsession-errors` |
| Auto-login | `module_desktops auto de=cinnamon` (SKILL.md) |

## Reset safely

1. Back up: `dconf dump / > ~/dconf-backup-$(date +%F).ini`
2. Reset one area: `dconf reset -f /org/cinnamon/desktop/interface/`. The Armbian default from `/etc/dconf/db/local.d/00-desktop` comes back.
3. Restore if needed: `dconf load / < ~/dconf-backup-<date>.ini`

A reset of `/org/cinnamon/` also resets the panel. Ask the user first.

## Sources

- Linux Mint user guide: https://linuxmint-user-guide.readthedocs.io
- Arch wiki: https://wiki.archlinux.org/title/Cinnamon
- Armbian Cinnamon defaults: https://github.com/armbian/configng/blob/main/tools/modules/desktops/postinst/cinnamon.sh
