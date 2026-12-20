---
name: armbian-remote-desktop
description: Remote access to an Armbian desktop - GNOME Remote Desktop (grdctl, RDP, sharing the logged-in session, headless and remote login at the login screen with grdctl --system), KDE Plasma krdp, xrdp for X11 desktops (Xfce, Cinnamon), VNC (wayvnc for wlroots compositors and the Armbian Hyprland session, x11vnc for X11), SSH tunnels, RDP and VNC clients (Remmina, FreeRDP, Windows Remote Desktop), ports 3389 and 5900, firewall and security. Use when the user asks to control the board desktop from another computer, enable RDP or VNC, connect from Windows, macOS or Linux, use the desktop without a monitor, or when a remote desktop connection fails or shows a black screen.
---

# Armbian remote desktop

Show and control the desktop of this machine from another computer.
For session detection and desktop settings, use
`/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`.
For firewall and SSH, use `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.

## Rules

1. Ask the user before you enable a remote desktop server. It gives control of the machine.
2. Ask before firewall changes. On a remote machine, keep the SSH session open while you test.
3. Set a strong password. Never print a password in logs or reports. Do not write it in a file
   the user did not ask for.
4. Prefer an SSH tunnel to an open port. Never expose RDP or VNC ports to the Internet.
5. Root commands start with `sudo`. Run `sudo -n true` first. If it fails, show the
   command and ask the user to run it.
6. Per-user servers (GNOME user mode, krdp, wayvnc, x11vnc) run as the desktop user,
   without `sudo`.

## Step 1: find the desktop and the session type

```
loginctl list-sessions
loginctl show-session <ID> -p Type -p Desktop -p State
ls /etc/armbian/desktop/
```

Details: "Step 1" of `/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`.

## Step 2: choose the server

| Desktop | Session | Server | Protocol, port | Package |
|---|---|---|---|---|
| GNOME | Wayland | GNOME Remote Desktop | RDP, 3389 | `gnome-remote-desktop` (GNOME installs it) |
| KDE Plasma 6 (trixie, resolute) | Wayland | krdp | RDP, 3389 | `krdp` (not in Ubuntu noble) |
| Xfce, Cinnamon | X11 | xrdp (new session) | RDP, 3389 | `xrdp` |
| Xfce, Cinnamon | X11 | x11vnc (share the screen) | VNC, 5900 | `x11vnc` |
| Armbian Hyprland session | Wayland | wayvnc | VNC, 5900 | `wayvnc` |
| COSMIC | Wayland | No verified server. Use SSH for shell access. | | |

- "Share the screen": the remote user sees the same desktop as the local user.
  A user must be logged in.
- "New session": the remote user gets a separate desktop. No local login is needed.
- Desktops with an X11 session also work with xrdp: install `xorgxrdp` with it.

Clients: Windows Remote Desktop (`mstsc`), Remmina (`remmina`, plugins `remmina-plugin-rdp`,
`remmina-plugin-vnc`), FreeRDP (`xfreerdp3` in `freerdp3-x11`), any VNC viewer
(`tigervnc-viewer`).

## GNOME Remote Desktop

Check:

```
grdctl status
sudo grdctl --system status
systemctl --user status gnome-remote-desktop --no-pager
```

GNOME 50 (Ubuntu resolute) has RDP only. Older versions can also have VNC.
Check `grdctl --help`.

### Mode A: share the logged-in session (desktop user, no sudo)

GUI way: Settings, System, Remote Desktop, "Desktop Sharing". It creates the TLS
certificate itself. Command line, as the desktop user:

```
D=~/.local/share/gnome-remote-desktop
mkdir -p "$D"
openssl req -new -newkey rsa:4096 -days 720 -nodes -x509 -subj "/CN=$(hostname)" -out "$D/tls.crt" -keyout "$D/tls.key"
grdctl rdp set-tls-key "$D/tls.key"
grdctl rdp set-tls-cert "$D/tls.crt"
read -r -s -p 'RDP password: ' P; echo
grdctl rdp set-credentials <rdp-user> "$P"; unset P
grdctl rdp disable-view-only
grdctl rdp enable
systemctl --user enable --now gnome-remote-desktop.service
grdctl status
ss -ltn | grep 3389
```

- The RDP user name and password are separate from the Linux account.
- The `read` line asks for the password and needs a terminal. The user runs this block in a terminal
  of the desktop session: `set-credentials` stores the password in the login keyring of that session.
- `disable-view-only` allows remote keyboard and mouse. Without it the client can only watch.
- A warning "RDP server certificate is invalid" before the key is set is harmless.
- The session must stay logged in. If the screen locks, the remote user sees the lock screen.
- Turn off:

```
systemctl --user disable --now gnome-remote-desktop.service
grdctl rdp disable
grdctl rdp clear-credentials
```

### Mode B: remote login at the login screen (system, sudo)

The client gets the GDM login screen and starts its own session. No local login is needed.
GUI way: Settings, System, Remote Desktop, "Remote Login". Command line:

```
D=/var/lib/gnome-remote-desktop/.local/share/gnome-remote-desktop
sudo -u gnome-remote-desktop mkdir -p "$D"
sudo -u gnome-remote-desktop openssl req -new -newkey rsa:4096 -days 720 -nodes -x509 -subj "/CN=$(hostname)" -out "$D/tls.crt" -keyout "$D/tls.key"
sudo grdctl --system rdp set-tls-key "$D/tls.key"
sudo grdctl --system rdp set-tls-cert "$D/tls.crt"
read -r -s -p 'RDP password: ' P; echo
sudo grdctl --system rdp set-credentials <rdp-user> "$P"; unset P
sudo grdctl --system rdp enable
sudo systemctl enable --now gnome-remote-desktop.service
sudo grdctl --system status
```

- The client logs in twice: first the RDP credentials, then the Linux user at GDM.
- The system settings are in `/etc/gnome-remote-desktop/grd.conf`.
- A message "Init TPM credentials failed ... using GKeyFile as fallback" is normal without a TPM.
- Mode A and Mode B both default to port 3389. Mode A can move to another port when port
  negotiation is on (`grdctl status`, "Negotiate port"). Check with `ss -ltn`.
- Turn off: `sudo systemctl disable --now gnome-remote-desktop.service`, then
  `sudo grdctl --system rdp disable`.

## KDE Plasma: krdp

KDE Plasma 6 only (Debian trixie, Ubuntu resolute). Wayland session.

```
sudo apt install krdp
systemsettings kcm_krdpserver
```

- In System Settings, Remote Desktop: enable the server, add a user name and password.
- The user service is `app-org.kde.krdpserver.service`:
  `systemctl --user status app-org.kde.krdpserver.service --no-pager`.

## xrdp (X11 desktops)

xrdp starts a new X11 session for each RDP login.

```
sudo apt install xrdp xorgxrdp
sudo systemctl enable --now xrdp
systemctl status xrdp xrdp-sesman --no-pager
```

Choose the desktop for xrdp sessions in `~/.xsession` of the user:

| Desktop | `~/.xsession` content |
|---|---|
| Xfce | `startxfce4` |
| Cinnamon | `cinnamon-session` |

- One user cannot log in locally and through xrdp at the same time. Log out locally first,
  or use another user.
- GNOME 50 and the Wayland-only desktops do not work with xrdp.
- xrdp uses the system self-signed certificate (`/etc/xrdp/cert.pem`, `/etc/xrdp/key.pem`).
- Settings: `/etc/xrdp/xrdp.ini` (port), `/etc/xrdp/sesman.ini`, `/etc/xrdp/startwm.sh`.

## VNC

### wayvnc (Armbian Hyprland session and other wlroots compositors)

Run it as the desktop user, in the session (or with `WAYLAND_DISPLAY` set):

```
wayvnc 127.0.0.1 5900
```

- Without arguments, wayvnc listens on `127.0.0.1:5900` only. Connect through an SSH tunnel.
- To listen on the network, you must enable authentication and TLS in `~/.config/wayvnc/config`
  (`enable_auth`, `username`, `password`, `private_key_file`, `certificate_file`).
  Read `man wayvnc` first. Versions differ: trixie and resolute have 0.9, noble has 0.7.
- `wayvnc` does not work on GNOME and KDE. They do not support the needed Wayland protocols.

### x11vnc (X11 desktops: share the screen)

As the desktop user, in the session:

```
x11vnc -storepasswd
x11vnc -display :0 -usepw -localhost -forever -shared
```

- `-localhost` allows only local connections. Use an SSH tunnel.
- `x11vnc` does not work with Wayland sessions.

## SSH tunnel (recommended)

The server listens on localhost. The client forwards a local port through SSH.
On the client computer:

```
ssh -L 5901:localhost:5900 <user>@<board-ip>
ssh -L 3390:localhost:3389 <user>@<board-ip>
```

Then connect the VNC viewer to `localhost:5901`, or the RDP client to `localhost:3390`.
Windows 10 and newer include `ssh`.

## Firewall

No firewall is active after an Armbian install. If `ufw` is active, allow the port from
the local network only, for example:

```
sudo ufw allow from 192.168.1.0/24 to any port 3389 proto tcp
```

Ask first. Details: `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.

## Troubleshooting

| Symptom | Check |
|---|---|
| Connection refused | `ss -ltn | grep -E '3389|3390|5900'`; service status; firewall |
| Black screen (GNOME Mode A) | Local session locked or logged out. Use Mode B. |
| Black screen (xrdp) | User logged in locally at the same time; `~/.xsession` wrong; `~/.xsession-errors` |
| Certificate warning in client | Self-signed certificate. Compare the TLS fingerprint from `grdctl status`. |
| Slow picture | Lower the client resolution and colour depth. Use a cable network. |
| Logs | `journalctl --user -u gnome-remote-desktop -b`, `journalctl -u gnome-remote-desktop -b`, `journalctl -u xrdp -u xrdp-sesman -b` |

## Sources

- Shared sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Armbian forum: https://forum.armbian.com
- GNOME Remote Desktop: https://gitlab.gnome.org/GNOME/gnome-remote-desktop
- GNOME help, remote desktop: https://help.gnome.org
- KDE krdp: https://invent.kde.org/plasma/krdp
- xrdp: https://github.com/neutrinolabs/xrdp
- wayvnc: https://github.com/any1/wayvnc
- Arch wiki: https://wiki.archlinux.org/title/Xrdp, https://wiki.archlinux.org/title/X11vnc
