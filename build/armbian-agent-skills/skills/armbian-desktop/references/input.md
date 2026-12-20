# Input: keyboard layout, touchpad, mouse, on-screen keyboard

Two levels exist:

- System level (root): the console, the login screen and the default for new sessions.
- Desktop level (user): the layouts and devices of one user's session. Never use `sudo` here.

## Keyboard layout: system level

```
localectl status
cat /etc/default/keyboard
localectl list-x11-keymap-layouts
localectl list-x11-keymap-variants <layout>
localectl list-x11-keymap-options | grep grp:
```

Set the layout for the console, the login screen and X11 defaults (needs root):

```
sudo localectl set-x11-keymap <layout> [<model> [<variant> [<options>]]]
# example: two layouts, Alt+Shift switches
sudo localectl set-x11-keymap us,de pc105 "" grp:alt_shift_toggle
```

- Debian and Ubuntu keep the values in `/etc/default/keyboard` (`XKBLAYOUT`, `XKBVARIANT`, `XKBOPTIONS`, `XKBMODEL`). See `man 5 keyboard`.
- Apply to the text console now: `sudo setupcon`. Interactive tool for the user: `sudo dpkg-reconfigure keyboard-configuration`.
- GDM, SDDM, LightDM and the Armbian Hyprland session read this file for the login screen.
- The desktop of a user can override it (next part).

## Keyboard layout: desktop level

| Desktop | Read | Set |
|---|---|---|
| GNOME | `gsettings get org.gnome.desktop.input-sources sources` | `gsettings set org.gnome.desktop.input-sources sources "[('xkb', 'us'), ('xkb', 'de')]"`; switch keys: `xkb-options "['grp:alt_shift_toggle']"` |
| Cinnamon | `gsettings get org.gnome.libgnomekbd.keyboard layouts` | `gsettings set org.gnome.libgnomekbd.keyboard layouts "['us', 'de']"`. See `cinnamon.md`. |
| KDE Plasma | `kreadconfig6 --file kxkbrc --group Layout --key LayoutList` | System Settings > Keyboard > Layouts. See `kde-plasma.md`. |
| Xfce | `xfconf-query -c keyboard-layout -l -v` | see `xfce.md` |
| COSMIC | `cat ~/.config/cosmic/com.system76.CosmicComp/v1/xkb_config` | see `cosmic.md` |
| Hyprland | `hyprctl devices` | `kb_layout` in `~/.config/hypr/input.lua`, see `hyprland.md`; switch now: `hyprctl switchxkblayout <keyboard> next` |
| X11 (temporary, any) | `setxkbmap -query` | `setxkbmap -layout us,de -option grp:alt_shift_toggle` (lost at logout) |

GNOME input source types: `xkb` for keyboard layouts, `ibus` for input methods (Chinese, Japanese, Korean).

## Touchpad and mouse

All desktops use libinput. List the devices first.

```
cat /proc/bus/input/devices | grep -E '^N:|^H:'
sudo libinput list-devices      # package libinput-tools
```

| Desktop | Touchpad settings |
|---|---|
| GNOME | `org.gnome.desktop.peripherals.touchpad`: `tap-to-click`, `natural-scroll`, `speed`, `click-method`, `disable-while-typing`, `send-events` |
| Cinnamon | `org.cinnamon.desktop.peripherals.touchpad`: `tap-to-click`, `natural-scroll`, `speed`, `click-method`, `disable-while-typing`, `send-events` |
| KDE Plasma | System Settings > Touchpad. Values are stored per device in `~/.config/kcminputrc`. |
| Xfce | `xfconf-query -c pointers -l -v` (per device), or `xfce4-mouse-settings` |
| COSMIC | `~/.config/cosmic/com.system76.CosmicComp/v1/input_touchpad` |
| Hyprland | `touchpad = { ... }` in `~/.config/hypr/input.lua` |
| X11 (temporary) | `xinput list`, `xinput list-props <id>`, `xinput set-prop <id> "libinput Tapping Enabled" 1` |

Mouse: GNOME `org.gnome.desktop.peripherals.mouse` (`speed`, `left-handed`, `natural-scroll`, `accel-profile`).
Cinnamon `org.cinnamon.desktop.peripherals.mouse`, same keys.

Armbian GNOME defaults: tap to click on, `click-method` `areas` (bottom right corner is right click).
Armbian Cinnamon defaults: two-finger scrolling, disable while typing.

## On-screen keyboard

| Desktop | On-screen keyboard |
|---|---|
| GNOME | built in: `gsettings set org.gnome.desktop.a11y.applications screen-keyboard-enabled true` |
| Cinnamon | built in: `gsettings set org.cinnamon.desktop.a11y.applications screen-keyboard-enabled true` |
| KDE Plasma, Plasma Mobile | package `maliit-keyboard` (trixie, noble, resolute; check forky with `apt-cache policy maliit-keyboard`); select it in System Settings > Keyboard > Virtual Keyboard |
| Xfce | package `onboard` (X11) |
| COSMIC | package `cosmic-osk` (COSMIC archive) |
| Hyprland | no default. `squeekboard` (Debian) works with wlroots compositors. |

Install a package only after the user agrees. Use `apt` (root) for plain packages.

## Touchscreen

- The touchscreen must map to the correct monitor. GNOME and Plasma do this from the EDID. On X11: `xinput map-to-output <id> <output>`.
- Rotation of the panel and the touch input: see `displays.md`. A DSI panel can need a device tree overlay. See the `armbian` skill.

## Sources

- `man 5 keyboard`, `man localectl`, `man xkeyboard-config`
- https://wiki.debian.org/Keyboard
- https://wiki.archlinux.org/title/Libinput
