# Plasma Mobile on Armbian

Plasma Mobile is the KDE touch interface for phones and tablets. It uses the same
settings files and tools as KDE Plasma 6. Read `kde-plasma.md` for the tools.
This page lists what differs.

| Item | Value |
|---|---|
| armbian-config name | `plasma-mobile` (one package set: all tiers install the same) |
| Releases | Debian forky only |
| Display manager | sddm, session `plasma-mobile` |
| Session type | Wayland |
| Shell | `org.kde.plasma.mobileshell`, home screen "Folio" |
| Settings app | `plasma-settings` (launcher `org.kde.mobile.plasmasettings`) |
| Environment | `plasma-mobile-envmanager` writes mobile defaults at each login |
| Tools | as KDE Plasma 6: `kreadconfig6`, `kwriteconfig6`, `kscreen-doctor`, `plasma-apply-*`, `qdbus6` |

Run all commands as the desktop user, never with `sudo`.

## Armbian defaults

- Wallpaper package `/usr/share/wallpapers/Armbian` (light and dark image).
- Dock: Phone, Messages, Browser, Camera. First page: calendar, photos, music, clock, weather, maps, contacts, recorder, settings, Discover, terminal, QR scanner.
- The home screen hides apps in `~/.config/applications-blacklistrc` (group `Applications`, key `blacklist`). Armbian hides Armbian Config and Merkuro Contacts there. An empty list stays empty.
- Short app names (Messages, Browser, Music, Maps ...) come from copies in `$XDG_RUNTIME_DIR/armbian-plasma-mobile/applications`, made at each login by `/etc/profile.d/armbian-plasma-mobile.sh`.
- Terminal: `qmlkonsole`, through `/usr/share/armbian/plasma-mobile/terminal` (set in `/etc/xdg/kdeglobals`).
- English with a US locale shows a 24-hour clock outside 12-hour countries (`LC_TIME=en_GB.UTF-8`).
- The first-start wizard skips the time and Wi-Fi pages. Armbian first login sets them.
- Discover installs Flathub apps.

## Common tasks

| Task | How |
|---|---|
| Dark mode | `plasma-apply-colorscheme BreezeDark` |
| Wallpaper | `plasma-apply-wallpaperimage <file or wallpaper package>` |
| Screen rotation, scale | `kscreen-doctor`, see `displays.md`. Auto-rotation needs a sensor driver (`iio-sensor-proxy`); check `monitor-sensor` if installed. |
| Show a hidden app | remove its ID from `blacklist` in `~/.config/applications-blacklistrc`, then log in again |
| Virtual keyboard | `maliit-keyboard`, selected in Settings > Virtual Keyboard. Debian forky had no `maliit-keyboard` package at the time of writing: check `apt-cache policy maliit-keyboard`. |
| Screen lock, idle, power | `kscreenlockerrc`, `powerdevilrc` as in `kde-plasma.md`, or the Settings app |
| Mobile data, calls, SMS | ModemManager: `mmcli -L`, `mmcli -m 0`. The hardware needs a modem driver on the board. |
| Weather location | Armbian adds the time zone city once. Change it in the Weather app. |

## Phone hardware on boards

Most boards have no modem, no sensors and no battery gauge. Plasma Mobile still runs.
Check the hardware first:

```
mmcli -L                              # modems
ls /sys/bus/iio/devices/              # sensors
ls /sys/class/power_supply/           # battery
```

## Reset safely

Back up and reset as in `kde-plasma.md`. The home screen layout is in a `plasma-*-appletsrc` file for the mobile shell.
Find it with `ls ~/.config/plasma-*-appletsrc`. Back it up before a change.

## Sources

- Plasma Mobile: https://plasma-mobile.org
- Source: https://invent.kde.org/plasma/plasma-mobile
- Armbian defaults: https://github.com/armbian/configng/blob/main/tools/modules/desktops/postinst/plasma-mobile.sh
