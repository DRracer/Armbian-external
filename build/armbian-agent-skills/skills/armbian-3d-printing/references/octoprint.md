# OctoPrint container of armbian-config

```
sudo armbian-config --api module_docker status
sudo armbian-config --api module_octoprint install
sudo armbian-config --api module_octoprint status          # exit code 0: installed
sudo docker logs --tail 50 octoprint
```

Docker must be installed first: `/usr/share/armbian-agent-skills/armbian-containers/SKILL.md`.
Facts of the module:

| Item | Value |
|---|---|
| Image, container name | `octoprint/octoprint:latest`, `octoprint` |
| Web interface | `http://<ip>:7981` |
| Data folder | `/armbian/octoprint` |
| Webcam | `/dev/video0`, only if it exists at install time. Stream: `http://<ip>:7981/webcam/?action=stream` |
| `remove` | Removes the container and the image. Keeps `/armbian/octoprint`. |
| `purge` | Also deletes `/armbian/octoprint`. Ask first. |

The module does not pass the printer serial port to the container. OctoPrint then finds no port.
Fix: create the container again with the serial device. The data folder stays.
This stops OctoPrint: a print that runs fails. Ask the user, and continue only when the user confirms that the printer is idle.
Replace `/dev/ttyACM0` with the device from section 6 of the skill. Add `--device /dev/video0:/dev/video0` for a webcam.

```
sudo docker rm -f octoprint
sudo docker run -d --name=octoprint --restart=always \
  -v /armbian/octoprint:/octoprint/octoprint \
  --device /dev/ttyACM0:/dev/ttyACM0 \
  -e TZ="$(cat /etc/timezone)" -e ENABLE_MJPG_STREAMER=true \
  -p 7981:80 octoprint/octoprint:latest
```

Connect the printer before the container starts. After a new USB connection, restart it: `sudo docker restart octoprint`. The same rule applies: first ask, and only when no print runs.
Before a later `module_octoprint install`, run `module_octoprint remove`. The name `octoprint` must be free.
Image options: https://github.com/OctoPrint/octoprint-docker.
