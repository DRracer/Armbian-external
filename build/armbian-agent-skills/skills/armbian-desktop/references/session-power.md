# Session and power: login, auto-login, lock, idle, suspend, logout, power profiles

Ask the user before logout, display manager restart, suspend, hibernate, reboot or power off.
These stop the running session, and an SSH agent can lose its connection.

## Login and display manager

| Desktop | Display manager | Unit | Main configuration |
|---|---|---|---|
| GNOME | gdm3 | `gdm.service` | `/etc/gdm3/daemon.conf` (Debian), `/etc/gdm3/custom.conf` (Ubuntu) |
| KDE Plasma, Plasma Mobile, Hyprland | sddm | `sddm.service` | `/etc/sddm.conf.d/*.conf` |
| Xfce, Cinnamon | lightdm with slick-greeter | `lightdm.service` | `/etc/lightdm/lightdm.conf.d/*.conf`, `/etc/lightdm/slick-greeter.conf` |
| COSMIC | cosmic-greeter on greetd | `cosmic-greeter.service` | `/etc/greetd/cosmic-greeter.toml` |

```
systemctl status display-manager --no-pager
systemctl show -p Id --value display-manager        # the real unit name
journalctl -b -u "$(systemctl show -p Id --value display-manager)" --no-pager | tail -50
loginctl list-sessions
loginctl session-status <ID>
```

Only one display manager can run. `module_desktops switch` sets the right one.
`module_desktops disable` and `enable` stop or start the display manager (boot to console, or back).

## Auto-login

Use armbian-config. It knows the file and the session name for each display manager.

```
sudo armbian-config --api module_desktops login de=<name>; echo $?    # 0 = auto-login on
sudo armbian-config --api module_desktops auto de=<name>              # on
sudo armbian-config --api module_desktops manual de=<name>            # off
```

- `auto` logs in the user from `SUDO_USER`, else the first user with UID 1000 or higher.
- `auto` and `manual` restart the display manager. The running session ends. Ask first.
- Files it writes: gdm3 `AutomaticLogin` in the gdm file above; sddm `/etc/sddm.conf.d/autologin.conf`;
  lightdm `/etc/lightdm/lightdm.conf.d/22-armbian-autologin.conf`;
  cosmic-greeter `/etc/greetd/armbian-autologin.toml` with a drop-in in `/etc/systemd/system/cosmic-greeter.service.d/`.
- With auto-login, the keyring is not unlocked by a password. Apps can ask for the keyring password once.

## Lock the screen

```
loginctl lock-session <ID>       # the session of the desktop, from loginctl list-sessions
loginctl lock-sessions           # all sessions
```

This works for GNOME, KDE Plasma, Cinnamon, COSMIC and the Armbian Hyprland session.
Xfce: `xflock4`, or `light-locker-command -l` (Armbian installs `light-locker`). LightDM seats: `dm-tool lock`.

## Idle: blank, lock, suspend

| Desktop | Blank after idle | Lock | Automatic suspend |
|---|---|---|---|
| GNOME | `org.gnome.desktop.session idle-delay` (s, 0 = never) | `org.gnome.desktop.screensaver lock-enabled`, `lock-delay` | `org.gnome.settings-daemon.plugins.power sleep-inactive-ac-type`, `sleep-inactive-ac-timeout` (also `battery`) |
| KDE Plasma | `~/.config/powerdevilrc`, or System Settings > Power Management | `~/.config/kscreenlockerrc`, or System Settings > Screen Locking | `~/.config/powerdevilrc` |
| Xfce | channel `xfce4-power-manager` (`dpms-on-ac-sleep`, `dpms-on-ac-off`, `blank-on-ac`) | channel `xfce4-screensaver` (`/lock/enabled`, `/saver/idle-activation/delay`), only with package `xfce4-screensaver` | channel `xfce4-power-manager` (`inactivity-on-ac`) |
| Cinnamon | `org.cinnamon.desktop.session idle-delay`, `org.cinnamon.settings-daemon.plugins.power sleep-display-ac` | `org.cinnamon.desktop.screensaver lock-enabled`, `lock-delay` | `org.cinnamon.settings-daemon.plugins.power sleep-inactive-ac-timeout` |
| COSMIC | `~/.config/cosmic/com.system76.CosmicIdle/v1/screen_off_time` (ms) | COSMIC Settings | `suspend_on_ac_time`, `suspend_on_battery_time` (ms) |
| Hyprland | the `idle` part of the shell settings file (see `hyprland.md`) | same | same |

