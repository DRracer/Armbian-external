---
name: armbian-camera
description: Cameras on an Armbian board - USB webcams (UVC) and CSI/MIPI sensor cameras (IMX219, IMX708, OV5647, OV5640, IMX577 and others). Covers detection (v4l2-ctl, media-ctl, lsusb, dmesg), why one camera has several /dev/video nodes and how to find the capture node, device tree overlays for a CSI sensor, vendor kernel versus mainline (Rockchip rkisp, rkaiq), libcamera (cam, libcamera-tools, rpicam-apps), photo and video capture with ffmpeg, fswebcam, GStreamer and v4l2-ctl, camera controls (exposure, focus, white balance), group video permissions, MJPEG network stream with ustreamer, OctoPrint camera, cameras in desktop apps and browsers through PipeWire, privacy rules. Use when the user says the camera or webcam is not detected, does not work or shows a black picture, asks to connect a camera module, take a picture, record a clip, stream the camera to the network or a 3D printer host, or change the resolution, exposure or focus.
---

# Armbian cameras

USB and CSI cameras on an Armbian board: detect, capture, set controls, stream.
For `armbian-config`, use `/usr/share/armbian-agent-skills/armbian/SKILL.md`.
For cameras in a desktop session (PipeWire, camera apps), use
`/usr/share/armbian-agent-skills/armbian-desktop-media/SKILL.md`.

## Rules

1. Privacy: ask the user before you capture a picture, record a clip or start a stream.
2. After a capture, tell the user the full path of the file. Delete test files when the user agrees.
3. Read-only checks first. Then the change. Then check the result.
4. Root commands start with `sudo`. Run `sudo -n true` first. If it fails, show the
   command and ask the user to run it.
5. Ask before: overlay changes, kernel branch changes, reboot, opening a stream to the network.
6. Give no per-board CSI recipe from memory. Use the board documentation and the forum.

## Two camera types

| Type | Connection | Setup | Driver |
|---|---|---|---|
| USB camera (UVC) | USB port | None. It works after plug-in. | `uvcvideo`, in all Armbian kernels |
| CSI / MIPI sensor | Flat cable to the CSI connector of the board | Device tree overlay, then reboot | Sensor driver, SoC receiver and often an ISP driver. All must be in the kernel of this board. |

A CSI sensor works only if the kernel has the driver for that exact sensor and the device tree
describes that sensor on that connector. A camera module for one board often does not work on another board.

## Facts first

```
grep -E '^(BOARD|BOARD_NAME|BRANCH|LINUXFAMILY)=' /etc/armbian-release
grep VERSION_CODENAME /etc/os-release
uname -r
id -nG
```

## Detect

Tools: `v4l2-ctl` and `media-ctl` are in package `v4l-utils`. `lsusb` is in `usbutils`.
Armbian desktops install `v4l-utils`. On other images: `sudo apt install v4l-utils`.

```
v4l2-ctl --list-devices
ls -l /dev/video* /dev/media* 2>/dev/null
lsusb
lsusb -t
sudo dmesg | grep -i -E 'uvcvideo|csi|isp|cif|camera|imx[0-9]|ov[0-9]|gc[0-9]' | tail -40
lsmod | grep -i -E 'uvcvideo|videobuf2|v4l2|imx|ov[0-9]'
```

- `v4l2-ctl --list-devices` groups the nodes by device and shows the bus (`usb-...`, `platform:...`).
- `lsusb -t` shows `Driver=uvcvideo` for a USB camera that the kernel accepts.
- USB camera not in `lsusb`: cable, port or power problem. Try another port or a powered hub.
- `dmesg` shows if a sensor driver starts. A chip ID or I2C error means cable, power or wrong overlay.
- No `/dev/video*` node at all: no driver has a camera or codec. For CSI, see "CSI sensor cameras".

One device in detail (replace the node):

```
v4l2-ctl -d /dev/video0 --all
v4l2-ctl -d /dev/video0 --list-formats-ext
media-ctl -p
media-ctl -d /dev/media1 -p
```

`media-ctl -p` prints the topology of `/dev/media0`: sensor, receiver, ISP and the links between them.
CSI cameras and SoC video hardware have a media device. Use `-d` for another media device.

## Find the capture node

One camera makes several `/dev/video*` nodes. A board also has nodes that are not cameras.

| Node | How to know it |
|---|---|
| Capture node | `--list-formats-ext` lists formats, sizes and frame rates. `--all` shows `Video Capture` in "Device Caps". |
| Metadata node (USB cameras) | `--list-formats-ext` lists no video format. `--all` shows `Metadata Capture`. |
| Hardware video decoder or encoder | `--all` shows `Video Memory-to-Memory`. The driver is a codec, for example `hantro-vpu`, `rkvdec`, `cedrus`. |
| ISP nodes (CSI on a SoC) | Several nodes from one `platform:` device: main path, self path, statistics, parameters. |

