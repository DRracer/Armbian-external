# Find known issues and report a problem

Read this when you cannot fix a problem, or before you fix it, to find known issues.

## 1. Search for known issues first

Use the board name, the kernel branch and the error text. Read
`/usr/share/armbian-agent-skills/armbian/references/sources.md` for all sources.

- Board facts and known problems: `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`
- Forum: the search refuses scripts. Read the RSS feed of the board section: add `.xml/` to the
  section address, for example `https://forum.armbian.com/forum/175-rockchip.xml/`.
  New topics of all sections: `https://forum.armbian.com/discover/all.xml/`.
  Topic pages can be read: `https://forum.armbian.com/topic/<id>-<slug>/`.
- GitHub issues and pull requests, no sign-in, 10 requests per minute:

```
curl -s 'https://api.github.com/search/issues?q=repo:armbian/build+<word>+<word>&per_page=10' \
  | python3 -c 'import json,sys; [print(i["html_url"], i["state"], i["title"]) for i in json.load(sys.stdin)["items"]]'
```

  Also search `repo:armbian/configng` for armbian-config problems. With the GitHub CLI:
  `gh search issues --repo armbian/build <words>`.
- A merged pull request can contain the fix. Then a newer kernel or package has it.

Check the date and the kernel version of each answer against this machine.

## 2. Where to report

| Problem | Place |
|---|---|
| Armbian OS on a board: boot, kernel, drivers, packages | Forum, section of the board or SoC family: https://forum.armbian.com. The bug wizard: https://www.armbian.com/bugs/ |
| Build framework (`compile.sh`) | https://github.com/armbian/build/issues |
| armbian-config | https://github.com/armbian/configng/issues |
| Download links, mirrors | https://github.com/armbian/armbian-router/issues |
| Feature request | https://forum.armbian.com/forum/38-feature-requests/ |
| Mainline kernel bug without Armbian changes | https://bugzilla.kernel.org/ |

The user posts the report. You prepare the text. Do not post for the user.

## 3. Debug log

`armbian-debug` collects the system facts that maintainers need.

1. Make the report locally. It does not upload when it runs without a terminal:
   `f=$(mktemp); sudo armbian-debug < /dev/null > "$f" 2>&1`
   `mktemp` makes a file that only this user can read. Remove it after the review: `rm "$f"`.
2. Read it. Tell the user what it contains: dmesg, hardware monitor log, installed Armbian
   and kernel packages, loaded modules, USB and PCI devices, install logs, vm settings.
   IPv4 addresses keep only the last two parts. IPv6 addresses are removed.
3. Ask the user if the log may be uploaded. Upload only after a clear yes.
4. To upload, the user runs `sudo armbian-debug` in a terminal. It uploads to
   `paste.armbian.com` (or a mirror) and prints a URL.
5. The user posts the URL in the report.

On images without `armbian-debug`, use `sudo armbianmonitor -u`.

## 4. A good report

Keep it short. Facts, not guesses. Use this form:

```
Board: <BOARD_NAME from /etc/armbian-release>
Image: <file name of the image, or VERSION and IMAGE_TYPE from /etc/armbian-release>
Release: <VERSION_CODENAME from /etc/os-release>
Kernel: <uname -r> (branch <BRANCH>)
Boot media: <SD card / eMMC / NVMe / USB>
Power supply: <volts, amps, cable>

What happens:
<one or two sentences>

What should happen:
<one sentence>

Steps to reproduce:
1. ...
2. ...

What I tried:
- <change> -> <result>

Debug log: <armbian-debug URL>
Serial log: <paste URL, for boot problems>
```

Rules:

- One problem per report.
- Paste logs as text or a paste link. No screenshots of text.
- For boot problems, add the serial console log. Read the serial part of
  `/usr/share/armbian-agent-skills/armbian-debug/references/boot.md`.
- Say if the problem started after an upgrade, and from which version.
- Remove passwords, Wi-Fi keys, public IP addresses and serial numbers from logs.

## Sources

- Troubleshooting and debug log: https://docs.armbian.com/getting-started/troubleshooting/
- Forum: https://forum.armbian.com
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
