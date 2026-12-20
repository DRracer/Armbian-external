# armbian-config container apps: ports, data, passwords

The full list of modules and commands is generated weekly:
`/usr/share/armbian-agent-skills/armbian/references/modules.tsv`. This page adds facts that the
list does not have, for the common apps. Values come from the armbian-config modules. A newer
armbian-config can change them. Check the installed module when a value matters:

```
sed -n '/^function module_<app> *()/,/^}/p' /usr/lib/armbian-config/*.sh | grep -- '-p \|-v \|-e \|base_dir='
sudo docker port <container>
sudo docker inspect --format '{{range .Mounts}}{{.Source}} -> {{.Destination}}{{"\n"}}{{end}}' <container>
```

Data folder base: `/armbian/`. Ports are host ports, open on all interfaces unless the table says otherwise.

## Categories

| Category | Example modules |
|---|---|
| Container management | `module_docker`, `module_portainer`, `module_dozzle` |
| Media | `module_jellyfin`, `module_embyserver`, `module_navidrome`, `module_immich` |
| Files and sync | `module_nextcloud`, `module_owncloud`, `module_syncthing`, `module_filebrowser` |
| DNS and ad blocking | `module_pi_hole`, `module_adguardhome`, `module_unbound` |
| Monitoring | `module_netdata`, `module_uptimekuma`, `module_grafana`, `module_prometheus` |
| Home automation | `module_haos`, `module_openhab`, `module_domoticz`, `module_evcc` |
| Databases | `module_mariadb`, `module_mysql`, `module_postgres`, `module_redis`, `module_phpmyadmin` |
| Web hosting | `module_swag`, `module_ghost`, `module_hedgedoc`, `module_shlink` |
| Downloaders | `module_qbittorrent`, `module_transmission`, `module_sonarr`, `module_radarr` |
| Development | `module_code-server` |
| Backup | `module_duplicati` |

## Common apps

| Module | Container | Host port | Data in `/armbian/` | Notes |
|---|---|---|---|---|
| `module_portainer` | `portainer` | 9000 (HTTP), 9443 (HTTPS), 8000 | `portainer/data` | Has the Docker socket: root on the host. |
| `module_dozzle` | `dozzle` | 8888 | - | Live container logs. Has the Docker socket. |
| `module_jellyfin` | `jellyfin` | 8096, 8920, 7359/udp, 1900/udp | `jellyfin/config`, `movies`, `tvseries`, `music`, `books` | Hardware video decode on RK3588, BCM2711, x86. |
| `module_embyserver` | `emby` | 8091 | `emby/` | |
| `module_immich` | `immich` | 8077 | `immich/photos`, `config`, `libraries` | Also starts PostgreSQL and Redis containers. |
| `module_nextcloud` | `nextcloud` | 1443 (HTTPS) | `nextcloud/config`, `data` | Self-signed certificate. |
| `module_syncthing` | `syncthing` | 8884 (web), 22000, 21027/udp | `syncthing/config`, `data1`, `data2` | |
| `module_filebrowser` | `filebrowser` | 8095 | `filebrowser/srv`, `database` | |
| `module_pi_hole` | `pihole` | 53, 53/udp, 8811 (web) | `pihole/etc-pihole` | New admin password: `module_pi_hole password` (dialog box). Port 53 must be free (`systemd-resolved` stub). |
| `module_adguardhome` | `adguardhome` | 3000 (setup), host network | `adguardhome/confdir`, `workdir` | Uses ports 53, 80, 443 of the host. |
| `module_netdata` | `netdata` | 19999, host network | `netdata/` | |
| `module_uptimekuma` | `uptime-kuma` | 3001 | `uptimekuma/` | |
| `module_grafana` | `grafana` | 3022 | `grafana/` | |
| `module_haos` | Home Assistant Supervised | 8123 | `haos/` | Not a plain container. See the SKILL.md, section 10. |
| `module_mariadb` | `mariadb` | 3307 | `mariadb/` | Default user, password, database: `armbian`. Change them. |
| `module_mysql` | `mysql` | 3306 | `mysql/` | Default passwords `armbian`. Change them. |
| `module_postgres` | `postgres` | 5432 | `postgres/postgres/data` | Default user, password, database: `armbian`. |
| `module_redis` | `redis` | 6379 on 127.0.0.1 and the Docker bridge only | `redis/data` | No password. |
| `module_phpmyadmin` | `phpmyadmin` | 8071 | `phpmyadmin/config` | |
| `module_ghost` | `ghost` | 9190 | `ghost/` | Needs MySQL. Default MySQL user and password `armbian`. |
| `module_swag` | `swag` | 80, 443 | `swag/config` | Asks for a domain. Changes the hostname. See the `armbian-web` skill. |
| `module_duplicati` | `duplicati` | 8200 | `duplicati/config`, `backups` | Reads the whole root as `/source`. |
| `module_code-server` | `code-server` | 8443 | `code-server/config` | |
| `module_qbittorrent` | `qbittorrent` | 8090, 6881 | `qbittorrent/config`, `downloads` | First password: `sudo docker logs qbittorrent`. |
| `module_transmission` | `transmission` | 9091, 51413 | `transmission/config`, `downloads` | |
| `module_wireguard` | `wireguard` | 51820/udp | `wireguard/config` | VPN. See the `armbian-network` skill. |

