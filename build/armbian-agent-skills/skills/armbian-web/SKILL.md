---
name: armbian-web
description: Web servers, reverse proxies and TLS on Armbian - nginx, Caddy, Let's Encrypt certificates with certbot, the SWAG container (armbian-config), dynamic DNS (ddclient), expose a self-hosted app safely to the LAN or internet, PHP with php-fpm, MariaDB and PostgreSQL (packages or armbian-config containers), web apps such as Nextcloud and Ghost. Use when the user asks to host a website, put an app behind a domain or HTTPS, get a certificate, fix "502 Bad Gateway" or certificate errors, open a service to the internet, or set up PHP or a database.
---

# Armbian web hosting

Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.
Ask before you open a port to the internet, change firewall rules, remove a site or delete a database.

## 1. State of this machine

```
sudo ss -tlnp | grep -E ':(80|443|8080|8443)\b'     # what listens on web ports
systemctl is-active nginx caddy apache2 2>/dev/null
sudo docker ps --format '{{.Names}} {{.Ports}}' 2>/dev/null
hostname -I                                          # LAN addresses
curl -sI http://localhost/ | head -3
```

Only one program can listen on port 80 and on port 443. Pi-hole, AdGuard Home and SWAG
containers from armbian-config can use them too.

## 2. Choose a web server

| Need | Choice |
|---|---|
| Reverse proxy with automatic HTTPS, short config | Caddy (package `caddy`) |
| Static site, PHP, many sites, fine control | nginx (package `nginx`) + certbot |
| Everything in containers, Let's Encrypt and ready proxy configs | SWAG container: `module_swag` (see the reference in section 5) |

Both packages come from Debian or Ubuntu. Versions differ between releases: check `nginx -v`, `caddy version`.

## 3. Expose an app safely

Rules, in this order:

1. The app listens on `127.0.0.1` only (container: `-p 127.0.0.1:<port>:<port>`).
2. A reverse proxy on ports 80 and 443 forwards to it, with TLS.
3. The firewall allows only 80, 443 and SSH. See `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.
   Docker published ports bypass ufw: see `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`, section 8.
4. Admin interfaces (Portainer, Cockpit, phpMyAdmin, databases) stay on the LAN or behind a VPN.
   VPN options (WireGuard, ZeroTier): `/usr/share/armbian-agent-skills/armbian-network/SKILL.md`.

To reach the board from the internet, the user also needs:

- a public IPv4 address, or IPv6, on the router. Carrier-grade NAT (CGNAT) blocks incoming connections: use a VPN or tunnel then.
- port forwarding of TCP 80 and 443 on the router to the board,
- a domain name that points to the public address. A changing address needs dynamic DNS (section 7).

Ask the user before any of these steps. Do not change the router yourself.

## 4. Caddy reverse proxy

File: `/etc/caddy/Caddyfile`. Caddy gets and renews Let's Encrypt certificates by itself
when the domain points to this machine and ports 80 and 443 are reachable.

```
app.example.org {
    reverse_proxy 127.0.0.1:8096
}

:8080 {
    root * /var/www/html
    file_server
}
```

```
sudo apt install caddy
sudoedit /etc/caddy/Caddyfile
caddy fmt --overwrite /etc/caddy/Caddyfile    # formats; run as the file owner or with sudo
caddy validate --config /etc/caddy/Caddyfile
sudo systemctl reload caddy
journalctl -u caddy -b --no-pager | tail -30
```

LAN only, no public domain: use `tls internal` in the site block. Browsers then warn about the certificate.

## 5. nginx and certbot

Config: one file per site in `/etc/nginx/sites-available/`, a link in `/etc/nginx/sites-enabled/`.

```
sudo apt install nginx
sudoedit /etc/nginx/sites-available/app
sudo ln -s /etc/nginx/sites-available/app /etc/nginx/sites-enabled/app
sudo nginx -t
sudo systemctl reload nginx
```

Reverse proxy site (`/etc/nginx/sites-available/app`):

```
server {
    listen 80;
    server_name app.example.org;
    location / {
        proxy_pass http://127.0.0.1:8096;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
    }
}
```

The `Upgrade` lines are for WebSocket apps (Home Assistant, code-server, Jellyfin).

Certificate from Let's Encrypt. The domain must point to this machine, port 80 must be reachable:

```
sudo apt install certbot python3-certbot-nginx
sudo certbot --nginx -d app.example.org
sudo certbot certificates
sudo certbot renew --dry-run
systemctl list-timers certbot.timer
```

certbot asks for an e-mail address and the terms of service: the user answers them.
`certbot.timer` renews the certificates.

For PHP sites, more nginx examples and the SWAG container, read
`/usr/share/armbian-agent-skills/armbian-web/references/nginx-php-swag.md`.

## 6. Common errors

| Error | Check |
|---|---|
| `502 Bad Gateway` | The app behind the proxy does not run or uses another port: `curl -I http://127.0.0.1:<port>`, `sudo ss -tlnp` |
| `bind() to 0.0.0.0:80 failed (98: Address already in use)` | Another program has the port: `sudo ss -tlnp 'sport = :80'` |
| certbot "Timeout during connect" or "unauthorized" | DNS does not point here, router forwards no port 80, or CGNAT. `dig +short app.example.org` (package `bind9-dnsutils`), compare with the public address. |
| Browser warns about the certificate | Self-signed or `tls internal` certificate, or wrong `server_name`. |
| Site works on LAN, not from outside | Port forwarding, firewall, CGNAT. Test from a phone on mobile data. |
| App redirects to `http://` or wrong host | Set the app's public URL; send `X-Forwarded-Proto` and `Host`. |

