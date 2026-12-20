# COSMIC on Armbian

COSMIC packages come from the Pop!_OS archive, mirrored in the Armbian repository.

| Item | Value |
|---|---|
| armbian-config name | `cosmic` |
| Releases | Ubuntu noble and resolute |
| Display manager | cosmic-greeter on greetd (unit `cosmic-greeter.service`, configuration `/etc/greetd/cosmic-greeter.toml`) |
| Session | Wayland (`start-cosmic`). X11 apps run in XWayland. |
| User settings | `~/.config/cosmic/<component>/v<N>/<key>`, one file per key |
| System defaults | `/usr/share/cosmic/<component>/v<N>/<key>` |
| Armbian defaults | copied to `/etc/skel/.config/cosmic/` (orange accent, Armbian wallpaper, dock) |
| Tools | `cosmic-randr`, `cosmic-settings` (GUI) |

Run all commands as the desktop user, never with `sudo`.

## How settings work

- Each key is a small file in RON format (Rust Object Notation). Example: `true`, `Some(900000)`, a list or a record.
- COSMIC watches the files. A valid change applies at once. No restart is needed.
- A key without a user file uses the system default in `/usr/share/cosmic/`. To change it, copy the default file first:

```
c=com.system76.CosmicComp; v=v1; k=input_touchpad
mkdir -p ~/.config/cosmic/$c/$v
[ -f ~/.config/cosmic/$c/$v/$k ] || cp /usr/share/cosmic/$c/$v/$k ~/.config/cosmic/$c/$v/$k
```

- Some keys have no default file. COSMIC then uses a value in the program. Create the file with the full value.
- A syntax error makes COSMIC ignore the file. Keep a copy of the old file. Check the log: `journalctl --user -b | grep -i cosmic`.
- List what the user changed: `find ~/.config/cosmic -type f | sort`.
- Settings versions change between COSMIC releases (for example `CosmicTheme.Dark` has `v1` and `v2`). Use the highest version folder that exists in `/usr/share/cosmic/<component>/`.

## Common tasks

| Task | Key file in `~/.config/cosmic/` | Value |
|---|---|---|
| Dark mode | `com.system76.CosmicTheme.Mode/v1/is_dark` | `true` or `false` |
| Automatic light and dark | `com.system76.CosmicTheme.Mode/v1/auto_switch` | `true` or `false` |
| Accent colour | `com.system76.CosmicTheme.Dark.Builder/v2/accent` and `com.system76.CosmicTheme.Light.Builder/v2/accent` | `Some((red: 0.949, green: 0.396, blue: 0.133))` (0 to 1 each). The Builder files are inputs. COSMIC Settings builds the theme files (`CosmicTheme.Dark/v2/*`) from them. If the colour does not change, select the accent once in COSMIC Settings. |
| Wallpaper | `com.system76.CosmicBackground/v1/all` | record with `source: Path("/usr/share/backgrounds/armbian/<file>")`, `scaling_mode: Zoom` |
| Keyboard layout | `com.system76.CosmicComp/v1/xkb_config` | `(rules: "", model: "pc105", layout: "us,de", variant: ",", options: Some("grp:alt_shift_toggle"), repeat_delay: 600, repeat_rate: 25)` |
| Touchpad | `com.system76.CosmicComp/v1/input_touchpad` | record: `state`, `click_method`, `scroll_config` (`natural_scroll: Some(true)`), `tap_config` |
| Autotile windows | `com.system76.CosmicComp/v1/autotile` | `true` or `false` |
| Screen off after idle | `com.system76.CosmicIdle/v1/screen_off_time` | `Some(900000)` (ms), `None` = never |
| Suspend after idle | `com.system76.CosmicIdle/v1/suspend_on_ac_time`, `suspend_on_battery_time` | `Some(1800000)` (ms), `None` = never |
| Dock favourites | `com.system76.CosmicAppList/v1/favorites` | list of app IDs, for example `["com.system76.CosmicFiles", "com.system76.CosmicTerm"]` |
| Panel and dock | `com.system76.CosmicPanel.Panel/v1/*`, `com.system76.CosmicPanel.Dock/v1/*` | for example `autohide`, `size`, `opacity`, `anchor` |

Give all fields of the `xkb_config` record. `repeat_delay` (600) and `repeat_rate` (25) can be left out. If the file exists, change only the fields you need.

Armbian wallpaper default (`/etc/skel/.config/cosmic/com.system76.CosmicBackground/v1/all`):

```
(
    output: "all",
    source: Path("/usr/share/backgrounds/armbian/armbian03-Dre0x-Minum-dark-3840x2160.jpg"),
    filter_by_theme: false,
    rotation_frequency: 3600,
    transition_duration: 500,
    filter_method: Lanczos,
    scaling_mode: Zoom,
    sampling_method: Alphanumeric,
)
```

## Displays

Use `cosmic-randr`. Details in `displays.md`. COSMIC saves the layout in `~/.local/state/cosmic-comp/outputs.ron`.

## Not covered by files here

Night light, notifications and fonts: use COSMIC Settings (`cosmic-settings`). Check the key names in
`/usr/share/cosmic/` before you write a file. Do not guess a key name.

## Session

- Lock: `loginctl lock-session <ID>`.
- Log out (ask first): the power menu in the panel, or `loginctl terminate-session <ID>` (no save).
- Auto-login: `module_desktops auto de=cosmic` (SKILL.md).

## Reset safely

1. Back up: `tar czf ~/cosmic-config-$(date +%F).tgz -C ~ .config/cosmic`
2. Remove one key file to return it to the default: `rm ~/.config/cosmic/<component>/v<N>/<key>`.
3. Armbian defaults are in `/etc/skel/.config/cosmic/`. Copy a file from there to get the Armbian value back.
4. Do not remove the whole `~/.config/cosmic` while the session runs. Log out first.

## Sources

- COSMIC project: https://github.com/pop-os/cosmic-epoch
- Arch wiki: https://wiki.archlinux.org/title/COSMIC
- Armbian COSMIC defaults: https://github.com/armbian/configng/blob/main/tools/modules/desktops/postinst/cosmic.sh
