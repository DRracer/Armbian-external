---
name: armbian-desktop-media
description: Audio, Bluetooth, GPU, video playback, cameras and screen capture on an Armbian desktop. Covers PipeWire and WirePlumber (wpctl, pw-cli, pw-top), HDMI, analog, USB and Bluetooth audio, default device, volume, mute, profiles, no sound, bluetoothctl pairing, rfkill, GPU drivers on ARM boards (panfrost, panthor, lima, etnaviv, v3d, vc4, freedreno, vendor Mali), llvmpipe software rendering, eglinfo, glxinfo, vulkaninfo, hardware video decode (V4L2, VA-API), webcams and microphones (v4l2-ctl, pw-record), screenshots and screen recording per desktop. Use when the user says there is no sound, the wrong output plays, a headset does not connect, the desktop is slow or uses software rendering, videos stutter, the camera or microphone does not work, or asks how to take a screenshot or record the screen.
---

# Armbian desktop media

Audio, Bluetooth, graphics, video, cameras and screen capture on an Armbian desktop.
For session detection, displays, input, appearance and power, use
`/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`.
For `armbian-config`, use `/usr/share/armbian-agent-skills/armbian/SKILL.md`.

## Rules

1. Audio, screen capture and camera tools run as the desktop user. Never run `wpctl`,
   `pw-*`, `pactl`, `grim` or screenshot tools with `sudo`.
2. Over SSH, log in as the desktop user. If the tools cannot connect, set the session
   variables as in "Step 2" of `/usr/share/armbian-agent-skills/armbian-desktop/SKILL.md`.
3. Read the state first. Change one thing. Read the state again.
4. Root commands start with `sudo`. Run `sudo -n true` first. If it fails, show the
   command and ask the user to run it.
5. Ask before: kernel branch changes, device tree overlay changes, reboot.

## Facts first

```
grep -E '^(BOARD|BOARD_NAME|BRANCH|LINUXFAMILY)=' /etc/armbian-release
grep VERSION_CODENAME /etc/os-release
uname -r
ls /etc/armbian/desktop/
```

`BRANCH` (`vendor`, `current`, `edge`, `legacy`) decides the GPU and video driver.
The `.tier` file in `/etc/armbian/desktop/` shows the installed desktop tier.

## Audio: PipeWire and WirePlumber

All Armbian desktops on Debian trixie, Ubuntu noble and Ubuntu resolute use PipeWire
with WirePlumber (`pipewire-audio`, `pipewire-pulse`, `wireplumber`). PulseAudio
applications work through `pipewire-pulse`.

- `wpctl` (package `wireplumber`) is always there. Use it first.
- `pactl` (package `pulseaudio-utils`) is missing on some desktops, for example GNOME.
  Do not depend on it.
- ALSA tools (`aplay`, `arecord`, `speaker-test`, `alsamixer`) are in `alsa-utils`.

### Check

```
systemctl --user status pipewire pipewire-pulse wireplumber --no-pager
wpctl status
wpctl status -n
aplay -l
```

- `wpctl status` lists devices, sinks (outputs), sources (inputs) and streams.
  `*` marks the default. Numbers are object IDs. IDs change after a restart.
- `wpctl status -n` shows the node names. Names are stable.
- `aplay -l` lists the kernel sound cards. A card that `aplay -l` lacks is a kernel or
  device tree problem, not a PipeWire problem.
- Details of one object: `wpctl inspect <ID>`.

### Change

```
wpctl set-default <sink-or-source-ID>
wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.5
wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+
wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+
wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle
wpctl get-volume @DEFAULT_AUDIO_SINK@
```

`1.0` is 100 %. `-l 1.0` stops at 100 %. For the microphone use `@DEFAULT_AUDIO_SOURCE@`.

### Profiles (HDMI, analog, headset modes)

A device (sound card) has profiles. A profile selects outputs and inputs,
for example `output:hdmi-stereo` or `output:analog-stereo+input:analog-stereo`.

```
pw-cli enum-params <device-ID> EnumProfile | grep -E 'index|name|description' -A1
wpctl set-profile <device-ID> <index>
```

Index `0` is `off`. Use the device ID from the `Devices:` list, not a sink ID.

### Test

```
speaker-test -c 2 -t wav -l 1
pw-record --target <source-name> /tmp/mic.wav
pw-play /tmp/mic.wav
```

`<source-name>` is a node name from `wpctl status -n`. Stop `pw-record` with Ctrl+C after some seconds. `speaker-test` plays through
the default ALSA device, which is PipeWire on a desktop.

### No sound: steps

1. `aplay -l`: no card → see "Board sound cards" below.
2. `wpctl status`: only "Dummy Output" → the card has no profile. Check `alsa-ucm-conf`
   is installed (`dpkg -l alsa-ucm-conf`). Check the profile list of the device.
3. Wrong default → `wpctl set-default <ID>`.
4. Muted or volume 0 → `wpctl set-mute <ID> 0`, `wpctl set-volume <ID> 0.5`.
5. HDMI: the monitor must have speakers and the HDMI profile must be active. Some
   monitors report audio only after the display is on.
6. Restart the user services. This stops sound in all applications for a moment:
   `systemctl --user restart wireplumber pipewire pipewire-pulse`
7. Logs: `journalctl --user -b -u wireplumber -u pipewire --no-pager | tail -50`

### Board sound cards

On ARM boards, the device tree defines the sound cards. HDMI audio, the analog jack
and I2S codecs can need a kernel branch or an overlay. Check:

```
cat /proc/asound/cards
sudo dmesg | grep -i -E 'snd|audio|codec|i2s|hdmi' | tail -30
```

Overlays: `sudo armbian-config --api module_devicetree_overlays show`.
Board notes: the `armbian-boards` skill, `/usr/share/armbian-agent-skills/armbian-boards/SKILL.md`.

