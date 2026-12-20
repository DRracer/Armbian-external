# GPU and video acceleration on Armbian

Not loaded by default. The `armbian-desktop-media` skill links this page.
Be careful: GPU support depends on SoC, kernel branch and Mesa version.
Check the machine. Do not promise acceleration from this table alone.

## 1. Facts

```
grep -E '^(BOARD|BRANCH|LINUXFAMILY)=' /etc/armbian-release
uname -r
lsmod | grep -E 'panfrost|panthor|lima|etnaviv|v3d|vc4|msm|powervr|mali|amdgpu|i915|xe|nouveau'
for n in /sys/class/drm/card* /sys/class/drm/renderD*; do echo "$n $(basename "$(readlink -f "$n/device/driver")")"; done
dpkg -l | grep -E 'libgl1-mesa-dri|mesa-vulkan-drivers|libmali|mali'
```

- On ARM boards, the display controller and the GPU are two drivers. Examples:
  `rockchip-drm` + `panfrost`, `sun4i-drm` + `lima`, `vc4` + `v3d`, `meson-drm` + `panfrost`.
  `cardN` without a `renderD` node is often only the display controller.
- The `renderD128` node belongs to the GPU. Applications render through it.
- Mesa versions: Debian trixie 25.0, Ubuntu noble 25.2 (updates), Ubuntu resolute 26.x.
  Check with `dpkg -l libgl1-mesa-dri`.

Renderer check (as the desktop user, in the session or with the session variables):

```
eglinfo -B
glxinfo -B
es2_info
vulkaninfo --summary
```

`eglinfo -B -p wayland` or `-p gbm` limits the output to one platform.
`llvmpipe`, `softpipe` or `lavapipe` means software rendering.

## 2. Driver per GPU (mainline kernels: `current`, `edge`)

| GPU | SoC examples | Kernel driver | Mesa GL | Mesa Vulkan |
|---|---|---|---|---|
| Mali-400, Mali-450 (Utgard) | Allwinner H3, H5, A64; Amlogic S905, S905X; Rockchip RK3328 | `lima` | lima | none |
| Mali-T720 to T880 (Midgard) | Rockchip RK3288, RK3399; Allwinner H6; Amlogic S912 | `panfrost` | panfrost | none |
| Mali-G31, G52, G57 (Bifrost, Valhall JM) | Allwinner H616, H618; Amlogic S905X3, S922X, A311D; Rockchip RK3566, RK3568, RK3576 | `panfrost` | panfrost | panvk (newer Mesa, check) |
| Mali-G610, G310 (Valhall CSF) | Rockchip RK3588, RK3588S | `panthor` | panfrost | panvk (check) |
| Vivante GC | NXP i.MX6, i.MX8M | `etnaviv` | etnaviv | none |
| VideoCore IV | Raspberry Pi 0 to 3 | `vc4` | vc4 | none |
| VideoCore VI, VII | Raspberry Pi 4, 5 | `v3d` (display: `vc4`) | v3d | v3dv |
| Adreno | Qualcomm Snapdragon | `msm` | freedreno | turnip |
| PowerVR | TI AM62, StarFive JH7110 and others | `powervr` on new kernels, often none | limited | limited |

The SoC of a board: `/usr/share/armbian-agent-skills/armbian-boards/references/boards.tsv`
(column `family` and `hardware`).

## 3. Vendor kernels (`BRANCH=vendor`, `legacy`)

- Vendor kernels can use the closed Mali driver (`mali_kbase`, `bifrost_kbase`) with a
  `libmali` user space instead of Mesa. Mesa does not work with that driver.
- Rockchip RK3588 and RK35xx with the `vendor` branch: an Armbian desktop install at tier
  `mid` or `full` enables the device tree overlay `panthor-gpu`. Not for Xfce and i3-wm.
  Then the Mesa `panfrost` driver renders. Check:

  ```
  grep overlays /boot/armbianEnv.txt
  lsmod | grep -E 'panthor|mali'
  ```

- On Ubuntu noble, the same install adds the PPA `liujianfeng1994/rockchip-multimedia`
  (Rockchip MPP video decode, a Chromium build with hardware decode, Widevine).
  Its pin file is `/etc/apt/preferences.d/amazingfated-rk3588-rockchip-multimedia-pin`.
- Change of the kernel branch: `module_armbian_firmware` in the `armbian` skill.
  A kernel change needs a reboot. Ask first.

## 4. Video decode

Hardware video decoders on ARM boards are V4L2 memory-to-memory devices, not VA-API.

| Type | Kernel drivers (examples) | User space |
|---|---|---|
| Stateful | `meson-vdec` (Amlogic), `venus` (Qualcomm), `coda` (i.MX6) | FFmpeg `*_v4l2m2m`, mpv `--hwdec=v4l2m2m-copy`, GStreamer `v4l2h264dec` and similar |
| Stateless | `hantro-vpu`, `rkvdec` (Rockchip), `cedrus` (Allwinner), `rpi-hevc-dec` (Raspberry Pi) | GStreamer `v4l2codecs` elements (`v4l2slh264dec` and similar) |
| Rockchip MPP (vendor kernel) | `mpp_service` | Rockchip MPP libraries, `libv4l-rkmpp` (noble PPA) |

Check the decoders:

```
v4l2-ctl --list-devices
v4l2-ctl -d /dev/videoN --list-formats-out
gst-inspect-1.0 | grep -i v4l2
ffmpeg -hide_banner -decoders | grep v4l2m2m
```

- `--list-formats-out` of a decoder shows the compressed formats it takes (H264, HEVC, VP9 ...).
- GStreamer registers V4L2 elements only for devices that exist. `gst-inspect-1.0` lists
  what this machine can use. Package: `gstreamer1.0-tools`; stateless elements are in
  `gstreamer1.0-plugins-bad`.
- FFmpeg in Debian and Ubuntu supports only stateful V4L2 decoders.
- mpv: `mpv --hwdec=v4l2m2m-copy <file>`. List the methods: `mpv --hwdec=help`.
- Browsers from Debian and Ubuntu usually decode video in software on ARM boards.
- VA-API (`vainfo`, `mesa-va-drivers`) is for x86 GPUs (Intel, AMD). On ARM boards,
  `vainfo` usually reports no driver. This is normal.

Decode in software is fine for 1080p on RK3588-class SoCs. Smaller SoCs (H3, H616,
S905) need hardware decode or lower resolution.

## 5. Common problems

| Symptom | Check |
|---|---|
| Desktop slow, renderer `llvmpipe` | `lsmod` for the GPU driver; `dmesg | grep -i -E 'panfrost|panthor|lima|mali'` with sudo |
| GPU driver loads but fails | Firmware: `sudo dmesg | grep -i firmware`. `panthor` needs `mali_csffw.bin`: `ls /lib/firmware/arm/mali/*/` (RK3588: `arch10.8`). Armbian ships it in `armbian-firmware` |
| No `/dev/dri/renderD128` | Driver missing in this kernel branch, or overlay not enabled |
| Vulkan missing | `mesa-vulkan-drivers` installed? Not every GPU has a Mesa Vulkan driver |
| Video stutters | Hardware decode not used: check the player and section 4 |

Do not mix a `libmali` user space with Mesa on one system without care.
They replace the same libraries. Ask before you remove or install one of them.

## Sources

- Mesa drivers: https://docs.mesa3d.org
- V4L2 codec interface: https://www.kernel.org/doc/html/latest/userspace-api/media/v4l/dev-mem2mem.html
- Armbian forum, SoC sections: https://forum.armbian.com
- Shared sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
