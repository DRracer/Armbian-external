# Displays: resolution, refresh rate, scaling, rotation, several monitors

Run as the desktop user, never with `sudo`. Over SSH, import the session variables
first (SKILL.md, Step 2). Wayland tools need `WAYLAND_DISPLAY`. X11 tools need `DISPLAY` and `XAUTHORITY`.

## Which tool

| Desktop | Session | Tool | Saved where |
|---|---|---|---|
| GNOME 48 and later | Wayland | `gdctl` | `~/.config/monitors.xml` (with `--persistent`) |
| GNOME 46 (noble) | Wayland | Settings > Displays (no CLI in the archive) | `~/.config/monitors.xml` |
| KDE Plasma, Plasma Mobile | Wayland or X11 | `kscreen-doctor` | KScreen saves it by itself |
| Xfce | X11 | `xrandr`, then `xfce4-display-settings` to save | xfconf channel `displays` |
| Cinnamon | X11 | `xrandr`, or Settings > Display to save | `~/.config/cinnamon-monitors.xml` |
| COSMIC | Wayland | `cosmic-randr` | `~/.local/state/cosmic-comp/outputs.ron` |
| Hyprland | Wayland | `hyprctl monitors`, `~/.config/hypr/monitors.lua` | the Lua file |

Connector names (for example `HDMI-A-1`, `DSI-1`, `eDP-1`) come from the kernel. See them without a session:

```
for s in /sys/class/drm/card*-*/status; do echo "$s: $(cat $s)"; done
```

## Safety

- A wrong mode can leave the screen black. Test first where the tool can (`gdctl set --verify`, `cosmic-randr ... --test`, `xrandr --dryrun`).
- Change one monitor at a time. Tell the user how to undo it.
- On a board with one screen, do not disable the only output.
- Over SSH you can undo a change. Keep the old values from the read command.

## GNOME: gdctl

```
gdctl show                 # monitors, current mode, scale, transform, primary
gdctl show --modes         # all modes
gdctl show --verbose
```

`gdctl set` describes the full layout. Each logical monitor starts with `--logical-monitor`.
The monitor options follow `--monitor <connector>`.

```
# test only
gdctl set --verify --logical-monitor --primary --scale 1 --monitor HDMI-1 --mode 1920x1080@60.000
# apply and keep after logout
gdctl set --persistent --logical-monitor --primary --scale 1.5 --monitor eDP-1 \
          --logical-monitor --right-of eDP-1 --monitor HDMI-1 --mode 1920x1080@60.000
```

- `--mode` takes a value from `gdctl show --modes`, with the refresh rate as shown.
- `--transform`: `normal`, `90`, `180`, `270`, `flipped`, `flipped-90`, `flipped-180`, `flipped-270`.
- Position: `--right-of`, `--left-of`, `--above`, `--below`, or `--x` and `--y`.
- Mirror: put two `--monitor` options in one `--logical-monitor`.
- Fractional scale values: allowed values depend on the mode. Use one from Settings > Displays if `gdctl` refuses.
- Brightness of a built-in panel (GNOME 50): `gdctl prefs --monitor <connector> --backlight <value>`. Check `gdctl prefs --help` first.

## KDE Plasma: kscreen-doctor

```
kscreen-doctor -o          # outputs, modes, geometry, scale
kscreen-doctor -j          # JSON
kscreen-doctor output.HDMI-A-1.mode.1920x1080@60
kscreen-doctor output.HDMI-A-1.scale.1.5             # fractional scale on Wayland only
kscreen-doctor output.HDMI-A-1.rotation.left         # none, left, right, inverted
kscreen-doctor output.HDMI-A-1.position.1920,0 output.eDP-1.position.0,0
kscreen-doctor output.HDMI-A-1.disable output.eDP-1.enable
kscreen-doctor --dpms off                            # screens off (Wayland only)
```

Put all settings in one call. kscreen-doctor applies them together.
Primary monitor and mirroring: check `kscreen-doctor --help` on the machine first. The options differ between Plasma 5 and 6.

## Xfce and Cinnamon (X11): xrandr

