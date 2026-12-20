# Kiosk with cage

Method A of `/usr/share/armbian-agent-skills/armbian-kiosk/SKILL.md`. Read the rules there first.
The kiosk user comes from "Step 2" of that file.

`cage` has no configuration file. Its options, from `cage -h`:

| Option | Meaning |
|---|---|
| `-d` | Do not draw client side decorations, when possible |
| `-m last` | Use only the last connected output |
| `-m extend` | Extend the display across all outputs (default) |
| `-s` | Allow VT switching |
| `--` | End of the `cage` options. The application and its arguments follow. |

`cage` exits when the application exits. The unit below starts it again.

1. Install: `sudo apt install cage`. Install the application too.
2. If a display manager runs, it owns the screen. Ask the user, then turn it off:
   `sudo armbian-config --api module_desktops disable`. This ends the desktop session.
3. Write `/etc/systemd/system/cage@.service`. This is the unit from the cage wiki, with the kiosk user,
   `-s` and `RestartSec` added, and without the `Alias=display-manager.service` line:

```
[Unit]
Description=Cage kiosk on %I
After=systemd-user-sessions.service plymouth-quit-wait.service
Before=graphical.target
ConditionPathExists=/dev/tty0
Wants=dbus.socket systemd-logind.service
After=dbus.socket systemd-logind.service
Conflicts=getty@%i.service
After=getty@%i.service

[Service]
Type=simple
ExecStart=/usr/bin/cage -s -- /usr/bin/chromium --kiosk --no-first-run https://example.org
ExecStartPost=+sh -c "tty_name='%i'; exec chvt $${tty_name#tty}"
Restart=always
RestartSec=5
User=kiosk
UtmpIdentifier=%I
UtmpMode=user
TTYPath=/dev/%I
TTYReset=yes
TTYVHangup=yes
TTYVTDisallocate=yes
StandardInput=tty-fail
PAMName=cage

[Install]
WantedBy=graphical.target
DefaultInstance=tty7
```

4. Write `/etc/pam.d/cage` (from the cage wiki). It opens a logind session, which gives `cage` the display and the input devices:

```
auth           required        pam_unix.so nullok
account        required        pam_unix.so
session        required        pam_unix.so
session        required        pam_systemd.so
```

5. Check, enable, start:

```
command -v cage chvt
systemd-analyze verify cage@tty7.service
sudo systemctl daemon-reload
sudo systemctl set-default graphical.target
sudo systemctl enable cage@tty7.service
sudo systemctl start cage@tty7.service
systemctl status cage@tty7.service --no-pager
journalctl -u cage@tty7.service -b --no-pager -n 50
```

- Replace the `ExecStart=` application with the real one. Use full paths.
- `chvt` is in the package `kbd`.
- The instance name is the virtual terminal. With `tty7`, the text login on `tty1` stays available.
- `start` switches the screen to the kiosk at once. Tell the user.
- The unit has `Restart=always`: systemd starts the kiosk again when the application exits or fails.
- More about units and drop-ins: `/usr/share/armbian-agent-skills/armbian-services/SKILL.md`.
- Upstream page: https://github.com/cage-kiosk/cage/wiki/Starting-Cage-on-boot-with-systemd. Compare the unit with it if the start fails.

Keyboard layout in `cage`: set `Environment=XKB_DEFAULT_LAYOUT=<layout>` in the `[Service]` part (see `man cage`).
Outputs in `cage`: the package `wlr-randr` changes mode and rotation. Check `wlr-randr --help` first.


## Sources

- https://github.com/cage-kiosk/cage/wiki/Starting-Cage-on-boot-with-systemd, https://github.com/cage-kiosk/cage/wiki/Configuration
- `man cage`, `cage -h`, `man systemd.exec` (`PAMName=`, `TTYPath=`), `man pam_systemd`
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
