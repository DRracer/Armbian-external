---
name: armbian-printing
description: Printing and scanning on Armbian with CUPS and SANE - add a network or USB printer without drivers (IPP Everywhere, driverless, lpadmin -m everywhere), printer drivers (printer-driver-all, hplip, gutenprint), default printer, print options (lpoptions), print and cancel jobs (lp, lpstat, cancel), CUPS web interface on port 631, printer sharing to other computers, network discovery with Avahi (mDNS), ipp-usb, troubleshooting stuck queues and CUPS logs, scanners with sane-airscan, scanimage and Document Scanner (simple-scan). Use when the user asks to add, remove or share a printer, print a file, fix a printer that does not print or is not found, or scan a document.
---

# Armbian printing and scanning

CUPS prints. SANE scans. All Armbian desktops install `cups`. Some install more:

| Desktop | Extra printing packages | Printer settings |
|---|---|---|
| GNOME | `printer-driver-all`, `simple-scan` | Settings, Printers |
| KDE Plasma | `cups-pk-helper` (tier `mid`) | System Settings, Printers |
| Xfce, Cinnamon | `printer-driver-all`, `system-config-printer` | Print Settings (`system-config-printer`) |
| Others | `cups-pk-helper` (tier `mid`) | CUPS web interface |

Armbian installs packages without "Recommends". So `avahi-daemon` (network discovery),
`ipp-usb` and `sane-airscan` are often missing. Check first.

For `armbian-config` and the system, use `/usr/share/armbian-agent-skills/armbian/SKILL.md`.

## Rules

1. Root commands start with `sudo`. Run `sudo -n true` first. If it fails, show the
   command and ask the user to run it.
2. Users in group `lpadmin` can manage printers without `sudo`. Check: `id -nG`.
3. Ask before: removing a printer, removing packages, sharing printers to the network,
   firewall changes.
4. Read the state first. Change one thing. Read the state again.

## Check

```
systemctl is-active cups avahi-daemon cups-browsed ipp-usb
dpkg -l cups cups-filters avahi-daemon libnss-mdns ipp-usb printer-driver-all sane-utils sane-airscan 2>/dev/null | grep -E '^(ii|un)'
lpstat -r
lpstat -t
lpstat -d
```

- `lpstat -t` shows printers, the default, and the job queue.
- `lpstat -e` lists the printer names only.

## Add a printer

### 1. Install the base (once)

For network printers:

```
sudo apt install avahi-daemon libnss-mdns
```

For USB printers that support IPP over USB (most printers since about 2015):

```
sudo apt install ipp-usb
```

### 2. Find the printer

```
lpinfo -v
lpinfo --include-schemes dnssd -v
driverless
ippfind
```

- `lpinfo -v` lists device URIs. It needs `sudo` on some systems.
- `driverless` and `ippfind` list printers that support driverless printing (IPP Everywhere,
  AirPrint, Mopria). They need `avahi-daemon`.
- Without discovery, use the IP address: `ipp://<ip>/ipp/print`.
  Find the address on the printer display or the router.

### 3. Add it (driverless, preferred)

```
lpadmin -p Office -E -v ipp://192.168.1.50/ipp/print -m everywhere
lpadmin -d Office
lpstat -p Office
```

- `-p` is the queue name (no spaces). `-E` after `-p` enables the queue.
- `-m everywhere` makes the PPD from the printer itself. No driver is needed.
- If the user is not in `lpadmin`, run `lpadmin` with `sudo`.
- USB with `ipp-usb`: the printer appears as an IPP printer on `localhost`.
  Use the URI from `lpinfo -v` or `driverless`.

### 4. Old printers with a driver

Printers without IPP Everywhere need a driver or a PPD.

```
lpinfo -m | grep -i <model>
sudo lpadmin -p Old -E -v '<uri-from-lpinfo-v>' -m '<first-column-from-lpinfo-m>'
```

The URI from `lpinfo -v` starts with `usb://`. `-m` takes the first column of `lpinfo -m`.

| Packages | Printers |
|---|---|
| `printer-driver-all` | Metapackage: many free drivers |
| `hplip` | HP |
| `printer-driver-gutenprint` | Many inkjets (Canon, Epson) |
| Vendor `.deb` | Often amd64 only. Check for an arm64 build before you promise it. |