```
xrandr --query
xrandr --output HDMI-1 --mode 1920x1080 --rate 60
xrandr --output HDMI-1 --rotate left            # normal, inverted, left, right
xrandr --output HDMI-1 --primary
xrandr --output HDMI-1 --right-of eDP-1
xrandr --output HDMI-1 --same-as eDP-1          # mirror
xrandr --output HDMI-1 --off
xrandr --output HDMI-1 --auto                   # preferred mode
xrandr --dryrun --output HDMI-1 --mode 1280x720 # test only
```

- `xrandr` changes last until logout. To keep them, save in the desktop dialog:
  `xfce4-display-settings` (Xfce) or Settings > Display (Cinnamon).
- Xfce stores the layout in the xfconf channel `displays`: `xfconf-query -c displays -l -v`.
- Scaling on X11: Xfce uses `xfconf-query -c xsettings -p /Gdk/WindowScalingFactor -s 2` (integer)
  or the DPI (`/Xft/DPI`). Cinnamon uses `org.cinnamon.desktop.interface scaling-factor` (0 = auto).
- A mode the monitor does not list: add it with `xrandr --newmode` and `--addmode`. Use the values that `cvt` prints (package `xcvt`).

## COSMIC: cosmic-randr

```
cosmic-randr list
cosmic-randr list --kdl
cosmic-randr mode --test HDMI-A-1 1920 1080 --refresh 60
cosmic-randr mode HDMI-A-1 1920 1080 --refresh 60 --scale 1.25 --transform rotate90
cosmic-randr position HDMI-A-1 1920 0
cosmic-randr mirror HDMI-A-1 eDP-1          # HDMI-A-1 shows eDP-1
cosmic-randr enable HDMI-A-1
cosmic-randr disable HDMI-A-1
cosmic-randr xwayland --primary eDP-1      # primary monitor for X11 apps
```

`--transform`: `normal`, `rotate90`, `rotate180`, `rotate270`, `flipped`, `flipped90`, `flipped180`, `flipped270`.
`--adaptive-sync`: `true`, `automatic`, `false`.

## Hyprland

```
hyprctl monitors          # active outputs
hyprctl monitors all      # also inactive outputs, with modes
```

The Armbian Hyprland session uses the Lua configuration. Edit `~/.config/hypr/monitors.lua`:

```
hl.monitor({ output = "HDMI-A-1", mode = "1920x1080@60", position = "0x0", scale = 1 })
hl.monitor({ output = "DP-2", mode = "preferred", position = "auto", scale = 1, transform = 1 })
```

- `transform`: 0 normal, 1 = 90°, 2 = 180°, 3 = 270°.
- `output = ""` is the rule for all other monitors.
- Apply: `hyprctl reload`. Check: `hyprctl configerrors` prints nothing when the file is good.
- The monitor panel in the top bar saves a choice per monitor. That choice wins over this file.
- More options (mirror, bit depth): https://wiki.hypr.land

## Wayland and X11 differences

| Item | Wayland | X11 |
|---|---|---|
| Fractional scale | Per monitor (GNOME, Plasma, COSMIC, Hyprland) | Integer scale plus font DPI |
| Tool | Desktop specific | `xrandr` for all desktops |
| Programs that change the mode for all | Not possible: the compositor owns the displays | `xrandr` |
| `xrandr` on Wayland | Shows XWayland only. It changes nothing. | Works |

## Board notes

- Many boards have one HDMI output and fixed panel modes. `gdctl show --modes`, `kscreen-doctor -o` or `xrandr` lists only what the driver offers.
- No picture or wrong modes at all: check the kernel. `journalctl -b -k | grep -iE 'drm|hdmi|edid'`.
- EDID of a monitor: `/sys/class/drm/card*-<connector>/edid` (binary). `edid-decode` reads it, if installed.
- Rotation of the boot console and a DSI panel is set in the device tree or kernel command line, not in the desktop.
  See the board forum (sources in SKILL.md).

## Sources

- gdctl: `gdctl --help`, `gdctl set --help`
- KScreen: `kscreen-doctor --help`
- xrandr: `man xrandr`, https://wiki.archlinux.org/title/Xrandr
- HiDPI on all desktops: https://wiki.archlinux.org/title/HiDPI
- Hyprland monitors: https://wiki.hypr.land
