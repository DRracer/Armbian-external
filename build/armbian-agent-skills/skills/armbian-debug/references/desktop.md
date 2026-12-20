# Desktop problems

Read this for a black screen, a login loop, a desktop that does not start, slow
graphics, or Wayland and X11 problems.

Desktop settings belong to the desktop user. Never run desktop setting tools
(`gsettings`, `dconf`, `kwriteconfig*`, `xfconf-query`) with `sudo`.
Ask the user before you stop the display manager: it closes the open desktop session.

## 1. Facts

Run these over SSH or on a text console (Ctrl-Alt-F3):

```
systemctl status display-manager --no-pager
cat /etc/X11/default-display-manager 2>/dev/null
journalctl -b -u display-manager --no-pager | tail -n 50
loginctl list-sessions
ls -la /dev/dri/
lsmod | grep -E 'panfrost|panthor|lima|etnaviv|msm|i915|xe|amdgpu|radeon|nouveau|nvidia|rockchipdrm|sun4i_drm|meson_drm|v3d|vc4'
{ dmesg 2>/dev/null || sudo -n dmesg; } | grep -iE 'drm|hdmi|edid|panfrost|panthor|gpu' | tail -n 30
df -h /home /tmp
```

Details of one session, with `<id>` from the list: `loginctl show-session <id> -p Type -p Desktop -p State`.

As the desktop user:

```
echo $XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP
journalctl --user -b --no-pager | tail -n 80
tail -n 50 ~/.xsession-errors 2>/dev/null
ls -la ~ | head; ls -la ~/.Xauthority 2>/dev/null
```

X11 logs: `~/.local/share/xorg/Xorg.0.log` or `/var/log/Xorg.0.log`.

## 2. Display managers in Armbian desktops

| Display manager | Desktops (examples) | Logs |
|---|---|---|
| `gdm3` | GNOME | `journalctl -b -u gdm` or `-u gdm3` |
| `lightdm` | XFCE, Cinnamon, MATE, Budgie, i3 | `/var/log/lightdm/` |
| `sddm` | KDE Plasma, LXQt, the Armbian Hyprland session | `journalctl -b -u sddm` |
| `cosmic-greeter` | COSMIC | `journalctl -b -u cosmic-greeter` |

The desktop list and its display manager come from
`/usr/share/armbian-config/desktops/yaml/<desktop>.yaml` (key `display_manager`).

## 3. Causes and fixes

| Symptom | Likely cause | What to do |
|---|---|---|
| Black screen, board is reachable over SSH | Display output, EDID, GPU driver, display manager failed | Facts above. Try another monitor or cable. Try 1080p instead of 4K. |
| No signal before the login screen too | Kernel has no display driver for this board, wrong device tree | Board notes in the armbian-boards skill. Other kernel branch. |
| Login loop: password accepted, back to login | Full disk, home owned by root, broken user config | `df -h`, `ls -ld ~` (owner must be the user), `~/.Xauthority` owner. |
| Desktop is very slow, high CPU in the compositor | Software rendering (`llvmpipe`) | Check the GPU driver (section 4). |
| Only one desktop broken, other users work | User config | Reset the user config (section 5). |
| Desktop crashed after an upgrade | Mixed package versions | `/usr/share/armbian-agent-skills/armbian-debug/references/packages.md`. |

Fix the owner of a home directory (ask first):

```
sudo chown -R <user>:<user> /home/<user>
```

## 4. GPU driver and Wayland or X11

- Rendering driver, as the desktop user: `glxinfo -B` (package `mesa-utils`).
  `llvmpipe` means software rendering: no GPU acceleration.
- Mali GPUs use `panfrost` (Midgard, Bifrost) or `panthor` (Valhall, RK3588) on mainline
  kernels, and `lima` on Utgard. Vendor kernels can use other drivers.
- On many boards, the `vendor` kernel has better video and GPU support. Read the kernel part of
  `/usr/share/armbian-agent-skills/armbian/SKILL.md` for a branch switch.
- Test X11 instead of Wayland: choose the X11 session at the login screen (gear icon).
  With GDM, `WaylandEnable=false` forces X11. The file is `/etc/gdm3/daemon.conf` on Debian and
  `/etc/gdm3/custom.conf` on Ubuntu. Back up the file first.

## 5. Reset desktop config of one user

Move the config aside. Do not delete it. Ask the user first. Run as the user,
after logout from the desktop:

| Desktop | Command |
|---|---|
| GNOME | `dconf dump / > ~/dconf-backup.ini && dconf reset -f /org/gnome/` |
| KDE Plasma | `mkdir -p ~/plasma-backup && mv ~/.config/plasma* ~/.config/kwin* ~/plasma-backup/` |
| XFCE | `mv ~/.config/xfce4 ~/.config/xfce4.bak` |
| Cinnamon | `dconf dump /org/cinnamon/ > ~/cinnamon-backup.ini && dconf reset -f /org/cinnamon/` |

Undo: GNOME `dconf load / < ~/dconf-backup.ini`, Cinnamon `dconf load /org/cinnamon/ < ~/cinnamon-backup.ini`.
KDE Plasma and XFCE: move the files back.

## 6. Start without the desktop

- Add `systemd.unit=multi-user.target` to the kernel command line. `e` in the GRUB menu changes one boot only.
  `extraargs=` in `/boot/armbianEnv.txt` stays until you remove it.
- Stop the desktop now (closes the session, ask first): `sudo systemctl stop display-manager`.
- Change or reinstall the desktop with armbian-config `module_desktops`.
  Read `/usr/share/armbian-agent-skills/armbian/SKILL.md`. For more desktop work, read
  `/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`.

## Sources

- Desktops in armbian-config: https://docs.armbian.com/config/desktops/
- Arch wiki, display and GPU topics: https://wiki.archlinux.org/title/Xorg, https://wiki.archlinux.org/title/Wayland
- GNOME help: https://help.gnome.org; KDE: https://userbase.kde.org
- Forum: https://forum.armbian.com (board sections)
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
