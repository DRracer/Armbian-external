---
name: armbian-containers
description: Containers on Armbian - install Docker with armbian-config, docker compose, Portainer, the armbian-config container apps (Jellyfin, Nextcloud, Pi-hole, Home Assistant, Immich and many more) with their ports and data folders, Podman, arm64 and armhf image problems (exec format error, --platform), volumes and data paths, container updates, logs, memory and CPU limits on small boards, Proxmox VE. Use when the user asks to install or fix Docker, run a container or a self-hosted app, asks why a container does not start, which port an app uses, or how to update or remove a container.
---

# Armbian containers

Read-only checks first. Then the change. Then check the result.
Root: run `sudo -n true` first. If it fails, show the command and ask the user to run it.
Ask before you remove a container with its data (`purge`, `docker volume rm`, `docker system prune -a`).

## 1. State of this machine

```
command -v docker podman
systemctl is-active docker
docker version --format '{{.Server.Version}}' 2>/dev/null || sudo docker version
sudo docker ps -a --format 'table {{.Names}}\t{{.Image}}\t{{.Status}}\t{{.Ports}}'
docker compose version
uname -m                       # aarch64, armv7l, x86_64, riscv64
```

If `docker` without `sudo` fails with "permission denied ... docker.sock", the user is not in the
group `docker` yet, or did not log in again after the install. Use `sudo docker` until then.
Membership in `docker` gives root access to the machine. Tell the user.

## 2. Install Docker the Armbian way

```
sudo armbian-config --api module_docker install
sudo armbian-config --api module_docker status          # exit code 0: Docker works
```

What it does:

| Release | Packages |
|---|---|
| Debian (bookworm, trixie) | Docker repository `download.docker.com`: `docker-ce`, `docker-ce-cli`, `containerd.io`, `docker-buildx-plugin`, `docker-compose-plugin` |
| Ubuntu (noble, resolute) | Ubuntu packages: `docker.io`, `docker-buildx`, `docker-compose` |

- It adds the calling user (`SUDO_USER`) to the group `docker`.
- It creates the Docker network `lsio`. The armbian-config container apps use it.
- `module_docker remove` removes the packages and keeps images and data.
  `module_docker purge` also deletes `/var/lib/docker` and `/var/lib/containerd`: all images, containers and volumes. Ask first.

Use `docker compose` (with a space): the compose plugin. On Ubuntu noble the package `docker-compose` is the old v1, without the plugin.
If `docker compose version` fails there, run `sudo apt install docker-compose-v2`.

## 3. armbian-config container apps

armbian-config installs many self-hosted apps as containers. Each app is one module with
`install`, `remove`, `purge`, `status`. The catalog lists all modules and commands:

```
grep -iE 'container|docker' /usr/share/armbian-agent-skills/armbian/references/modules.tsv | cut -f1,3 | sort -u
grep -P '^module_jellyfin\t' /usr/share/armbian-agent-skills/armbian/references/modules.tsv
```

The installed armbian-config can be newer than the catalog. Check it too:
`grep -ho '\["module_[a-z0-9_-]*,desc"\]="[^"]*"' /usr/lib/armbian-config/*.sh`.

Common facts of these apps:

- Data folder: `/armbian/<app>/` (for example `/armbian/jellyfin/config`). `remove` keeps it.
  `purge` deletes the whole folder, with the user data in it (Jellyfin: only `config`).
- Container name: the app name, for example `jellyfin`, `portainer`, `pihole`.
- They run as the user who called `sudo` (`PUID`/`PGID`) with the time zone of the host.
- They restart at boot (`--restart always` or `unless-stopped`).
- Ports are published on all network interfaces. Docker rules come before ufw rules:
  a ufw rule does not block a published port. See section 8.
- Some modules ask questions in dialog boxes (for example `module_swag`, `module_duplicati`). The user runs those in a terminal.

Ports, data paths and default passwords of the common apps:
`/usr/share/armbian-agent-skills/armbian-containers/references/apps.md`.

Update an armbian-config app. The data folder stays:

```
sudo armbian-config --api module_jellyfin remove
sudo armbian-config --api module_jellyfin install
```

`install` pulls the newest image of the tag. The module `module_watchtower` only removes an old Watchtower install.

## 4. Your own containers with compose

Keep each app in its own folder with a `compose.yaml`:

```
services:
  app:
    image: nginx:stable
    restart: unless-stopped
    ports:
      - "127.0.0.1:8080:80"          # localhost only (Docker Engine 28.0.0 or newer); a reverse proxy publishes it
    volumes:
      - ./data:/usr/share/nginx/html
    mem_limit: 256m
```

```
docker compose up -d
docker compose ps
docker compose logs -f --tail 100
docker compose pull && docker compose up -d      # update
docker compose down                              # stop and remove containers, keep ./data
```

## 5. Architecture: "exec format error"

The image has no build for this CPU. Check:

```
uname -m
docker image inspect --format '{{.Os}}/{{.Architecture}}{{if .Variant}}/{{.Variant}}{{end}}' <image>
docker manifest inspect <image> | grep -A2 '"platform"'
```

