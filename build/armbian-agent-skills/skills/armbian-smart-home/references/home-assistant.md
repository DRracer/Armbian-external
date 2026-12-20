# Home Assistant on Armbian: three ways to install

Facts come from the armbian-config module `module_haos`, the build extension `applications-ha`
and the upstream documentation. The installed module can be newer: read `/usr/lib/armbian-config/*.sh`.

## Supervised with armbian-config

```
sudo armbian-config --api module_haos install
sudo armbian-config --api module_haos status; echo $?
```

What the install does. Tell the user and ask first:

- It installs Docker if absent, and the packages `homeassistant-supervised` and `os-agent` from the Armbian repository.
- It sets `renderer: NetworkManager` in `/etc/netplan/*.yaml` and runs `netplan apply`. The network connection can drop.
- It adds `apparmor=1 security=apparmor` to the kernel command line: a line `extraargs=` at the end of
  `/boot/armbianEnv.txt`, or `/boot/firmware/cmdline.txt` on a Raspberry Pi.
  Check `grep extraargs /boot/armbianEnv.txt` after the install. Merge two `extraargs=` lines into one.
- It adds `supervisor-fix.service`. That service restarts `hassio-supervisor` when the Supervisor reports "healthy: false".
- A reboot is necessary for AppArmor. Without a terminal the module does not reboot. Ask the user, then reboot.
- The first start downloads several containers. It can take many minutes.

Limits:

- Upstream ended support for the Supervised method with release 2025.12. Armbian keeps its packages and tests. Problems go to the Armbian forum.
- Upstream also ended 32-bit ARM builds. Do not start a new install on `armv7l`.
- The Supervisor manages the whole system. It can reset system settings that it does not expect. Use a board that has this one job.
- The module sets a generic machine type (`odroid-n2` on arm64, `generic-x86-64` on x86). This is normal.
- `remove` deletes the packages, the containers named `home-assistant`, their images and the AppArmor options. `purge` also deletes `/armbian/haos`.

Check the result:

```
systemctl is-active hassio-supervisor supervisor-fix
sudo ha supervisor info
sudo ha core info
curl -s -o /dev/null -w '%{http_code}\n' http://localhost:8123/
sudo ha core logs
```

## The Armbian Home Assistant image

The build framework extension `applications-ha` makes it. Facts from that extension:

- It accepts only Debian bookworm or trixie and refuses `MINIMAL` images. The image name ends with `-homeassistant`.
- It installs the same `homeassistant-supervised` and `os-agent` packages, `docker-ce`, NetworkManager, AppArmor, and `supervisor-fix.service`.
- The first root login shows a progress bar until port 8123 answers. Then it asks for a reboot.
- The data folder is not `/armbian/haos`. Read it: `cat /etc/hassio.json` (key `data`).

Build your own: `/usr/share/armbian-agent-skills/armbian-build/SKILL.md`, with `ENABLE_EXTENSIONS=applications-ha`.

## Home Assistant Container

Upstream command (https://www.home-assistant.io/installation/linux/). Read that page first; it can change.

```
sudo mkdir -p /armbian/homeassistant
sudo docker run -d --name homeassistant --privileged --restart=unless-stopped \
  -e TZ="$(timedatectl show -p Timezone --value)" \
  -v /armbian/homeassistant:/config -v /run/dbus:/run/dbus:ro \
  --network=host ghcr.io/home-assistant/home-assistant:stable
```

It uses the host network, so discovery works. Do not run it together with `module_haos`: both use port 8123.

## Sources

Shared list: `/usr/share/armbian-agent-skills/armbian/references/sources.md`.

- Armbian: `software/home-assistant.md`
- Image extension: https://github.com/armbian/build/blob/main/extensions/applications-ha.sh
- Upstream: https://github.com/home-assistant/supervised-installer, https://www.home-assistant.io/installation/linux/, https://www.home-assistant.io/common-tasks/os/
- End of upstream support: https://www.home-assistant.io/blog/2025/05/22/deprecating-core-and-supervised-installation-methods-and-32-bit-systems/
