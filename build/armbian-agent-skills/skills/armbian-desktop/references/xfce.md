# Xfce on Armbian

Versions: Debian trixie Xfce 4.20, Ubuntu resolute Xfce 4.20, Ubuntu noble Xfce 4.18.

| Item | Value |
|---|---|
| armbian-config name | `xfce` |
| Display manager | lightdm with slick-greeter (`lightdm.service`) |
| Session | X11 (`xfce`). Xfce 4.20 also has an experimental Wayland session (`xfce-wayland`). Armbian uses X11. |
| Settings store | xfconf, files in `~/.config/xfce4/xfconf/xfce-perchannel-xml/<channel>.xml` |
| System defaults | `/etc/xdg/xfce4/xfconf/xfce-perchannel-xml/`, panel default `/etc/xdg/xfce4/panel/default.xml` |
| Armbian defaults | lightdm and slick-greeter files in `/etc/lightdm/`, default apps in `/usr/share/applications/xfce-mimeapps.list`, menu changes in `/etc/xdg/menus/xfce-applications.menu` |
| Tools | `xfconf-query`, `xfce4-panel`, `xfdesktop`, `xrandr`, `xfce4-session-logout`, `xflock4` |
| GUI | `xfce4-settings-manager`, `xfce4-display-settings`, `xfce4-keyboard-settings`, `xfce4-mouse-settings` |

Run all commands as the desktop user, never with `sudo`. Over SSH, `xfconf-query` needs the
session bus (SKILL.md, Step 2). `xrandr` and `xfdesktop` also need `DISPLAY` and `XAUTHORITY`.

## Read, change, reset

```
xfconf-query -l                                  # channels
xfconf-query -c <channel> -l -v                  # properties and values
xfconf-query -c <channel> -p <property>          # one value
xfconf-query -c <channel> -p <property> -s <value>
xfconf-query -c <channel> -p <property> -n -t <type> -s <value>   # create (types: string int uint bool double)
xfconf-query -c <channel> -p <property> -r       # reset one property
xfconf-query -c <channel> -m                     # watch changes, then change it in the GUI
```

- A change applies at once.
- Do not edit the XML files while the session runs. xfconfd keeps its own copy and writes it back.
- To find an unknown property, run `xfconf-query -c <channel> -m`, then change the setting in the GUI.

## Common tasks

| Task | Channel | Property and value |
|---|---|---|
| GTK theme (dark mode) | `xsettings` | `/Net/ThemeName` (for example `Adwaita-dark`; list: `ls /usr/share/themes`) |
| Window border theme | `xfwm4` | `/general/theme` |
| Icons | `xsettings` | `/Net/IconThemeName` |
| Cursor | `xsettings` | `/Gtk/CursorThemeName`, `/Gtk/CursorThemeSize` |
| Fonts | `xsettings` | `/Gtk/FontName 'Sans 10'`, `/Gtk/MonospaceFontName` |
| Font DPI (text size) | `xsettings` | `/Xft/DPI` (96 = 100 %) |
| Scale (integer) | `xsettings` | `/Gdk/WindowScalingFactor` (1 or 2) |
| Wallpaper | `xfce4-desktop` | `/backdrop/screen0/monitor<OUTPUT>/workspace<N>/last-image`. List the channel: `xfconf-query -c xfce4-desktop -l`. Set the `last-image` property of the monitor and workspace that the user names. Set all of them only when the user asks for one wallpaper everywhere. Then `xfdesktop --reload`. |
| Keyboard layouts | `keyboard-layout` | `/Default/XkbDisable false`, `/Default/XkbLayout 'us,de'`, `/Default/XkbVariant ','`, `/Default/XkbOptions/Group 'grp:alt_shift_toggle'` |
| Key repeat, Num Lock | `keyboards` | `/Default/KeyRepeat/Delay`, `/Default/KeyRepeat/Rate`, `/Default/Numlock` |
| Touchpad, mouse | `pointers` | one folder per device; list with `xfconf-query -c pointers -l -v` |
| Displays | `displays` | use `xrandr`, then save in `xfce4-display-settings`. See `displays.md`. |
| Do not disturb | `xfce4-notifyd` | `/do-not-disturb true` |
| Screen blank and off | `xfce4-power-manager` | `/xfce4-power-manager/blank-on-ac`, `dpms-on-ac-sleep`, `dpms-on-ac-off` (minutes) |
| Suspend after idle | `xfce4-power-manager` | `/xfce4-power-manager/inactivity-on-ac`, `inactivity-on-battery` |
| Lock before suspend | `xfce4-power-manager` | `/xfce4-power-manager/lock-screen-suspend-hibernate` |
| Screensaver and lock (only with package `xfce4-screensaver`; Armbian installs `light-locker`) | `xfce4-screensaver` | `/saver/enabled`, `/saver/idle-activation/delay` (minutes), `/lock/enabled`, `/lock/saver-activation/delay` |

Properties that do not exist yet need `-n -t <type>`. Values in the power manager are minutes.
Read the current value first. Some values mean "never" (for example 0). Check in the power manager dialog.

## Panel

```
xfconf-query -c xfce4-panel -l -v | head -50
xfce4-panel -r            # restart the running panel
xfce4-panel -p 1          # open the preferences of panel 1
xfce4-panel --add=<plugin-name>
```

Reset the panel to the default (ask first, it removes the user's panel layout):

```
tar czf ~/xfce-panel-$(date +%F).tgz -C ~ .config/xfce4/panel .config/xfce4/xfconf/xfce-perchannel-xml/xfce4-panel.xml
xfconf-query -c xfce4-panel -p / -r -R
xfce4-panel -r
```

## Night light

Xfce has no night light. Use `redshift` (X11) if the user agrees to install it.

## Session

| Task | Command |
|---|---|
| Lock | `xflock4`, or `light-locker-command -l` (Armbian installs `light-locker`) |
| Log out (ask first) | `xfce4-session-logout --logout` |
| Switch user | `xfce4-session-logout --switch-user`, or `dm-tool switch-to-greeter` |
| Autostart programs | `~/.config/autostart/*.desktop` |
| Session errors | `~/.xsession-errors` |
| Auto-login | `module_desktops auto de=xfce` (SKILL.md) |

## Reset safely

1. Back up: `tar czf ~/xfce-config-$(date +%F).tgz -C ~ .config/xfce4`
2. Reset one channel while the session runs: `xfconf-query -c <channel> -p / -r -R`.
3. A full reset: log out. From SSH or a text console, move `~/.config/xfce4` away. Log in again.
   Xfce then uses the system defaults. If `/etc/skel/.config/xfce4/` exists, it holds the defaults for new users: copy files from there if the user wants them.

## Sources

- Xfce documentation: https://docs.xfce.org
- xfconf-query: https://docs.xfce.org/xfce/xfconf/xfconf-query
- Arch wiki: https://wiki.archlinux.org/title/Xfce
- Armbian Xfce defaults: https://github.com/armbian/configng/blob/main/tools/modules/desktops/postinst/xfce.sh
