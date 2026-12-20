---
name: armbian-security
description: Secure an Armbian machine - SSH keys and sshd_config.d drop-ins, root login and password login over SSH, users and sudo, firewall with ufw or nftables, fail2ban, automatic security updates (unattended-upgrades through armbian-config), the Armbian APT repositories and signing key, kernel package hold, open ports, AppArmor, file permissions, encrypted root (LUKS), FIDO2 security keys (YubiKey) with armbian-security-key, two-factor login. Use when the user asks to harden the system, close or open ports, disable password or root login, add a user, enable automatic updates, check for intruders, or encrypt the disk.
---

# Armbian security

Most security changes can lock the user out. Check first, change one thing, check again.

## Rules

- Run `sudo -n true` first. If it fails, show the command and ask the user to run it.
- Ask before: firewall changes, SSH changes, removing users or packages, disk encryption.
- Before an SSH or firewall change on a remote machine: keep the current session open.
  Ask the user to test a new login in a second session before you close anything.
- Never show private keys, passwords or recovery keys unless the user asks.
- Never upload keys or logs.

## Step 1: read the current state

```
cat /etc/armbian-release | grep -E 'BOARD=|BRANCH|VERSION|IMAGE_TYPE'
sudo ss -tulpn
sudo sshd -T | grep -E '^(port|permitrootlogin|passwordauthentication|pubkeyauthentication|kbdinteractiveauthentication) '
ls /etc/ssh/sshd_config.d/
getent group sudo
systemctl is-active ufw nftables fail2ban 2>/dev/null
sudo iptables -S 2>/dev/null | head
apt-mark showhold
```

## Facts about Armbian images

| Item | Default |
|---|---|
| SSH server | `openssh-server` installed and on. The image sets `PermitRootLogin yes`. |
| First login | `armbian-firstlogin` asks for a root password and creates the first user. That user is in group `sudo`. |
| Firewall | None active. `ufw`, `nftables` and `fail2ban` are not installed. Standard images have `iptables`. |
| Automatic updates | Off. `unattended-upgrades` is installed on standard images, but Armbian removes its configuration. |
| APT | `/etc/apt/apt.conf.d/71-armbian-no-recommends`: apt does not install recommended packages. |
| AppArmor | Check `cat /sys/kernel/security/lsm`. Without `apparmor` in the list, the kernel does not use AppArmor. |
| Login with a FIDO2 key | `libpam-u2f` and `fido2-tools` are installed. `armbian-security-key` configures them. |

SSH service name: `ssh`. Ubuntu noble and newer start sshd through `ssh.socket`.
Check with `systemctl is-active ssh.socket ssh.service`.

## SSH

Root login over SSH, with armbian-config:

```
sudo armbian-config --api module_ssh_root_login allowed;  echo $?   # 0: root can log in
sudo armbian-config --api module_ssh_root_login password; echo $?   # 0: root can log in with a password
sudo armbian-config --api module_ssh_root_login disable              # PermitRootLogin no
sudo armbian-config --api module_ssh_root_login enable               # PermitRootLogin yes
```

The module writes `/etc/ssh/sshd_config.d/01-armbian-root-ssh.conf`, checks `sshd -t`,
restarts `ssh` and checks the result. Before `disable`, make sure a normal user can log in and use `sudo`.

For keys, password login, port change and the drop-in order, read
`/usr/share/armbian-agent-skills/armbian-security/references/ssh.md`.

## Users and sudo

```
sudo useradd -m -s /bin/bash <name>
sudo passwd <name>          # the user types the password
sudo usermod -aG sudo <name>
sudo passwd -l <name>       # lock the password
sudo userdel <name>         # ask first; -r also deletes the home directory
```

`adduser` and `deluser` do the same with questions. Minimal images can lack the `adduser` package.

- Sudo rules: one file in `/etc/sudoers.d/`, mode `440`. Check it: `sudo visudo -cf /etc/sudoers.d/<file>`.
  A broken sudoers file blocks `sudo` for all users.
- Users with a login shell: `getent passwd | awk -F: '$7 !~ /(nologin|false)$/'`.
- Failed logins: `sudo journalctl -u ssh -g 'Failed|Invalid' --since today`. On Ubuntu with `ssh.socket`, also check `journalctl _COMM=sshd -g Failed`.

## Firewall

No firewall is active after install. Choose one tool:

| Tool | Package | For |
|---|---|---|
| ufw | `ufw` | Simple rules: allow SSH, allow a port |
| nftables | `nftables` | Full rule sets in `/etc/nftables.conf` |