Not containers: `module_cockpit` (packages, port 9890), `module_webmin` (port 10000), `module_omv`
(OpenMediaVault, port 80), `module_plexmediaserver` (Plex repository, port 32400).

Default passwords in this table are public. Tell the user to change them, and do not publish these ports to the internet.

## Logs and shell of an app

```
sudo docker logs --tail 100 -f <container>
sudo docker exec -it <container> sh
sudo docker restart <container>
```

## Move Docker data to another disk

Ask first. Containers stop during the move.

1. Mount the target disk with its UUID in `/etc/fstab` (see the `armbian-storage` skill). Not on an overlay root.
2. Find the storage paths: `sudo docker info --format '{{.DockerRootDir}} {{.Driver}}'`.
3. Stop and copy the detected root. Continue only when the command prints `copy OK`:

```
root=$(sudo docker info --format '{{.DockerRootDir}}')
[ -n "$root" ] && [ "$root" != / ] && sudo test -d "$root" &&
	sudo systemctl stop docker docker.socket containerd &&
	sudo rsync -aHAX "$root/" /mnt/data/docker/ && echo "copy OK"
```

An empty `root` means that `docker info` failed. The checks then stop the command before it copies anything.

4. Set the new path in `/etc/docker/daemon.json` (keep other keys in the file):

```
{ "data-root": "/mnt/data/docker" }
```

5. If `Driver` is `overlayfs` (containerd image store), images are in `/var/lib/containerd`.
   Copy it too and set `root` in `/etc/containerd/config.toml`. Check with `containerd config dump | grep '^root'`.
6. Start and check:

```
sudo systemctl start containerd docker
sudo docker info --format '{{.DockerRootDir}}'
sudo docker ps -a
```

Remove the old folder only after the user confirms that the apps work. Ask first.

App data in `/armbian/` is a separate folder. To move it, stop the containers, copy it, and bind-mount
the new place on `/armbian` in `/etc/fstab` (`/mnt/data/armbian /armbian none bind,nofail 0 0`).

Docker must not start without that mount. If it does, the apps write to the old folder, and the
mount hides those files later. Make Docker need the mount:

```
sudo mkdir -p /etc/systemd/system/docker.service.d
printf '[Unit]\nRequiresMountsFor=/armbian\n' | sudo tee /etc/systemd/system/docker.service.d/armbian-data.conf
sudo systemctl daemon-reload
```

With `nofail`, the board still boots when the disk is absent. Docker then stays stopped.
