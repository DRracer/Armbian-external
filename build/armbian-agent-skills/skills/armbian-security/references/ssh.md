# SSH on Armbian

## How sshd reads its settings

- `/etc/ssh/sshd_config` has `Include /etc/ssh/sshd_config.d/*.conf` near the top.
- sshd reads the drop-ins in name order, before the rest of `sshd_config`.
- For most keywords, the first value wins. A later file cannot change a value that an earlier file set.
- Armbian files: `01-armbian-root-ssh.conf` (armbian-config and armbian-firstlogin, `PermitRootLogin`).
- Put agent settings in one drop-in, for example `/etc/ssh/sshd_config.d/10-agent.conf`.
- `Match` blocks can change values for some users or addresses.

Show the value that sshd uses:

```
sudo sshd -T | grep -iE '^(permitrootlogin|passwordauthentication|port) '
sudo sshd -T -C user=root,host=localhost,addr=127.0.0.1 | grep permitrootlogin
```

## Change procedure

1. Back up: `sudo cp -a /etc/ssh /root/ssh.bak.$(date +%F-%H%M)`.
2. Write the drop-in.
3. Check the syntax: `sudo sshd -t`. On an error, restore the backup. Do not restart.
4. Apply: `sudo systemctl reload ssh` (Debian, `ssh.service`).
   Ubuntu with `ssh.socket`: `sudo systemctl daemon-reload` and `sudo systemctl restart ssh.socket`.
   Open sessions stay open.
5. Ask the user to log in from a second terminal. Keep the first session until that works.

## Key login

On the user's computer: `ssh-keygen -t ed25519`, then `ssh-copy-id <user>@<host>`.

On the Armbian machine, by hand:

```
install -d -m 700 ~/.ssh
echo '<public key line>' >> ~/.ssh/authorized_keys
chmod 600 ~/.ssh/authorized_keys
```

A FIDO2 key can hold the SSH key: `sudo armbian-security-key enroll-ssh <user>`.

## Turn off password login

Only after a key login works for a user with `sudo`.

```
# /etc/ssh/sshd_config.d/10-agent.conf
PasswordAuthentication no
KbdInteractiveAuthentication no
```

Root with key only: `PermitRootLogin prohibit-password`. Use `module_ssh_root_login` for
`yes` or `no`: `sudo armbian-config --api module_ssh_root_login disable`.
If `01-armbian-root-ssh.conf` exists, change the line in that file: its value wins over `10-agent.conf`.
Check: `sudo sshd -T | grep permitrootlogin`.

## Change the port

```
# /etc/ssh/sshd_config.d/10-agent.conf
Port 2222
```

- Open the new port in the firewall first. Keep port 22 open until the new port works.
- Ubuntu with `ssh.socket`: a generator reads `Port` and changes the socket after `daemon-reload`.
- Check: `sudo ss -tlnp | grep ssh`.

## Other settings

| Setting | Effect |
|---|---|
| `AllowUsers alice bob` | Only these users can log in. Missing your own user locks you out. |
| `MaxAuthTries 3` | Fewer password tries per connection |
| `X11Forwarding no` | No X11 forwarding |

## Logs

```
sudo journalctl -u ssh -n 50
sudo journalctl _COMM=sshd -g 'Accepted|Failed' --since today
```

Reference: `man sshd_config`, https://wiki.archlinux.org/title/OpenSSH
