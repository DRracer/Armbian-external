---
name: armbian-kiosk
description: Turn an Armbian machine into a single-purpose appliance - kiosk, digital signage, dashboard, HMI panel, info screen. Covers the choice of method (cage Wayland kiosk compositor with one application, a desktop with auto-login and an autostart entry, the GNOME Kiosk session), a web kiosk with Chromium or Firefox in kiosk mode, a dedicated kiosk user without sudo, a systemd unit that restarts the application, no screen blanking and no lock, hidden mouse cursor, hardware watchdog, read-only root with overlayroot (module_overlayfs), updates on a frozen appliance, quiet boot, remote maintenance over SSH and how to leave the kiosk. Use when the user asks for a kiosk, signage, a dashboard on a TV, a wall display, a touch panel, an HMI, "boot straight into an app or a web page", "full screen browser at boot", "start my app at power on", a locked-down or read-only system, or names cage, gnome-kiosk, chromium --kiosk or firefox --kiosk.
---

# Armbian kiosk and appliance

A kiosk starts one application at boot, full screen, without a login.
This skill joins parts of other skills. It links them and does not repeat them.

## Rules

1. Keep a way back before you enable a kiosk. Check that SSH works from another machine:
   `systemctl is-active ssh.socket ssh.service`. SSH setup: `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.
2. Run `sudo -n true` first. If it fails, show the command and ask the user to run it.
3. Ask the user before: reboot, auto-login changes, a display manager stop or restart,
   read-only root, removing packages, changes to `/boot/armbianEnv.txt`.
4. Desktop settings belong to the desktop user. Never run desktop setting tools with `sudo`.
5. Test the application by hand first. Then make it start at boot. Then make the root read-only.
6. Finish the first-boot steps (user, network, time zone, updates) before you make the root read-only.

## Step 1: choose the method

Read the state first:

```
cat /etc/armbian-release
systemctl get-default
systemctl status display-manager --no-pager
ls /etc/armbian/desktop/ /usr/share/wayland-sessions /usr/share/xsessions 2>/dev/null
ls /dev/dri
```

| Method | Use it when | Needs |
|---|---|---|
| A. `cage` with one application | A minimal image without a desktop. One Wayland or X11 application, full screen. Least RAM, fewest packages. | Package `cage`, a working DRM display driver (`/dev/dri/card*`), no display manager |
| B. Desktop with auto-login and autostart | A desktop is installed. The application needs desktop services (panel, notifications, file dialogs, several windows). | `module_desktops`, an autostart entry |
| C. GNOME Kiosk session | GNOME with gdm3 is installed. One full screen application without the GNOME shell. | Packages `gnome-kiosk`, `gnome-kiosk-script-session` |

Package facts (checked on Debian trixie, Ubuntu noble, Ubuntu resolute):

- `cage`: in all three. trixie 0.2.0, noble 0.1.5, resolute 0.2.1. It depends on `xwayland`, so X11 applications also run.
- `gnome-kiosk` and `gnome-kiosk-script-session`: in all three (GNOME 48, 46, 50). On resolute it has only a Wayland session.
- Browsers: see "Web kiosk" below.

If `/dev/dri` is empty, the kernel has no display driver for this board. `cage` and Wayland desktops then do not start.
Board and kernel facts: `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`.

## Step 2: the kiosk user

Use a dedicated account without `sudo` and without a password login. Keep the administrator account for SSH.

```
sudo adduser --disabled-password --comment "" kiosk
id kiosk
```

- `id kiosk` must not list the group `sudo`.
- `--disabled-password` blocks password logins. Method A logs the user in from a systemd unit.
- On older `adduser` versions the option is `--gecos` instead of `--comment`. Check `adduser --help`.
- Users, groups and sudo: `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.

## Method A: cage

`cage` runs one application full screen on a virtual terminal. A systemd unit logs in the kiosk user and starts it.
For the unit, the PAM file, the options and the checks, read `/usr/share/armbian-agent-skills/armbian-kiosk/references/cage.md`.

