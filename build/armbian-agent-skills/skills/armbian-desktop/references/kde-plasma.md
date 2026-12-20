# KDE Plasma on Armbian

Versions: Debian trixie Plasma 6.3, Ubuntu resolute Plasma 6.6, Ubuntu noble Plasma 5.27.

| Item | Value |
|---|---|
| armbian-config name | `kde-plasma` |
| Display manager | sddm (`sddm.service`), configuration in `/etc/sddm.conf.d/` |
| Session | Plasma 6: Wayland (`plasma.desktop`), X11 as `plasmax11.desktop`. Plasma 5 (noble): `plasma.desktop` is X11, `plasmawayland.desktop` is Wayland. |
| Settings | INI files in `~/.config/` (`kdeglobals`, `kwinrc`, `kcminputrc`, `kxkbrc`, `powerdevilrc`, `kscreenlockerrc`, `plasma-org.kde.plasma.desktop-appletsrc`) |
| System defaults | `/etc/xdg/` (Armbian writes `kscreenlockerrc`, `kcm-about-distrorc`, `ksplashrc` there) |
| Tools | Plasma 6: `kreadconfig6`, `kwriteconfig6`, `qdbus6`. Plasma 5: `kreadconfig5`, `kwriteconfig5`, `qdbus`. All: `kscreen-doctor`, `plasma-apply-*`. |
| GUI | `systemsettings`, one page: `kcmshell6 <kcm>` |

Run all commands as the desktop user, never with `sudo`. On Plasma 5 use the `5` names of the tools.

## Read, change, apply

```
kreadconfig6 --file kdeglobals --group General --key ColorScheme
kwriteconfig6 --file kwinrc --group NightColor --key Active --type bool true
kwriteconfig6 --file <file> --group <group> --key <key> --delete      # back to the default
```

- Read the old value first and keep it.
- Nested groups: repeat `--group`, for example `--group Containments --group 1`.
- `--notify` (Plasma 6 only) tells running programs about the change. Not all programs listen.
- Apply KWin settings: `qdbus6 org.kde.KWin /KWin reconfigure`.
- Restart the panel and desktop shell: `systemctl --user restart plasma-plasmashell` (Plasma 6).
- Some changes need a new login. Tell the user.
- Prefer a `plasma-apply-*` tool when one exists. It applies the change at once.

## Common tasks

| Task | Command |
|---|---|
| Dark mode, colour scheme | `plasma-apply-colorscheme BreezeDark` (list: `plasma-apply-colorscheme --list-schemes`) |
| Global theme | `plasma-apply-lookandfeel -a org.kde.breezedark.desktop` (list: `plasma-apply-lookandfeel --list`). This can change the panel layout. Ask first. |
| Accent colour (Plasma 6) | `plasma-apply-colorscheme --accent-color '#f26522' BreezeDark` (SVG colour names or hex) |
| Plasma style | `plasma-apply-desktoptheme breeze-dark` (list: `--list-themes`) |
| Wallpaper | `plasma-apply-wallpaperimage /usr/share/backgrounds/armbian/<file>`; fill (Plasma 6 only): `-f preserveAspectCrop` |
| Cursor | `plasma-apply-cursortheme <name> --size 24` (list: `--list-themes`); stored in `kcminputrc` group `Mouse` |
| Icons | `kwriteconfig6 --file kdeglobals --group Icons --key Theme breeze-dark`, then log out and in |
| Fonts | `kdeglobals` group `General`, keys `font`, `fixed`, `menuFont`, `toolBarFont`, `smallestReadableFont`; or System Settings > Fonts |
| Displays, scale, rotation | `kscreen-doctor`, see `displays.md` |
| Keyboard layouts | see "Keyboard layout" below |
| Touchpad, mouse | System Settings > Touchpad, Mouse. Values are per device in `kcminputrc`. |
| Night light | `kwinrc` group `NightColor`: `Active` (bool), `Mode` (`Automatic`, `Location`, `Times`, `Constant`), `NightTemperature`, `DayTemperature`, `EveningBeginFixed`, `MorningBeginFixed`. Then `qdbus6 org.kde.KWin /KWin reconfigure`. |
| Screen lock | `kscreenlockerrc` group `Daemon`: `Autolock` (bool), `Timeout` (minutes) |
| Blank, suspend after idle | see "Power" below |
| Panel, widgets | right-click the panel > Edit Mode. The layout file: `~/.config/plasma-org.kde.plasma.desktop-appletsrc`. Restart the shell after a change to the file. |
| Notifications, Do Not Disturb | System Settings > Notifications, or the bell in the system tray |
| Virtual keyboard | System Settings > Keyboard > Virtual Keyboard (package `maliit-keyboard`) |

