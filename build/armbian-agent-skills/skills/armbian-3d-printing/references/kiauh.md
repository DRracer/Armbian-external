# What KIAUH installs

Read `/usr/share/armbian-agent-skills/armbian-3d-printing/SKILL.md` first: safety rules and the install steps.

What KIAUH creates for one printer:

| Item | Location |
|---|---|
| Klipper source, Python environment | `~/klipper`, `~/klippy-env` |
| Moonraker source, Python environment | `~/moonraker`, `~/moonraker-env` |
| Printer data | `~/printer_data` |
| Configuration | `~/printer_data/config/printer.cfg`, `~/printer_data/config/moonraker.conf` |
| Logs | `~/printer_data/logs/klippy.log`, `~/printer_data/logs/moonraker.log` |
| G-code files | `~/printer_data/gcodes` |
| Units | `/etc/systemd/system/klipper.service`, `/etc/systemd/system/moonraker.service` |
| Web interface | nginx site `mainsail` or `fluidd` in `/etc/nginx/sites-available/`, port 80 |
| KIAUH backups | `~/kiauh_backups` |

With more than one printer, KIAUH adds a suffix: `klipper-<name>.service`, `~/printer_<name>_data`.
KIAUH adds the user to the groups `tty` and `dialout`. The user must log in again after that.

Port 80 can be in use by another web server. Check before the install:

```
sudo ss -tlnp | grep ':80 '
```

KIAUH does not write `printer.cfg` for the printer. The user takes an example from
`~/klipper/config/` or from the printer vendor. Reference: https://www.klipper3d.org/Config_Reference.html.

## Sources

- KIAUH: https://github.com/dw-0/kiauh
- Klipper configuration: https://www.klipper3d.org/Config_Reference.html