- Install: `sudo apt install cage`.
- A running display manager owns the screen. Ask the user, then turn it off: `sudo armbian-config --api module_desktops disable`.
- The unit `cage@tty7.service` has `Restart=always`: systemd starts the kiosk again when the application exits.

## Method B: desktop with auto-login and autostart

Install a desktop with `module_desktops` if none is installed. Tier `minimal` is enough.
Commands and desktop names: `/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`.

Auto-login (it restarts the display manager and ends the running session: ask first):

```
sudo armbian-config --api module_desktops auto de=<name>
sudo armbian-config --api module_desktops login de=<name>; echo $?
```

- Exit code 0 of `login` means auto-login is on. `manual` turns it off.
- `auto` logs in the user who runs `sudo`. From a root shell, it logs in the first user with UID 1000 or higher.
  It has no option for another user. Do not edit the display manager files by hand.
- So this method logs in an administrator account that has `sudo`. The `kiosk` user without `sudo` cannot be selected.
  Tell the user. For a locked-down account, use method A.
- Files and details: `/usr/share/armbian-agent-skills/armbian-desktop/references/session-power.md`.

Autostart entry in the home of the auto-login user, written without `sudo`. File `~/.config/autostart/kiosk.desktop`.
From a root shell, `~` is the home of root: find the user first with
`getent passwd | awk -F: '$3 >= 1000 && $3 < 65534 {print $1; exit}'`, then write the file as that user (`sudo -u <user>`).
Write the script of method B in the same home.

```
[Desktop Entry]
Type=Application
Name=Kiosk
Exec=chromium --kiosk --no-first-run https://example.org
```

- XDG autostart starts the application once. It does not start it again after a crash.
- For a restart, use a systemd user service with `Restart=always` in place of the autostart entry.
  Both ways: `/usr/share/armbian-agent-skills/armbian-desktop-apps/SKILL.md`, part "Autostart at login".

## Method C: GNOME Kiosk session

Needs the GNOME desktop from `module_desktops` (display manager gdm3).

```
sudo apt install gnome-kiosk gnome-kiosk-script-session
ls /usr/share/wayland-sessions/gnome-kiosk-script-wayland.desktop
```

- The session runs `~/.local/bin/gnome-kiosk-script` of the user. The first login creates a sample script.
- Write the script as that user and make it executable (`chmod +x`):

```
#!/bin/sh
browser=$(command -v firefox-esr || command -v firefox)
"$browser" --kiosk https://example.org
sleep 1
exec "$0" "$@"
```

- The command is `firefox-esr` on Debian and `firefox` on Ubuntu. The script takes the one that is installed.

- The last line starts the script again when the application exits.
- Select the session once in the gdm login screen: "Kiosk Script Session". Ask the user to do this.
  Then enable auto-login as in method B. It logs in the `sudo` caller, or from a root shell the first user with UID 1000 or higher.
  Write the script in the home of that user.
  Reboot and check that the kiosk session starts.
- trixie and noble also have an X11 session file in `/usr/share/xsessions`. resolute does not.
- GNOME settings (`gsettings`) apply to this session too.

## Web kiosk: Chromium or Firefox

Chromium and Firefox both have the option `--kiosk`. Example: `chromium --kiosk --no-first-run https://example.org`.
Debian trixie has the commands `chromium` and `firefox-esr`. Ubuntu's own browser packages only install a snap.
For package names per release and the checked options, read `/usr/share/armbian-agent-skills/armbian-kiosk/references/browser.md`.

## Screen: blanking, lock, rotation, cursor

