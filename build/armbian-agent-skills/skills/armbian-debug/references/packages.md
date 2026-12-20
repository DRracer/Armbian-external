# Package problems

Read this for apt or dpkg errors, held packages, broken upgrades, mirror errors
and Armbian repository key errors.

Ask the user before you remove packages. Show the list that apt wants to remove.
Never answer "yes" to a removal of `armbian-bsp-cli-*`, `linux-image-*`, `linux-dtb-*`
or `linux-u-boot-*` without the user's explicit yes: the board can stop booting.

## 1. Facts

```
sudo -n true && sudo apt-get update 2>&1 | tail -n 20
apt-mark showhold
dpkg --audit
dpkg -l | grep -vE '^(ii|rc)' | tail -n +6
cat /etc/apt/sources.list.d/armbian.sources 2>/dev/null
ls /etc/apt/sources.list.d/
ls -la /usr/share/keyrings/armbian*.gpg
tail -n 40 /var/log/apt/term.log
df -h / /boot
```

## 2. Causes and fixes

| Error | Cause | Fix |
|---|---|---|
| `dpkg was interrupted` | An upgrade stopped (power cut, closed SSH) | `sudo dpkg --configure -a`, then `sudo apt-get -f install`. |
| `Could not get lock /var/lib/dpkg/lock-frontend` | Another apt runs (unattended-upgrades, first-boot jobs, PackageKit) | Wait. Find it: `ps aux | grep -E 'apt|dpkg' | grep -v grep`. Do not delete lock files. |
| `unmet dependencies`, `held broken packages` | Mixed versions, held packages, foreign repositories | `apt-mark showhold`, `apt-cache policy <package>`, section 3. |
| `NO_PUBKEY` or `not signed` for apt.armbian.com | Old or missing Armbian key | Section 4. |
| `404 Not Found`, `Release file ... not valid yet` | Mirror out of sync, wrong clock | Retry later, `timedatectl` (clock must be right), section 5. |
| `No space left on device` | Full root or full `/boot` | `/usr/share/armbian-agent-skills/armbian-debug/references/storage.md`, section Full disk. |
| Kernel packages kept back | Hold set by armbian-config or `BSPFREEZE` | `sudo armbian-config --api module_armbian_firmware hold status; echo $?` (it prints nothing: `0` means on hold), then `unhold` if the user wants upgrades. |
| `dpkg: error processing package` | Script of that package failed | Read the lines above the error in `/var/log/apt/term.log`. |

Use `apt full-upgrade` for Armbian upgrades. Plain `apt upgrade` can keep back the new kernel.

## 3. Broken dependencies

1. `sudo dpkg --configure -a`
2. `sudo apt-get -f install` (show the user what it wants to change)
3. `apt-cache policy <package>` shows the versions and the repository of each one.
4. Packages from a third-party repository or a PPA can conflict. Read `/etc/apt/sources.list.d/`
   for the repositories. Packages that no repository has: `apt list --installed 2>/dev/null | grep ',local]'`.
5. Integrity of installed files: `sudo armbianmonitor -v` (`dpkg --verify`). Package `debsums` also works.

A release upgrade (for example bookworm to trixie) can break a board. Read
https://docs.armbian.com/getting-started/updating/ first, and make a backup.

## 4. Armbian repository and key

The image writes `/etc/apt/sources.list.d/armbian.sources`:

```
Types: deb
URIs: http://apt.armbian.com
Suites: <release>
Components: main <release>-utils <release>-desktop
Signed-By: /usr/share/keyrings/armbian-archive-keyring.gpg
```

`/usr/share/keyrings/armbian.gpg` is a link to the same key. Nightly images use
`beta.armbian.com` instead of `apt.armbian.com`. Switch between them with
`sudo armbian-config --api module_armbian_firmware repository <name>`. `<name>` is `stable` or `rolling`.

Install the key again (back up the old file first):

```
sudo cp -a /usr/share/keyrings/armbian-archive-keyring.gpg /usr/share/keyrings/armbian-archive-keyring.gpg.bak
t=$(mktemp -d)
wget -qO "$t/armbian.key" https://apt.armbian.com/armbian.key && gpg --dearmor -o "$t/armbian.gpg" "$t/armbian.key" &&
	gpg --show-keys "$t/armbian.gpg" &&
	sudo install -m 644 "$t/armbian.gpg" /usr/share/keyrings/armbian-archive-keyring.gpg
rm -r "$t"
sudo apt-get update
```

The keyring changes only if the download and the conversion pass. `gpg --show-keys` must print one Armbian key.

## 5. Mirror problems

`apt.armbian.com` redirects to a mirror near the user. A mirror can be out of sync for some hours.

- Show the redirect: `curl -sIL http://apt.armbian.com/dists/<release>/InRelease | grep -i '^location'`
- Retry `sudo apt-get update` later. If one mirror stays broken, report it in the forum.

Debian and Ubuntu sources are in `/etc/apt/sources.list.d/debian.sources` or
`/etc/apt/sources.list.d/ubuntu.sources`.

## Sources

- Updating: https://docs.armbian.com/getting-started/updating/
- Kernel and repository in armbian-config: https://docs.armbian.com/config/kernel/
- Debian apt: `man apt`, `man apt-get`, `man dpkg`, https://wiki.debian.org/Apt
- Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
