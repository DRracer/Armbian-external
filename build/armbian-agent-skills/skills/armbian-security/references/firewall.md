# Firewall and fail2ban on Armbian

Armbian activates no firewall. A wrong rule can lock out SSH. Ask the user before each change.

## Before a change

1. List the services that must stay reachable: `sudo ss -tulpn`.
2. Find the SSH port: `sudo sshd -T | grep '^port '`.
3. Check for rules from other tools: `sudo nft list ruleset 2>/dev/null; sudo iptables -S`.
   Docker, libvirt and the Armbian Wi-Fi access point add rules.
4. Remote machine: ask the user for a way back, for example a local screen or a serial console.

## ufw

```
sudo apt install ufw
sudo ufw default deny incoming
sudo ufw default allow outgoing
sudo ufw allow 22/tcp                 # use the SSH port of this machine
sudo ufw allow from 192.168.1.0/24 to any port 445 proto tcp
sudo systemd-run --on-active=300 ufw disable      # safety net, ufw inactive before: turns it off again after 5 minutes
sudo ufw --force enable
sudo ufw status verbose
```

- Add the SSH rule before `enable`.
- The safety net must start before `enable`, as in the block. Ask the user to test a new SSH login.
- If `sudo ufw status` shows `Status: active` before the change, the safety net must restore the old rules, not turn
  the firewall off. Back up first, and use this safety net in place of the `ufw disable` line, before the first new rule:
  `b=$(sudo mktemp -d /root/ufw.bak.XXXXXX) && sudo cp -a /etc/ufw/. "$b/" && sudo systemd-run --on-active=300 sh -c "cp -a $b/. /etc/ufw/ && ufw reload"`.
  When it works, stop the timer: find it with `systemctl list-timers 'run-*'`, then `sudo systemctl stop <timer>`.
- `ufw enable` without `--force` asks a question. The agent shell cannot answer it.
- `sudo ufw limit 22/tcp` blocks an address with many new connections in a short time.
- Delete a rule: `sudo ufw status numbered`, then `sudo ufw delete <number>`.
- Turn off: `sudo ufw disable`.
- IPv6 rules: `IPV6=yes` in `/etc/default/ufw` (the default).

## nftables

```
sudo apt install nftables
```

The package installs `/etc/nftables.conf` with empty chains. `nftables.service` loads it at boot.

Example input policy. It keeps SSH, ping and answers to own connections:

```
#!/usr/sbin/nft -f
flush ruleset
table inet filter {
	chain input {
		type filter hook input priority filter; policy drop;
		ct state established,related accept
		iif lo accept
		meta l4proto { icmp, icmpv6 } accept
		tcp dport 22 accept
	}
	chain forward {
		type filter hook forward priority filter; policy accept;
	}
	chain output {
		type filter hook output priority filter;
	}
}
```

1. Check: `sudo nft -c -f /etc/nftables.conf`.
2. Safety net: save the rules of now in a new file, check the file, and start a timer that loads it:
   `sudo sh -c 'umask 077; f=$(mktemp /root/nft-before.XXXXXX); { echo "flush ruleset"; nft list ruleset; } > "$f"; nft -c -f "$f" && systemd-run --on-active=300 nft -f "$f"'`.
   The file starts with `flush ruleset`: `nft -f` replaces the rules in one transaction, or changes nothing.
3. Load: `sudo nft -f /etc/nftables.conf`. Ask the user to test a new SSH login.
4. Works: stop the timer. Find it with `systemctl list-timers 'run-*'`, then `sudo systemctl stop <timer>`.
5. Enable at boot: `sudo systemctl enable nftables`.

`flush ruleset` also removes rules of Docker and other tools. Restart those services after a load.

## fail2ban

fail2ban blocks addresses after failed logins. On Debian and Ubuntu, the `sshd` jail is on by default.
It reads the systemd journal and blocks with nftables.

Armbian does not install recommended packages. Install `nftables` with it:

```
sudo apt install fail2ban nftables
sudo systemctl enable --now fail2ban
sudo fail2ban-client status
sudo fail2ban-client status sshd
sudo fail2ban-client unban <ip>
```

Local settings go to `/etc/fail2ban/jail.d/<name>.local`, not to `jail.conf`.
Add the user's own network to `ignoreip` so that a typing error does not block the user.

## Sources

- `man ufw`, https://wiki.archlinux.org/title/Uncomplicated_Firewall
- `man nft`, https://wiki.debian.org/nftables
- https://github.com/fail2ban/fail2ban/wiki