Print the capture formats of all nodes:

```
for d in /dev/video*; do echo "== $d"; v4l2-ctl -d "$d" --list-formats-ext 2>/dev/null | head -12; done
```

- Use the node that lists the format and size you need. Do not assume `/dev/video0`.
- Node numbers can change between boots. Stable names: `ls -l /dev/v4l/by-id/ /dev/v4l/by-path/`.
- Video decoder drivers per SoC: `/usr/share/armbian-agent-skills/armbian-desktop-media/references/gpu-video.md`.
- `MJPG` gives high sizes and frame rates over USB 2. `YUYV` is raw and slow at high sizes.

## Permissions

The kernel nodes belong to group `video`. A user who is logged in on the local seat also gets access.
A user over SSH and a system service need the group.

```
id -nG
sudo usermod -aG video <user>
```

The group is active after a new login. Never run capture tools with `sudo` to get around permissions.

## CSI sensor cameras

A CSI camera needs three things: a device tree overlay for that sensor and connector, the sensor
driver in the kernel, and for many SoCs an ISP with its user space.

1. Read the board notes first: `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`,
   then the forum section of the board (see `/usr/share/armbian-agent-skills/armbian/references/sources.md`).
2. List the camera overlays that this image has:

```
ls /boot/dtb/overlay/ /boot/dtb/*/overlay/ 2>/dev/null | grep -i -E 'cam|csi|imx|ov[0-9]|gc[0-9]'
sudo armbian-config --api module_devicetree_overlays show
```

3. For the overlay steps, the overlay list per family, vendor kernel versus mainline and libcamera
   (`cam`), read `/usr/share/armbian-agent-skills/armbian-camera/references/csi.md`.

- Many CSI sensors and ISPs (Rockchip `rkisp`, `rkaiq`) work only with the `vendor` kernel branch.
- No overlay for the sensor on this image: do not write one by guess. Tell the user.
- If the documentation and the forum do not confirm the sensor on this board and branch, say so.
  A USB camera is the sure alternative.

## Capture a picture

Ask first. Replace the node, the size and the format with values from `--list-formats-ext`.

| Tool | Package | Command |
|---|---|---|
| `ffmpeg` | `ffmpeg` | `ffmpeg -f v4l2 -input_format mjpeg -video_size 1280x720 -i /dev/video0 -frames:v 1 ~/photo.jpg` |
| `fswebcam` | `fswebcam` | `fswebcam -d /dev/video0 -r 1280x720 -S 10 --no-banner ~/photo.jpg` |
| GStreamer | `gstreamer1.0-tools`, `gstreamer1.0-plugins-base`, `gstreamer1.0-plugins-good` | `gst-launch-1.0 -e v4l2src device=/dev/video0 num-buffers=1 ! videoconvert ! jpegenc ! filesink location=$HOME/photo.jpg` |
| `v4l2-ctl` | `v4l-utils` | `v4l2-ctl -d /dev/video0 --set-fmt-video=width=1280,height=720,pixelformat=MJPG --stream-mmap --stream-count=1 --stream-to=$HOME/photo.jpg` |

- `fswebcam`, GStreamer and `v4l2-ctl` write over a file of the same name without a question. Use a new name for each
  capture, for example `~/photo-$(date +%F-%H%M%S).jpg`. The same holds for the clips below.
- `-input_format` takes `mjpeg` or a raw pixel format, for example `yuyv422`.
  List what ffmpeg sees: `ffmpeg -f v4l2 -list_formats all -i /dev/video0`.
- `fswebcam -S 10` skips 10 frames. The first frames are often dark because auto exposure is not ready.
- The `v4l2-ctl` line gives a JPEG file only with pixel format `MJPG`. With other formats the file is raw data.
- With libcamera: replace `v4l2src device=/dev/video0 num-buffers=1` with `libcamerasrc` (package `gstreamer1.0-libcamera`),
  and `jpegenc` with `jpegenc snapshot=true`. `libcamerasrc` has no `num-buffers` property: `snapshot=true` ends
  the pipeline after one frame.
  For one photo with libcamera, use `cam`: `/usr/share/armbian-agent-skills/armbian-camera/references/csi.md`.
  Camera names for its `camera-name` property come from `cam -l`.

## Record a clip

```
ffmpeg -f v4l2 -input_format mjpeg -framerate 30 -video_size 1280x720 -i /dev/video0 -t 10 -c:v copy ~/clip.mkv
ffmpeg -f v4l2 -framerate 30 -video_size 1280x720 -i /dev/video0 -t 10 -c:v libx264 -preset veryfast -pix_fmt yuv420p ~/clip.mp4
gst-launch-1.0 -e v4l2src device=/dev/video0 num-buffers=300 ! videoconvert ! jpegenc ! matroskamux ! filesink location=$HOME/clip.mkv
```