| Topic | Do this |
|---|---|
| Blank, lock and automatic suspend on a desktop (methods B, C) | Turn them off as the kiosk user. Keys per desktop: `/usr/share/armbian-agent-skills/armbian-desktop/references/session-power.md`. |
| GNOME and GNOME Kiosk | `gsettings set org.gnome.desktop.session idle-delay 0` and `gsettings set org.gnome.desktop.screensaver lock-enabled false` |
| `cage` | `cage` has no idle timer and no lock. The screen stays on. |
| Text console | Most Armbian boot scripts pass `consoleblank=0`. Check: `cat /sys/module/kernel/parameters/consoleblank` (`0` = never blank). If it is not 0, add `consoleblank=0` to `extraargs=` in `/boot/armbianEnv.txt`. Ask first. |
| Resolution, rotation, several monitors | `/usr/share/armbian-agent-skills/armbian-desktop/references/displays.md` |
| Touchscreen mapping, on-screen keyboard | `/usr/share/armbian-agent-skills/armbian-desktop/references/input.md` |
| DSI panel or touch controller not found | Device tree overlay: `/usr/share/armbian-agent-skills/armbian-hardware/SKILL.md` |
| Hide the cursor, `cage` | `cage` shows no cursor when no pointer device is connected. Unplug the mouse. A touchscreen alone shows no cursor. |
| Hide the cursor, X11 desktop (Xfce, Cinnamon) | Package `unclutter-xfixes`: `unclutter-xfixes --timeout 3` in an autostart entry. Options: `unclutter-xfixes --help`. It does not work on Wayland. |

## Reliability

| Goal | Method |
|---|---|
| Application exits or crashes | `Restart=always` in the unit (method A), a systemd user service (method B), the script loop (method C) |
| System hangs | Hardware watchdog through systemd: `/usr/share/armbian-agent-skills/armbian-hardware/references/devices.md`, part "Watchdog" |
| Power loss damages the SD card | Read-only root (below) |
| Daily restart | A timer: `/usr/share/armbian-agent-skills/armbian-services/SKILL.md`, part "Reboot and power off" |
| Logs after a failure | `/var/log` is in RAM on Armbian. See `/usr/share/armbian-agent-skills/armbian-services/references/logs.md`. |

### Read-only root: module_overlayfs

`module_overlayfs` installs the packages `overlayroot` and `busybox-static` and writes `/etc/overlayroot.conf`
with `overlayroot="tmpfs"`. After the reboot, the root is read-only and all writes go to RAM.

```
sudo armbian-config --api module_overlayfs status; echo $?   # 0: the overlay root is active
sudo armbian-config --api module_overlayfs install
sudo armbian-config --api module_overlayfs remove
```

- `install` and `remove` ask for a reboot in a dialog box. The agent cannot answer it:
  show the command and ask the user to run it. The change applies after the reboot.
- A reboot or power loss drops all writes since boot: settings, browser profile, downloaded files, package updates, logs.
- The RAM layer is a tmpfs. It can grow to half of the RAM. An application that writes much data fills it.
- Change one file on the real root while the overlay is active: `sudo overlayroot-chroot`, edit, `exit`.
  One command: `sudo overlayroot-chroot <command>`. See `man overlayroot-chroot`.
- Larger changes and updates: `remove`, reboot, change, `install`, reboot.
- Data that must stay (measurements, uploads, application state): put it on a separate partition.
  With `overlayroot="tmpfs"`, overlayroot also makes the other file systems of `/etc/fstab` read-only (parameter `recurse`, default 1).
  For a writable data partition, set `overlayroot="tmpfs:recurse=0"` in `/etc/overlayroot.conf` on the real root.
  `install` writes a short file without the comments of the package. To read them: `cd /tmp && apt-get download overlayroot`,
  then `dpkg-deb --fsys-tarfile /tmp/overlayroot_*.deb | tar -xO ./etc/overlayroot.conf`. Reboot, then test a write and a second reboot.
  A new `install` writes the file again: after each `install`, set `recurse=0` again before the reboot, then test a write.
  Data partitions and fstab: `/usr/share/armbian-agent-skills/armbian-storage/SKILL.md`.
- Docker and other limits: `/usr/share/armbian-agent-skills/armbian-storage/references/shares.md`, part "Read-only root".