Many vendor drivers are x86 binaries. They do not work on ARM boards.
Prefer driverless printing on ARM.

### Desktop way

GNOME Settings, KDE System Settings and `system-config-printer` add printers with a GUI.
`cups-pk-helper` lets them change CUPS without `sudo`.

## Print and manage jobs

```
lp -d Office file.pdf
lp -d Office -n 2 -o sides=two-sided-long-edge -o media=A4 file.pdf
lpstat -o
cancel <job-id>
cancel -a Office
```

Options:

```
lpoptions -p Office -l
lpoptions -p Office -o media=A4
lpoptions -d Office
```

- `lpoptions -l` lists the options and the current values (marked with `*`).
- `lpoptions` without `sudo` saves user defaults in `~/.cups/lpoptions`.
  Server defaults: `sudo lpadmin -p Office -o media-default=A4`.
- Remove a printer: `sudo lpadmin -x Office`. Ask first.

## CUPS web interface

Open http://localhost:631 on the machine. Admin pages ask for a user in group `lpadmin` or root.

```
cupsctl
```

`cupsctl` without arguments shows the server settings.

## Share printers to other computers

Ask the user first. It opens port 631 to the local network.

```
sudo cupsctl --share-printers
sudo lpadmin -p Office -o printer-is-shared=true
cupsctl | grep share
```

- Clients find the shared printer with `avahi-daemon` (mDNS). Install it on this machine.
- Allow remote admin only if needed: `sudo cupsctl --remote-admin`.
- `--remote-any` allows access from the Internet. Do not use it.
- Firewall: allow TCP port 631 from the local network only. Use the `armbian-security`
  skill, `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.
- Stop sharing: `sudo cupsctl --no-share-printers`.

## Troubleshooting

| Symptom | Check |
|---|---|
| Printer not found | `systemctl is-active avahi-daemon`; same network and subnet?; use `ipp://<ip>/ipp/print` |
| Queue stopped ("disabled") | `lpstat -p`; `sudo cupsenable Office`; `sudo cupsaccept Office` |
| Jobs stuck | `lpstat -o`; `cancel -a Office`; check paper and errors on the printer |
| "Filter failed" | Driver problem. Try `-m everywhere`. Read the log. |
| USB printer not listed | `lsusb`; `sudo dmesg | tail`; install `ipp-usb` |
| Permission denied in GUI | User in `lpadmin`? `cups-pk-helper` installed? |

Logs:

```
sudo cupsctl --debug-logging
journalctl -u cups -b --no-pager | tail -50
sudo tail -50 /var/log/cups/error_log
sudo cupsctl --no-debug-logging
```

Some systems write CUPS logs to the journal only. Check both.

## Scanning

Packages:

| Package | Contains |
|---|---|
| `sane-utils` | `scanimage`, `sane-find-scanner` |
| `sane-airscan` | Driverless network and USB scanners (eSCL, WSD). `airscan-discover`. |
| `ipp-usb` | USB multifunction devices that speak IPP over USB |
| `simple-scan` | Document Scanner (GUI). GNOME installs it. |
| `hplip` | HP scanners (`hpaio` backend) |

```
sudo apt install sane-utils sane-airscan
scanimage -L
airscan-discover
```

- `scanimage -L` lists scanners. The first run can take some seconds.
- Scan one page:

```
scanimage -d '<device-from-L>' --format=png --resolution 300 -o scan.png
```

- Options of one scanner: `scanimage -d '<device>' -A`.
- `sane-airscan` needs `avahi-daemon` to discover scanners.
  Add a scanner by address in `/etc/sane.d/airscan.conf`, section `[devices]`.
- USB scanner not found: `sane-find-scanner`; `lsusb`. The user needs access to the
  USB device. Group `scanner` exists on Debian and Ubuntu; check `id -nG`.
- Many vendor scanner drivers are x86 only. Prefer `sane-airscan` on ARM.

## Sources

- Shared sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Armbian forum: https://forum.armbian.com
- CUPS: https://www.cups.org/doc/admin.html
- OpenPrinting (driverless printing, printer list): https://openprinting.github.io
- SANE: http://www.sane-project.org
- sane-airscan: https://github.com/alexpevzner/sane-airscan
- Debian wiki: https://wiki.debian.org/CUPSQuickPrintQueues
