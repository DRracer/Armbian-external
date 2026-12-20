# CSI sensor cameras and libcamera

Read `/usr/share/armbian-agent-skills/armbian-camera/SKILL.md` first: rules, detection, capture.
Ask the user before an overlay change, a kernel branch change and a reboot.

## Enable a CSI sensor

1. Connect the cable only when the board has no power. Check the cable direction in the board documentation.
2. Read the board notes first: `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`,
   then the forum section of the board (see `/usr/share/armbian-agent-skills/armbian/references/sources.md`).
3. List the camera overlays that this image has:

```
ls /boot/dtb/overlay/ /boot/dtb/*/overlay/ 2>/dev/null | grep -i -E 'cam|csi|imx|ov[0-9]|gc[0-9]'
ls /boot/dtb/overlay/README* /boot/dtb/*/overlay/README* 2>/dev/null
sudo armbian-config --api module_devicetree_overlays show
```

4. If one overlay names the sensor and the connector, ask the user, then enable it:

```
sudo armbian-config --api module_devicetree_overlays install overlays=<name>
```

5. Ask the user, then reboot. Then do the "Detect" part of the skill again.

- `<name>` is the file name without `overlay_prefix` and without `.dtbo`. For the rules, the backup and
  recovery, read `/usr/share/armbian-agent-skills/armbian-hardware/references/overlays.md`.
- No overlay for the sensor: do not write one by guess. A sensor overlay needs the I2C bus, address,
  clock, regulators, reset pin and CSI lanes of that board. Tell the user that this image has no support.
- Images that boot with extlinux (for example family `imx8m`) have no `/boot/armbianEnv.txt`. The module fails there.
  Read "How the boot loads overlays" in the same `overlays.md`.
- Raspberry Pi images use `dtoverlay=` lines in `/boot/firmware/config.txt`; see the `armbian-hardware` skill.

Camera overlays in the Armbian kernel patches (mainline based kernels). The list changes; the files on
the machine are the truth.

| Family | Overlay files (`.dtbo`) | For |
|---|---|---|
| `qcs6490` | `qcs6490-radxa-dragon-q6a-cam1-imx577`, `...-cam1-radxa-camera-4k`, `...-cam1-radxa-camera-13m-214`, `...-cam2-radxa-camera-8m-219`, `...-cam3-radxa-camera-8m-219`, `...-cam3-imx708` | Radxa Dragon Q6A, connectors CAM1 to CAM3 |
| `rockchip64` (edge) | `rockchip-rk3588-orangepi-cm5-cam1` | Orange Pi CM5, CAM1 interface |
| `imx8m` | `imx8mp-debix-model-a-ov5640`, `imx8mp-tqma8mpql-mba8mp-ras314-imx219` | Debix Model A, TQ MBa8MP-RAS314 |
| `spacemit` | `k1-csi` | SpacemiT K1 boards, enables the CSI receivers and the sensor node |

Other families (Rockchip vendor kernel, Raspberry Pi) take their overlays from their own kernel source.
List them on the machine.

## Vendor kernel or mainline

- Many CSI sensors and ISPs work only with the `vendor` kernel branch of the board.
- Rockchip vendor kernels use the `rkisp` and `rkcif` drivers and the `rkaiq` user space for
  exposure and color. Without that user space the exposure and the colors can be wrong.
  Debian and Ubuntu have no `rkaiq` package.
- Mainline kernels use other drivers (for example `rkisp1`) and libcamera. They support fewer sensors.
- `BRANCH` in `/etc/armbian-release` shows the branch. A branch change replaces the kernel: ask the user.
  Kernel branches: `/usr/share/armbian-agent-skills/armbian/SKILL.md`.
- If the documentation and the forum do not confirm the sensor on this board and branch, say so.
  A USB camera is the sure alternative.

## libcamera

libcamera drives CSI cameras with an ISP on mainline kernels. It also lists USB cameras.

| Package | Content | trixie | noble | resolute |
|---|---|---|---|---|
| `libcamera-tools` | `cam`, `qcam` (Qt viewer), `libcamerify`, `lc-compliance` | 0.4 | 0.2 | 0.7 |
| `libcamera-ipa` | Image processing modules per ISP | yes | yes | yes |
| `gstreamer1.0-libcamera` | GStreamer element `libcamerasrc` | yes | yes | yes |
| `pipewire-libcamera` | Cameras for PipeWire (desktop apps, browsers) | yes | yes | yes |
| `rpicam-apps` | Raspberry Pi camera tools | no | no | arm64 and armhf only |

```
sudo apt install libcamera-tools
cam -l
cam -c 1 --list-controls
cam -c 1 -I
cam -c 1 --capture=10 --file=/tmp/cam/
```

- `cam -l` lists the cameras with an index. `-c 1` selects the first camera.
- `--file` with a directory writes raw frames with the default name `frame-#.bin`. Make the directory first.
- A file name that ends with `.ppm` writes PPM pictures on trixie and resolute, not on noble.
  A name that ends with `.dng` writes DNG on all three; it needs a raw stream.
- `cam -l` empty with a sensor in `dmesg`: libcamera has no pipeline handler for this SoC, or the kernel
  is a vendor kernel. Then use the V4L2 tools or the vendor user space.
- `rpicam-apps` needs the Raspberry Pi libcamera pipeline. Do not expect it on other boards.

## Sources

- Shared sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Overlay sources: https://github.com/armbian/build/tree/main/patch/kernel/archive (`<family>/overlay/`)
- libcamera: https://libcamera.org/getting-started.html
- Kernel camera sensors: https://docs.kernel.org/userspace-api/media/drivers/camera-sensor.html
- On the machine: `cam --help`, `media-ctl --help`, `/boot/dtb/*/overlay/README*`