## Keyboard layout

`~/.config/kxkbrc`, group `Layout`:

```
kreadconfig6 --file kxkbrc --group Layout --key LayoutList
kwriteconfig6 --file kxkbrc --group Layout --key Use --type bool true
kwriteconfig6 --file kxkbrc --group Layout --key LayoutList us,de
kwriteconfig6 --file kxkbrc --group Layout --key VariantList ,
kwriteconfig6 --file kxkbrc --group Layout --key Options grp:alt_shift_toggle
kwriteconfig6 --file kxkbrc --group Layout --key ResetOldOptions --type bool true
dbus-send --session --type=signal /Layouts org.kde.keyboard.reloadConfig
```

If the layout does not change, log out and in. System Settings > Keyboard > Layouts does the same.

## Power

Plasma 6 stores power settings in `~/.config/powerdevilrc`, in groups per power state:
`[AC][Display]`, `[AC][SuspendAndShutdown]`, and the same for `Battery` and `LowBattery`.

```
kreadconfig6 --file powerdevilrc --group AC --group Display --key TurnOffDisplayIdleTimeoutSec
kwriteconfig6 --file powerdevilrc --group AC --group Display --key TurnOffDisplayIdleTimeoutSec 600
kwriteconfig6 --file powerdevilrc --group AC --group SuspendAndShutdown --key AutoSuspendIdleTimeoutSec 1800
```

- Keys: `TurnOffDisplayIdleTimeoutSec`, `DimDisplayIdleTimeoutSec`, `AutoSuspendIdleTimeoutSec`, `AutoSuspendAction`, `PowerButtonAction`.
- The file only holds values that differ from the default. An empty result means "default".
- Action keys (`AutoSuspendAction`, `PowerButtonAction`) take numbers. Set them in System Settings > Power Management, then read the number with `kreadconfig6`.
- Apply: `systemctl --user restart plasma-powerdevil`.
- Plasma 5 (noble) uses `~/.config/powermanagementprofilesrc` with other keys. Use System Settings there.

## Session

| Task | Command |
|---|---|
| Lock | `loginctl lock-session <ID>` |
| Log out (ask first) | `qdbus6 org.kde.Shutdown /Shutdown logout` (Plasma 6). Show the methods: `qdbus6 org.kde.Shutdown /Shutdown`. |
| Restart the shell | `systemctl --user restart plasma-plasmashell` |
| Plasma user units | `systemctl --user list-units 'plasma-*'` |
| Auto-login | `module_desktops auto de=kde-plasma` (SKILL.md). The SDDM session is `plasma`. |

## Armbian defaults

- Wallpaper: `/usr/share/backgrounds/armbian/armbian03-Dre0x-Minum-dark-3840x2160.jpg`, set by a Plasma update script in `/usr/share/plasma/shells/org.kde.plasma.desktop/contents/updates/armbian-branding.js`.
- Lock screen wallpaper: `/etc/xdg/kscreenlockerrc`. Splash screen off: `/etc/xdg/ksplashrc`.
- SDDM theme background: `/usr/share/sddm/themes/breeze/theme.conf.user`.
- The KWallet PAM module is off in the common PAM files (`pam-auth-update`). The SDDM login still unlocks the wallet.

## Reset safely

1. Back up (only the files that exist; a read error fails the command):
   `(cd ~ && ls -d .config/kdeglobals .config/kwinrc .config/kcminputrc .config/kxkbrc .config/plasma-org.kde.plasma.desktop-appletsrc .config/plasmashellrc .config/powerdevilrc .config/kscreenlockerrc 2>/dev/null | tar czf ~/kde-config-$(date +%F).tgz -T -)`
2. Reset one key: `kwriteconfig6 --file <file> --group <group> --key <key> --delete`.
3. Reset the panel layout (ask first, it removes custom widgets): `plasma-apply-lookandfeel -a org.kde.breeze.desktop --resetLayout`.
4. A full reset: log out first. Move the files away from a text console or SSH, then log in. Do not delete them while Plasma runs.

## Sources

- KDE UserBase: https://userbase.kde.org
- KDE documentation: https://docs.kde.org
- Plasma scripting (panel layout): https://develop.kde.org/docs/plasma/scripting/
- Arch wiki: https://wiki.archlinux.org/title/KDE
- Armbian KDE defaults: https://github.com/armbian/configng/blob/main/tools/modules/desktops/postinst/kde-plasma.sh
