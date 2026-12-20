# Appearance: dark mode, theme, accent colour, wallpaper, icons, cursor, fonts

Run as the desktop user, never with `sudo`. Save the old value before a change.
The per-desktop references have the full key lists.

## Dark mode

| Desktop | Command |
|---|---|
| GNOME | `gsettings set org.gnome.desktop.interface color-scheme prefer-dark` (back: `default`) |
| KDE Plasma | `plasma-apply-colorscheme BreezeDark` (back: `BreezeLight`); full global theme: `plasma-apply-lookandfeel -a org.kde.breezedark.desktop` |
| Xfce | `xfconf-query -c xsettings -p /Net/ThemeName -s <dark theme>`; list themes: `ls /usr/share/themes ~/.themes` |
| Cinnamon | `gsettings set org.cinnamon.desktop.interface gtk-theme <dark theme>` and `gsettings set org.cinnamon.theme name <dark theme>` |
| COSMIC | `echo true > ~/.config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark` (light: `false`) |
| Hyprland | the theme menu of the Armbian Hyprland session (Super+Space). See `hyprland.md`. |

GTK 4 and libadwaita apps follow `org.gnome.desktop.interface color-scheme` on all desktops that run the GNOME portal or `xdg-desktop-portal-gtk`.
If one app stays light on a non-GNOME desktop, set that key too.

## Accent colour

| Desktop | Command |
|---|---|
| GNOME 47 and later | `gsettings set org.gnome.desktop.interface accent-color orange` (`blue teal green yellow orange red pink purple slate`; GNOME 50 also `brown`) |
| KDE Plasma 6 | `plasma-apply-colorscheme --accent-color '#f26522' BreezeDark` (SVG colour names or hex) |
| COSMIC | `~/.config/cosmic/com.system76.CosmicTheme.Dark.Builder/v2/accent` (and `Light.Builder`). See `cosmic.md`. |
| Xfce, Cinnamon | part of the GTK theme. No separate key. |

Armbian sets an orange accent on COSMIC. GNOME keeps the GNOME default.

## Wallpaper

Armbian wallpapers: `/usr/share/backgrounds/armbian/`. Blurred login backgrounds: `/usr/share/backgrounds/armbian-lightdm/`.

| Desktop | Command |
|---|---|
| GNOME | `gsettings set org.gnome.desktop.background picture-uri 'file:///path/img.jpg'` and `picture-uri-dark` |
| KDE Plasma | `plasma-apply-wallpaperimage /path/img.jpg` |
| Xfce | `xfconf-query -c xfce4-desktop -l | grep last-image`, then set each listed property. See `xfce.md`. |
| Cinnamon | `gsettings set org.cinnamon.desktop.background picture-uri 'file:///path/img.jpg'` |
| COSMIC | `~/.config/cosmic/com.system76.CosmicBackground/v1/all`. See `cosmic.md`. |
| Hyprland | the background menu of the Armbian Hyprland session, or the theme `backgrounds` folder. See `hyprland.md`. |

## Icons and cursor

| Desktop | Icons | Cursor |
|---|---|---|
| GNOME | `org.gnome.desktop.interface icon-theme` | `cursor-theme`, `cursor-size` |
| KDE Plasma | System Settings > Icons (`kdeglobals`, group `Icons`, key `Theme`) | `plasma-apply-cursortheme <name> --size 24` |
| Xfce | `xfconf-query -c xsettings -p /Net/IconThemeName -s <name>` | `/Gtk/CursorThemeName`, `/Gtk/CursorThemeSize` |
| Cinnamon | `org.cinnamon.desktop.interface icon-theme` | `cursor-theme`, `cursor-size` |
| Hyprland | GTK apps: `org.gnome.desktop.interface icon-theme` | `hyprctl setcursor <theme> <size>` (until reload) |

Installed themes: `ls /usr/share/icons ~/.local/share/icons ~/.icons`. A cursor theme has a `cursors` subfolder.
Armbian sets the `Numix` icon theme on GNOME and Cinnamon.

## Fonts and text size

| Desktop | Interface font | Text scale |
|---|---|---|
| GNOME | `org.gnome.desktop.interface font-name 'Adwaita Sans 11'` | `text-scaling-factor 1.25` |
| KDE Plasma | System Settings > Fonts (`kdeglobals`, group `General`, key `font`) | System Settings > Display scale, or font DPI |
| Xfce | `xfconf-query -c xsettings -p /Gtk/FontName -s 'Sans 11'` | `/Xft/DPI` (96 = 100 %) |
| Cinnamon | `org.cinnamon.desktop.interface font-name` | `org.cinnamon.desktop.interface text-scaling-factor` |
| Hyprland | GTK apps: `org.gnome.desktop.interface font-name` | monitor `scale` in `monitors.lua` |

- Installed fonts: `fc-list : family | sort -u`.
- Install a font for one user: copy it to `~/.local/share/fonts/`, then run `fc-cache -f`.
- System fonts come from packages, for example `fonts-noto-core`, `fonts-noto-cjk`. Ask before you install them.

## Sources

- GNOME: https://help.gnome.org
- KDE: https://userbase.kde.org
- Xfce xfconf: https://docs.xfce.org/xfce/xfconf/start
- Arch wiki, GTK and Qt themes: https://wiki.archlinux.org/title/Uniform_look_for_Qt_and_GTK_applications