- Line 1 stores the MJPEG frames of the camera without encoding. Low CPU load, large file.
- Line 2 encodes H.264 on the CPU. This is slow on small boards; use a smaller size.
- `-t 10` stops after 10 seconds. `num-buffers=300` stops after 300 frames.
- Check the result: `ffprobe ~/clip.mkv` (package `ffmpeg`).

## Controls

```
v4l2-ctl -d /dev/video0 --list-ctrls-menus
v4l2-ctl -d /dev/video0 --get-ctrl brightness
v4l2-ctl -d /dev/video0 --set-ctrl brightness=140
```

- Control names differ per camera and kernel. Use only names from `--list-ctrls-menus` of this camera.
- A control marked `inactive` depends on another control. Example: set auto exposure to manual first.
- Controls return to the defaults after a new plug-in or reboot.
- CSI sensors keep exposure and gain on the sensor sub-device: find it with `media-ctl -p`
  (`/dev/v4l-subdevN`), then use `v4l2-ctl -d /dev/v4l-subdevN --list-ctrls`.

## Stream to the network

Ask first. A stream shows the room to every machine that can reach the port.

`ustreamer` (package `ustreamer`, version 5.4 on trixie, noble and resolute) serves MJPEG over HTTP.
3D printer hosts use this kind of stream.

```
sudo apt install ustreamer
ustreamer --device /dev/video0 --format MJPEG --encoder HW --resolution 1280x720 --host 127.0.0.1 --port 8080
```

Test on this machine first: `curl -s http://127.0.0.1:8080/state`. The answer must show `"online": true`.
`"online": false` means that ustreamer runs but gets no frames from the camera.
For the network, after the user's yes, use `--host 0.0.0.0`.

- Pages: `http://<address>:8080/` (index), `/stream` (MJPEG), `/snapshot` (one JPEG), `/state` (JSON).
- The default host is `127.0.0.1`: this machine only. `--host 0.0.0.0` opens it to the network.
- `--format MJPEG --encoder HW` passes the camera JPEG frames on. For a camera without MJPEG, omit both options.
- Password: `--user <name> --passwd <password>` (HTTP basic authentication, not encrypted).
  ustreamer has no password file option: other users of this machine can read the password in the process list.
- The package has no systemd service. To run it at boot, write a unit:
  `/usr/share/armbian-agent-skills/armbian-services/SKILL.md`.
- Firewall: `/usr/share/armbian-agent-skills/armbian-security/SKILL.md`.

Other ways:

- OctoPrint: `sudo armbian-config --api module_octoprint install` passes `/dev/video0` to the container,
  if that node exists at install time. Connect the camera first.
- RTSP or WebRTC: `mediamtx` is not a Debian or Ubuntu package. Upstream has release files and
  the manual: https://github.com/bluenviron/mediamtx, https://mediamtx.org/docs/kickoff/introduction.
  Follow the upstream manual; do not guess its configuration.
- One program can open a capture node at a time. Stop the stream before a capture with another tool.

## Desktop apps and browsers

On a desktop, PipeWire shares the camera between apps. Armbian desktops install `pipewire-libcamera`
and `gstreamer1.0-libcamera`. Check as the desktop user, without `sudo`:

```
wpctl status
```

The camera is in the `Video` part, under `Devices` and `Sources`. For camera apps, sound and
the session variables over SSH, read `/usr/share/armbian-agent-skills/armbian-desktop-media/SKILL.md`.
A browser asks the user for camera permission per site; the agent cannot give it.

## Problems

| Symptom | Check |
|---|---|
| `Device or resource busy` | Another program has the node: `sudo fuser -v /dev/video0` (package `psmisc`). A desktop session can hold it through PipeWire. |
| `Permission denied` | Group `video`, see "Permissions". |
| Black or dark picture | Skip the first frames. Check the exposure controls. On CSI with a vendor kernel: ISP user space missing. |
| Low frame rate | Use `MJPG`, a smaller size, or a USB 3 port. Check `lsusb -t` for the link speed. |
| USB camera drops out | Power: use a powered hub. `sudo dmesg` shows disconnects. |
| Sensor in `dmesg`, no picture | Wrong node, or the media links are not set. Read `media-ctl -p`. Check the board forum. |

## Sources

- Shared sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Armbian documentation: https://docs.armbian.com (overlays: `config/kernel.md`)
- Armbian forum: https://forum.armbian.com (the board section for CSI camera reports)
- Overlay sources: https://github.com/armbian/build/tree/main/patch/kernel/archive (`<family>/overlay/`)
- V4L2 and media controller: https://www.kernel.org/doc/html/latest/userspace-api/media/index.html
- libcamera: https://libcamera.org/getting-started.html
- ffmpeg V4L2 input: https://ffmpeg.org/ffmpeg-devices.html#video4linux2_002c-v4l2
- uStreamer: https://github.com/pikvm/ustreamer
- On the machine: `v4l2-ctl --help-all`, `cam --help`, `ustreamer --help`, `ffmpeg -h demuxer=v4l2`