Docker and other container tools add their own rules. They can bypass ufw.
See `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.

For safe steps with ufw and nftables, and for fail2ban, read
`/usr/share/armbian-agent-skills/armbian-security/references/firewall.md`.

## Automatic updates

Armbian ships automatic updates off. armbian-config turns them on:

```
sudo armbian-config --api module_armbian_upgrades status; echo $?   # 0: package installed
sudo armbian-config --api module_armbian_upgrades install
sudo armbian-config --api module_armbian_upgrades remove
```

- `install` writes `/etc/apt/apt.conf.d/20-armbian-auto-upgrades` and `50-armbian-unattended-upgrades`.
- It installs updates from the Debian or Ubuntu release, `-updates` and `-security`, and from the armbian-config repository.
- It does not install packages from `apt.armbian.com` (kernel, board support packages). Update those with `apt` or `armbian-upgrade`.
- Automatic reboot is off. Option `Unattended-Upgrade::Automatic-Reboot` in `50-armbian-unattended-upgrades`.
- `configure` opens a dialog box. The user runs it in a terminal.
- Test: `sudo unattended-upgrade --dry-run -d`. Log: `/var/log/unattended-upgrades/`.

For manual updates and apt maintenance, see `/usr/share/armbian-agent-skills/armbian-services/SKILL.md`.

## APT repositories and keys

| File | Content |
|---|---|
| `/etc/apt/sources.list.d/armbian.sources` | `apt.armbian.com` (or a mirror; `beta.armbian.com` on nightly images), components `main`, `<release>-utils`, `<release>-desktop` |
| `/etc/apt/sources.list.d/armbian-config.sources` | `github.armbian.com/configng`, suite `stable` |
| `/etc/apt/sources.list.d/debian.sources` or `ubuntu.sources` | The distribution |
| `/usr/share/keyrings/armbian-archive-keyring.gpg` | Signing key of both Armbian repositories |

- Show all sources: `apt-cache policy | grep http | sort -u`.
- A third-party repository needs its own key in `/usr/share/keyrings/` and `Signed-By:`. Ask before you add one.

## Package holds

Kernel and board firmware packages:

```
sudo armbian-config --api module_armbian_firmware hold status; echo $?   # 0: held
sudo armbian-config --api module_armbian_firmware hold
sudo armbian-config --api module_armbian_firmware unhold
```

Other packages: `sudo apt-mark hold <pkg>`, `sudo apt-mark unhold <pkg>`, `apt-mark showhold`.
A held kernel gets no security fixes. Tell the user.

## Integrity and permissions

- Changed package files: `sudo debsums -c` (`debsums` is in every image). Also `sudo armbianmonitor -v`.
- Many changed files on an SD card often mean a failing card. See `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md`.
- Netplan files: mode `600`. SSH: `~/.ssh` mode `700`, `authorized_keys` mode `600`.
- World-writable files outside `/tmp`: `sudo find / -xdev -type f -perm -0002 -not -path '/proc/*' 2>/dev/null`.
- SUID files: `sudo find / -xdev -perm -4000 -type f 2>/dev/null`.

## Encrypted root and FIDO2 keys

`armbian-install --encrypt` installs with an encrypted root (LUKS). See `/usr/share/armbian-agent-skills/armbian/SKILL.md`.

`armbian-security-key` uses a FIDO2 key (for example a YubiKey):

| Command | Effect |
|---|---|
| `sudo armbian-security-key status` | JSON: keys present, users enrolled, disk state |
| `sudo armbian-security-key enroll-login <user>` | A key touch logs in on the local screen and confirms sudo. The password still works. Not for SSH. |
| `sudo armbian-security-key remove-login <user>` | Remove the login keys of the user |
| `sudo armbian-security-key enroll-ssh <user>` | An `ed25519-sk` SSH key on the security key |
| `sudo armbian-security-key enroll-disk` | The key unlocks the encrypted root at boot. Prints a recovery key. |
| `sudo armbian-security-key lock-on-removal on` | Removing the key locks all sessions. `off` turns it off. |

- Enroll commands need a key touch. The user must be at the machine.
- `enroll-disk` prints a recovery key. Tell the user to store it. Without it, a lost key means a lost disk.
- Images with automatic unlock share one LUKS key. `module_luks_rekey status` returns 0 when the root still uses it.
  `module_luks_rekey run` re-encrypts the root with new keys. It opens a dialog box: the user runs it.
  `module_luks_rekey progress` shows the progress in a message box: the user runs it too.

## Two-factor login with TOTP

Armbian has no command that configures TOTP for SSH. The package `libpam-google-authenticator` exists
on Debian and Ubuntu. A wrong PAM change locks out SSH. Do it only when the user asks,
and keep a root session open. For a local login, `armbian-security-key enroll-login` is simpler.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: https://docs.armbian.com/config/access/, https://docs.armbian.com/config/updates/, https://docs.armbian.com/config/user/
- Forum: https://forum.armbian.com/forum/23-using-armbian/
- OpenSSH: `man sshd_config`, https://wiki.archlinux.org/title/OpenSSH
- Firewall: https://wiki.archlinux.org/title/Uncomplicated_Firewall, https://wiki.debian.org/nftables, https://documentation.ubuntu.com/server/how-to/security/firewalls/
- fail2ban: https://github.com/fail2ban/fail2ban/wiki
- Automatic updates: https://wiki.debian.org/UnattendedUpgrades