Details per desktop are in the desktop references.

Programs that block sleep or idle:

```
systemd-inhibit --list --no-pager
```

## Suspend and hibernate on boards

Check what the kernel and logind offer before you suggest it:

```
cat /sys/power/state          # freeze mem disk ...
cat /sys/power/mem_sleep      # [s2idle] deep ...
busctl call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager CanSuspend
busctl call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager CanHibernate
```

- `"yes"`: allowed now. `"challenge"`: allowed after authentication (for example from SSH). `"na"`: not possible.
- Many ARM boards have no working suspend. The board can fail to wake up, or wake up without USB, network or display.
  Test suspend once while the user watches. Do not enable automatic suspend before that test.
- If suspend fails on a board, turn automatic suspend off in the desktop (table above).
  A system-wide block (needs root, ask first): `sudo systemctl mask sleep.target suspend.target hibernate.target hybrid-sleep.target`.
- Hibernate needs a swap partition or swap file at least as large as the RAM, and a resume setting.
  Armbian uses zram swap by default. zram cannot hold a hibernate image. Hibernate is then `na`.
- Suspend now (ask first): `systemctl suspend`. From SSH this asks for authentication; use `sudo systemctl suspend`.

## Log out and switch users

| Desktop | Log out (ask first) |
|---|---|
| GNOME | `gnome-session-quit --logout` (dialog); `--no-prompt` skips it |
| KDE Plasma | `qdbus6 org.kde.Shutdown /Shutdown logout` (Plasma 6; check with `qdbus6 org.kde.Shutdown /Shutdown`) |
| Xfce | `xfce4-session-logout --logout` |
| Cinnamon | `cinnamon-session-quit --logout` (dialog); `--no-prompt` skips it |
| All | `loginctl terminate-session <ID>`. This ends the session at once. Unsaved work is lost. |

Switch user:

- LightDM (Xfce, Cinnamon): `dm-tool switch-to-greeter`. Xfce: `xfce4-session-logout --switch-user`.
- GNOME, KDE Plasma, COSMIC: the user menu of the desktop.
- Sessions of all users: `loginctl list-sessions`, `loginctl list-users`.

## Power profiles

Armbian installs `power-profiles-daemon` with most desktops. The desktop shows it in the system menu.

```
powerprofilesctl list
powerprofilesctl get
powerprofilesctl set power-saver      # balanced, power-saver, performance if offered
```

- On boards without a platform driver, the daemon uses the `placeholder` driver. It offers `balanced` and `power-saver` only.
- CPU frequency limits and governors of a board: see the `armbian` skill (`module_tuning_profile`).

## Brightness

- Built-in panels: `ls /sys/class/backlight/`. The desktop brightness slider uses it.
- GNOME 50: `gdctl prefs --monitor <connector> --backlight <value>`.
- External HDMI monitors have no backlight control in sysfs. DDC/CI with `ddcutil` can work (package `ddcutil`, needs the `i2c-dev` module).

## Sources

- `man loginctl`, `man systemd-sleep.conf`, `man logind.conf`
- https://wiki.archlinux.org/title/Power_management/Suspend_and_hibernate
- https://wiki.archlinux.org/title/LightDM, https://wiki.archlinux.org/title/SDDM, https://wiki.archlinux.org/title/GDM
- Armbian forum for board suspend problems: see `/usr/share/armbian-agent-skills/armbian/references/sources.md`