## Bluetooth

Desktops install `bluez`. Xfce and Cinnamon also install `blueman`. PipeWire needs
`libspa-0.2-bluetooth` for headset audio; Armbian desktops install it.
If `bluez` is missing: `sudo apt install bluez`. The `armbian-config` menu has
"Install Bluetooth support" in the network part. It is interactive.

```
rfkill list
systemctl status bluetooth --no-pager
bluetoothctl list
bluetoothctl show
```

- `Soft blocked: yes` → `rfkill unblock bluetooth`.
- No controller in `bluetoothctl list` → the kernel has no adapter. On boards the chip
  often sits on UART or SDIO and needs firmware: `sudo dmesg | grep -i -E 'blue|hci'`.

Pair a device. Put the device into pairing mode first.

```
bluetoothctl power on
bluetoothctl --timeout 20 scan on
bluetoothctl devices
bluetoothctl pair <MAC>
bluetoothctl trust <MAC>
bluetoothctl connect <MAC>
bluetoothctl info <MAC>
```

- A device that asks for a PIN or confirmation needs an agent. Then run `bluetoothctl`
  interactively in a terminal of the user, or use the desktop Bluetooth settings.
- After `connect`, the headset appears in `wpctl status` as a sink. Set it as default.
- Headset modes: A2DP (good sound, no microphone) and HSP/HFP (microphone, low quality).
  Switch with the device profiles (see "Profiles").
- Remove a pairing: `bluetoothctl remove <MAC>`.

## GPU and video acceleration

Read `/usr/share/armbian-agent-skills/armbian-desktop-media/references/gpu-video.md`
for the driver table per SoC, vendor and mainline kernels, and video decode.

Quick check:

```
lsmod | grep -E 'panfrost|panthor|lima|etnaviv|v3d|vc4|msm|powervr|mali|amdgpu|i915|xe|nouveau'
ls -l /dev/dri/
eglinfo -B
vulkaninfo --summary
```

- `eglinfo` and `glxinfo` are in `mesa-utils`. `vulkaninfo` is in `vulkan-tools`.
  Desktop tiers `mid` and `full` install both.
- `llvmpipe` or `softpipe` in the renderer line means software rendering.
  The desktop then is slow and uses much CPU.
- No `renderD128` in `/dev/dri/` means no GPU driver for rendering.

## Cameras and webcams

Desktops install `v4l-utils`, `pipewire-libcamera` and `gstreamer1.0-libcamera`.

```
v4l2-ctl --list-devices
v4l2-ctl -d /dev/video0 --all
v4l2-ctl -d /dev/video0 --list-formats-ext
v4l2-ctl -d /dev/video0 --list-ctrls
wpctl status
```

- A USB webcam has a `/dev/videoN` capture node. It also lists metadata nodes; use the one with formats.
- `/dev/video*` nodes on ARM boards are often video decoders, encoders or ISPs, not cameras.
  `v4l2-ctl --list-devices` shows the driver name of each node.
- The user must be in group `video`: `id -nG`.
- Test a picture: `v4l2-ctl -d /dev/video0 --stream-mmap --stream-count=1 --stream-to=/tmp/frame.raw`.
  For a viewable test, use the camera app: GNOME Snapshot (`gnome-snapshot`) or `guvcview`.
- MIPI CSI cameras on boards need board support (overlay, kernel branch). Many work only
  with the vendor kernel. Check the board notes in the `armbian-boards` skill.

Microphones: see "Test" in the audio part.

## Screenshots and screen recording

Files go to the user picture and video folders: `xdg-user-dir PICTURES`, `xdg-user-dir VIDEOS`.

| Desktop | Screenshot | Screen recording |
|---|---|---|
| GNOME | `Print` opens the screenshot tool. `Shift+Print`: full screen. `Alt+Print`: window. | `Ctrl+Shift+Alt+R` |
| KDE Plasma | `Print` opens Spectacle (`kde-spectacle`). | Spectacle, recording mode |
| Xfce | `xfce4-screenshooter -f -s <file.png>` (package `xfce4-screenshooter`) | OBS Studio |
| Cinnamon | `Print` | `Ctrl+Shift+Alt+R` |
| COSMIC | The COSMIC screenshot tool. Find its key in Settings, Keyboard, shortcuts. | OBS Studio |
| Armbian Hyprland session | `grim <file.png>`, region: `grim -g "$(slurp)" <file.png>` | `wf-recorder -f <file.mp4>` or `gpu-screen-recorder` |

- Check the key bindings on the machine: they can differ by version. GNOME:
  `gsettings list-recursively org.gnome.shell.keybindings | grep -i screen`.
- `wf-recorder` is not installed by default. Install it with `apt`. Armbian Xfce has `xfce4-screenshooter`.
- On Wayland, X11 tools (`scrot`, `import`) capture nothing or only X11 windows.
- OBS Studio: `sudo armbian-config --api module_obs install`. It picks the Rockchip
  hardware encoder build where it exists. Check support first:
  `sudo armbian-config --api module_obs supported`.

## Sources

- Shared sources: `/usr/share/armbian-agent-skills/armbian/references/sources.md`
- Armbian documentation: https://docs.armbian.com (desktops: `config/desktops.md`)
- Armbian forum: https://forum.armbian.com (board sections for GPU, video and sound per SoC)
- PipeWire: https://docs.pipewire.org
- WirePlumber: https://pipewire.pages.freedesktop.org/wireplumber/
- Arch wiki: https://wiki.archlinux.org/title/PipeWire, https://wiki.archlinux.org/title/Bluetooth
- Mesa drivers: https://docs.mesa3d.org
- V4L2: https://www.kernel.org/doc/html/latest/userspace-api/media/index.html