### Updates: automatic or frozen

| Choice | Use it when | How |
|---|---|---|
| Automatic security updates | Writable root, the machine has network access | `module_armbian_upgrades`: `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`, part "Automatic updates" |
| Frozen appliance | Read-only root, or the application must not change | Planned maintenance: `remove`, reboot, `sudo apt update`, `sudo apt upgrade`, `install`, `recurse=0` again if used, reboot |

On an overlay root, updates go to RAM and a reboot drops them. Do not enable automatic updates there.
A frozen machine gets no security fixes: keep it behind a firewall and plan the maintenance.
A kernel update needs a reboot. Kernel hold: see the `armbian-security` skill, part "Package holds".

## Quiet boot

U-Boot boards read `/boot/armbianEnv.txt`. `verbosity=1` shows the fewest kernel messages.
Many boot scripts also read `bootlogo=true`: it adds `splash` to the kernel command line for the Plymouth boot logo.
Check that the boot script reads the key: `grep -c bootlogo /boot/boot.cmd`. The logo needs the `plymouth` package.
Keys, backup and recovery: `/usr/share/armbian-agent-skills/armbian-storage/references/layout.md`. Ask before the change and the reboot.
UEFI images use GRUB: the kernel options are in `/etc/default/grub`.

## Leave the kiosk and undo

| Task | How |
|---|---|
| Text login at the machine | Ctrl+Alt+F2. In `cage` this works only with the option `-s`. Go back with Ctrl+Alt+F7 (the kiosk terminal). |
| Stop the kiosk now (method A) | `sudo systemctl stop cage@tty7.service` |
| Kiosk off at boot (method A) | `sudo systemctl disable cage@tty7.service` |
| Display manager back on | `sudo armbian-config --api module_desktops enable` |
| Auto-login off (methods B, C) | `sudo armbian-config --api module_desktops manual de=<name>` |
| Autostart off (method B) | Remove `~/.config/autostart/kiosk.desktop` as that user |
| Writable root again | `sudo armbian-config --api module_overlayfs remove`, then reboot |

- After `enable`, check: `systemctl is-active display-manager`. `disable` removes the link `/etc/systemd/system/display-manager.service`
  and `enable` does not make it again. If the unit is not found, make the link, then run `enable` again:
  `sudo ln -sf /usr/lib/systemd/system/<dm>.service /etc/systemd/system/display-manager.service`, `sudo systemctl daemon-reload`.
  `<dm>` is `gdm3`, `sddm`, `lightdm` or `cosmic-greeter`. Find the installed one:
  `systemctl list-unit-files 'gdm*' 'sddm*' 'lightdm*' 'cosmic-greeter*'`.
- For a public kiosk, remove `-s` from the unit after the tests. The keyboard then cannot leave the kiosk. SSH is the way back.
- A public kiosk also needs: no USB keyboard access if possible, SSH with keys only, a firewall.
  See `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.
- No SSH and no text login: mount the SD card on another computer, or see `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md`.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `config/storage.md` (Read Only FS), `config/desktops.md`, `config/updates.md`
- armbian-config modules: https://github.com/armbian/configng/tree/main/tools/modules (`system/module_overlayfs.sh`, `desktops/module_desktops.sh`)
- Forum, software and userspace: https://forum.armbian.com/forum/203-software-applications-userspace/ (RSS: add `.xml/`)
- cage: https://github.com/cage-kiosk/cage/wiki, `man cage`
- GNOME Kiosk: https://gitlab.gnome.org/GNOME/gnome-kiosk
- overlayroot: comments in `/etc/overlayroot.conf` of the package `overlayroot`, `man overlayroot-chroot`
- XDG autostart: https://specifications.freedesktop.org/autostart-spec/latest/
- systemd: `man systemd.service`, `man systemd.exec`
- Chromium options: https://github.com/chromium/chromium/blob/main/chrome/common/chrome_switches.h