| `uname -m` | Docker platform |
|---|---|
| `aarch64` | `linux/arm64` |
| `armv7l` | `linux/arm/v7` (armhf). Many images have no build for it. |
| `x86_64` | `linux/amd64` |
| `riscv64` | `linux/riscv64`. Few images. |

Fix, in this order:

1. Use another tag or image that has a build for this platform.
2. Emulation, slow: `sudo apt install qemu-user-binfmt`, then `docker run --platform linux/amd64 <image>`.
   Use it for tests, not for services.

A 64-bit kernel with a 32-bit user space (armhf image on arm64 board): check `dpkg --print-architecture`.

## 6. Storage, logs and limits on small boards

- Images and volumes are in `/var/lib/docker`. On an SD card they wear it and fill it.
  Check: `sudo docker system df`. Move data to a disk (see `references/apps.md`, section "Move Docker data").
- Docker storage must not be on an overlay root (`module_overlayfs`). Containers then fail with "overlay ... invalid argument".
- Log size: the default `json-file` log grows without limit. Limit it in `/etc/docker/daemon.json`:

```
{ "log-driver": "json-file", "log-opts": { "max-size": "10m", "max-file": "3" } }
```

  Then `sudo systemctl restart docker`. The limit applies to new containers.
- Memory and CPU limit: `docker run --memory 512m --cpus 1.5 ...`, or `docker update --memory 512m --memory-swap 1g <name>`.
- Memory limits need the memory cgroup. Armbian U-Boot boards enable it with `docker_optimizations=on` in
  `/boot/armbianEnv.txt` (default). Check: `docker info 2>&1 | grep -i warning`.
- Usage now: `docker stats --no-stream`.
- Clean up unused images: `docker image prune`. `docker system prune -a --volumes` deletes much more: ask first.

## 7. A container does not start

```
sudo docker ps -a --filter name=<name>
sudo docker logs --tail 100 <name>
sudo docker inspect --format '{{.State.Status}} {{.State.ExitCode}} {{.State.Error}}' <name>
sudo journalctl -u docker -b --no-pager | tail -50
sudo ss -tlnp | grep <port>              # port used by another service?
```

| Message | Cause |
|---|---|
| `exec format error` | Wrong architecture. Section 5. |
| `port is already allocated`, `address already in use` | Another container or service uses the port. |
| `permission denied` on a volume | Folder owner does not match `PUID`/`PGID`. `sudo chown -R <uid>:<gid> /armbian/<app>` |
| `no space left on device` | Disk full. `sudo docker system df`, `df -h /var/lib/docker` |
| Exit code 137 | Out of memory. `dmesg | grep -i oom`. Lower memory use or add a limit and zram. |

Machine-wide problems: `/usr/share/armbian-agent-skills/armbian-debug/SKILL.md`.

## 8. Expose apps safely

- Bind admin interfaces to `127.0.0.1` and put a reverse proxy with TLS in front:
  `/usr/share/armbian-agent-skills/armbian-web/SKILL.md`.
- Docker writes its own iptables rules. A published port is open, also when ufw denies it.
  Publish on `127.0.0.1:<port>` or on a LAN address only. Firewall details:
  `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.
- Do not mount `/var/run/docker.sock` into a container that faces the internet. It gives root on the host.

## 9. Podman

Podman runs containers without a daemon, also as a normal user. Package `podman` (and `podman-compose`).

```
sudo apt install podman
podman run --rm docker.io/library/alpine uname -m
```

- Use full image names (`docker.io/library/nginx`). Short names can prompt for a registry.
- Rootless containers cannot publish ports below 1024 by default.
- armbian-config apps need Docker, not Podman. Do not install both for the same app.

## 10. Proxmox VE, Home Assistant, test VMs

- Proxmox VE: `sudo armbian-config --api module_proxmox install`. Debian trixie only, amd64 or arm64.
  It keeps the Armbian kernel, adds the Proxmox repository and installs ZFS. Web interface: `https://<ip>:8006`, user `root`.
  The hostname must resolve to a LAN address. The install asks in dialog boxes: the user runs it in a terminal.
- Home Assistant Supervised: `sudo armbian-config --api module_haos install`. Port 8123.
  It installs Docker, switches netplan to NetworkManager (the network connection can drop), and adds AppArmor
  options to the kernel command line. A reboot follows. Ask first.
- Armbian test VMs on x86 with KVM: `module_armbian_kvmtest`. For developers. Read its help in the catalog first.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `software/docker.md`, `software/portainer.md`, `software/containers.md`, `software/<app>.md`, `software/proxmox-ve.md`, `software/home-assistant.md`
- Forum: https://forum.armbian.com/forum/203-software-applications-userspace/
- Docker: https://docs.docker.com/engine/, https://docs.docker.com/compose/, https://docs.docker.com/engine/network/packet-filtering-firewalls/
- Podman: https://docs.podman.io
- LinuxServer images (most armbian-config apps): https://docs.linuxserver.io