Logs: `/var/log/nginx/error.log`, `journalctl -u nginx -b`, `journalctl -u caddy -b`.

## 7. Dynamic DNS

The public address of a home connection can change. A dynamic DNS service maps a name to it.

- Package `ddclient`. Config: `/etc/ddclient.conf`. The package asks for the provider at install.
  Option names differ between versions: check `man ddclient` or `/usr/share/doc/ddclient/` first.
- Many providers (DuckDNS, deSEC, Cloudflare) also give a URL that a cron job or systemd timer calls.
- The public address: `curl -s https://ifconfig.me`. Compare it with the router WAN address to detect CGNAT.

## 8. PHP and databases

| Need | Packages (Debian/Ubuntu) | armbian-config container |
|---|---|---|
| PHP for nginx | `php-fpm` (PHP 8.4 trixie, 8.3 noble, 8.5 resolute) | - |
| MariaDB | `mariadb-server`, then `sudo mariadb-secure-installation` | `module_mariadb` (port 3307) |
| MySQL | - | `module_mysql` (port 3306) |
| PostgreSQL | `postgresql` (17 trixie, 16 noble, 18 resolute) | `module_postgres` (port 5432) |
| Redis | `redis-server` | `module_redis` (localhost only) |
| Web admin for MariaDB/MySQL | - | `module_phpmyadmin` (port 8071) |

The armbian-config database containers start with the user, password and database `armbian`.
Change the passwords before any use. Do not publish database ports to the internet.
Ports and data folders: `/usr/share/armbian-agent-skills/armbian-containers/references/apps.md`.

Database basics with the packages:

```
f=$(mktemp --suffix=.sql); echo "$f"  # a new file, mode 600: write the SQL below into it
sudo mariadb < "$f"; rm -f "$f"
sudo -u postgres createuser --pwprompt app
sudo -u postgres createdb -O app app
```

SQL for that file. The password stays in a file with mode 600, not on a command line:

```
CREATE DATABASE app;
CREATE USER 'app'@'localhost' IDENTIFIED BY '<password>';
GRANT ALL ON app.* TO 'app'@'localhost';
```

The user chooses the passwords. Backups, readable by root or `postgres` only:

```
sudo sh -c 'umask 077; f=$(mktemp /root/all-mariadb.XXXXXX) && { mariadb-dump --all-databases > "$f" && mv "$f" /root/all-mariadb.sql || { rm -f "$f"; exit 1; }; }'
sudo -u postgres sh -c 'umask 077; f=$(mktemp /var/lib/postgresql/all-postgres.XXXXXX) && { pg_dumpall > "$f" && mv "$f" /var/lib/postgresql/all-postgres.sql || { rm -f "$f"; exit 1; }; }'
```

Each dump goes to a new file with mode 600. It replaces the old dump only when the dump passes. A failed dump removes its file.

## 9. Web apps from armbian-config

Nextcloud (`module_nextcloud`, HTTPS port 1443), Ghost (`module_ghost`, port 9190), HedgeDoc (`module_hedgedoc`),
Shlink (`module_shlink`), and more. Install, ports and data:
`/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.
To put one behind a domain: keep its port on the LAN, add a Caddy or nginx site that proxies to it.

Small boards: a web app with a database needs 1 GB RAM or more. Put the database on SSD or NVMe, not on the SD card.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `software/swag.md`, `software/web-hosting.md`, `software/nextcloud.md`, `software/ghost.md`, `software/database.md`, `software/mariadb.md`, `software/postgresql.md`
- Forum: https://forum.armbian.com/forum/203-software-applications-userspace/
- nginx: https://nginx.org/en/docs/, Debian wiki: https://wiki.debian.org/Nginx
- Caddy: https://caddyserver.com/docs/
- certbot: https://eff-certbot.readthedocs.io, Let's Encrypt: https://letsencrypt.org/docs/
- SWAG: https://docs.linuxserver.io/general/swag/
- PHP-FPM on Debian: https://wiki.debian.org/PHP, MariaDB: https://mariadb.com/kb/en/documentation/, PostgreSQL: https://www.postgresql.org/docs/
