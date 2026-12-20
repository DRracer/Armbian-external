# Web kiosk: Chromium or Firefox

Part of `/usr/share/armbian-agent-skills/armbian-kiosk/SKILL.md`. The browser is the application of method A, B or C.

| Release | Chromium | Firefox |
|---|---|---|
| Debian trixie | package `chromium`, command `chromium` | package `firefox-esr`, command `firefox-esr` |
| Ubuntu noble, resolute | Ubuntu has `chromium-browser`: it only installs a snap | Ubuntu `firefox` only installs a snap |

Armbian images have no snapd. On Ubuntu, Armbian serves `chromium` and `firefox` from `apt.armbian.com`.
Check before you write the unit: `apt-cache policy chromium firefox firefox-esr` and `command -v chromium firefox firefox-esr`.
Browser packages per release: `/usr/share/armbian-agent-skills/armbian-desktop-apps/SKILL.md`.

| Browser | Option | Meaning |
|---|---|---|
| Chromium | `--kiosk` | Kiosk mode: full screen, no address bar |
| Chromium | `--no-first-run` | No first-run pages |
| Chromium | `--incognito` | No history and no cookies after the browser exits |
| Chromium | `--app=<url>` | Application window without browser controls |
| Chromium | `--user-data-dir=<dir>` | Profile directory. Default `~/.config/chromium`. |
| Chromium | `--ozone-platform=wayland` | Native Wayland window. Without it, check which backend the build uses. |
| Firefox | `--kiosk` | Start the browser in kiosk mode |
| Firefox | `--kiosk-monitor <num>` | Place the kiosk window on the given monitor |
| Firefox | `--private-window <url>` | Open the address in a private window |

- The Firefox options are from `firefox-esr --help`. `man chromium` lists only some Chromium options.
  The others are from the Chromium source file `chrome/common/chrome_switches.h`. Test each option on the machine.
- Put the address last on the command line.
- A page that needs the network at boot can fail once. The browser then stays open on the error page, so `Restart=always` does not help.
  Start the browser from a script that waits for the page first: `for i in $(seq 60); do curl -s -o /dev/null <url> && break; sleep 5; done` (package `curl`).
  The loop ends when the server answers, also with an error page, and after 5 minutes at the latest. Then the browser starts.
- Video and GPU acceleration in browsers: `/usr/share/armbian-agent-skills/armbian-desktop-media/SKILL.md`.


## Sources

- `firefox-esr --help`, `man chromium`
- Chromium options: https://github.com/chromium/chromium/blob/main/chrome/common/chrome_switches.h
- Firefox kiosk mode: https://support.mozilla.org/en-US/kb/firefox-enterprise-kiosk-mode
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
