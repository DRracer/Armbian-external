# The Armbian Hyprland session

armbian-config installs Hyprland with the package `armbian-hyprland-shell`.
This package gives the complete session: Hyprland Lua configuration, a Quickshell bar and menus,
themes, helper commands, the SDDM greeter theme and first-run steps.
In this text, "the session" means the Armbian Hyprland session.

| Item | Value |
|---|---|
| armbian-config name | `hyprland` |
| Releases | Debian forky only (Hyprland 0.55 or later with Lua configuration, Quickshell) |
| Display manager | sddm, with the greeter theme of the session (`/etc/sddm.conf.d/zz-armbian-hyprland-shell.conf`) |
| Session | Wayland, started through `uwsm`. Login screen name: "Armbian (Hyprland uwsm)". |
| User configuration | `~/.config/hypr/*.lua` |
| Defaults | from the package (read-only). The user files load after them. |
| Tools | `hyprctl` (package `hyprland`), `uwsm`, `hyprsunset`, the helper commands of the session |

Run all commands as the desktop user, never with `sudo`.

## Find the parts of the session

```
dpkg -L armbian-hyprland-shell | grep '^/usr/bin/'                 # helper commands
dpkg -L armbian-hyprland-shell | grep '^/usr/bin/' | grep -E 'theme|bg|nightlight|idle|lock|menu'
dpkg -L armbian-hyprland-shell | grep -E '/themes/[^/]+$'          # installed themes
ls ~/.config/*/shell.json                                          # settings of the bar and shell
```

- Super+Space opens the menu. Super+K shows the key bindings.
- Prefer the menu and the helper commands for themes, backgrounds, night light and idle.
  They update all parts (Hyprland, bar, terminal, GTK, lock screen) together.
- Default theme: `armbian`.

## User configuration files

`~/.config/hypr/hyprland.lua` loads the defaults of the session, then these files:

| File | Use it for |
|---|---|
| `monitors.lua` | Monitors, scale, rotation (`hl.monitor({...})`), `GDK_SCALE` |
| `input.lua` | Keyboard layout, repeat rate, mouse, touchpad (`hl.config({ input = {...} })`) |
| `bindings.lua` | Own key bindings and changes of default bindings |
| `looknfeel.lua` | Gaps, borders, rounding, animations, layout |
| `autostart.lua` | Programs to start at login |
| `hyprsunset.conf` | Night light profiles |

The files hold commented examples. Uncomment and change them. Do not edit the files of the package.

After a change:

```
hyprctl reload
hyprctl configerrors      # must print nothing
```

Over SSH, `hyprctl` needs the instance. List it with `hyprctl instances`. Then use `hyprctl -i 0 <command>`,
or export `HYPRLAND_INSTANCE_SIGNATURE` (SKILL.md, Step 2).

## Common tasks

| Task | How |
|---|---|
| Show monitors | `hyprctl monitors all` |
| Resolution, scale, rotation | The monitor panel in the top bar, or `~/.config/hypr/monitors.lua` (see `displays.md`). A choice saved in the panel wins over the file for that monitor. |
| Keyboard layout | From `/etc/default/keyboard` by default. Own layouts: `kb_layout = "us,de"`, `kb_variant`, `kb_options` in `input.lua`. |
| Switch layout now | `hyprctl devices` (keyboard names), `hyprctl switchxkblayout <keyboard> next` |
| Touchpad | `touchpad = { natural_scroll = true, clickfinger_behavior = true, disable_while_typing = false }` inside `input` in `input.lua` |
| Mouse speed | `sensitivity = 0.35`, `accel_profile = "flat"` inside `input` |
| Num Lock at start | `numlock_by_default = true` inside `input`. Armbian default: off. |
| Gaps, borders, rounding | `general` and `decoration` in `looknfeel.lua` |
| Animations off (slow GPU) | `hl.config({ animations = { enabled = false } })` in `looknfeel.lua` |
| Theme, dark or light | the menu (Super+Space) or the helper command with `theme-set` in its name. Argument: the theme name. |
| Background | the menu, or the helper commands with `bg` in their names |
| Night light | the helper command with `nightlight` in its name, or profiles in `hyprsunset.conf` |
| Idle times | `idle.screensaver` and `idle.lock` (seconds) in the shell settings file `~/.config/*/shell.json` |
| Cursor | `hyprctl setcursor <theme> <size>` (until the next reload) |
| Notifications: dismiss all | `hyprctl dismissnotify` dismisses Hyprland messages. The bar has its own notification centre. |
| Window list | `hyprctl clients` (window class for rules) |
| Active key bindings | `hyprctl binds` |

## Session and power

- Lock: `loginctl lock-session <ID>`.
- Log out (ask first): `uwsm stop`. This stops Hyprland and its units cleanly.
- Logs: `journalctl --user -b`, `hyprctl rollinglog`.
- The first login of a new user runs setup steps. Problems show in a log file in `~/.local/state/`: `ls ~/.local/state/*/first-run.log`.

## Reset safely

1. Back up: `tar czf ~/hypr-config-$(date +%F).tgz -C ~ .config/hypr`
2. Restore one file from the package skeleton: `cp /etc/skel/.config/hypr/<file>.lua ~/.config/hypr/`
3. `hyprctl reload`, then `hyprctl configerrors`.

The menu has reset entries under Update > Config. Use them when the user wants a full reset.

## Sources

- Hyprland wiki (Lua configuration, variables, monitors): https://wiki.hypr.land
- Armbian package source: https://github.com/armbian/external/tree/main/build/armbian-hyprland-shell
- Arch wiki: https://wiki.archlinux.org/title/Hyprland
