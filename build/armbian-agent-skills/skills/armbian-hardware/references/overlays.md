# Device tree overlays on Armbian

## How the boot loads overlays

U-Boot boards run `/boot/boot.scr` (source: `/boot/boot.cmd`, "DO NOT EDIT"). It reads `/boot/armbianEnv.txt`, loads the
board device tree `fdtfile`, then applies overlays in this order:

1. Each name in `overlays=`. Names are separated by spaces in the file. (The armbian-config command takes commas.)
   For each prefix in `overlay_prefix`, the script tries `/boot/dtb/<vendor>/overlay/<prefix>-<name>.dtbo`.
   The first match wins. Then it tries `<name>.dtbo` without a prefix.
   32-bit ARM boards have no `<vendor>` part: `/boot/dtb/overlay/`.
2. Each name in `user_overlays=`: `/boot/overlay-user/<name>.dtbo`.
3. If one overlay fails, U-Boot drops all overlays and boots the plain device tree.
4. If all overlays apply: the fixup script `<prefix>-fixup.scr` of the vendor, then `/boot/fixup.scr` if it exists.
   Fixup scripts read the `param_*` keys.

Some images boot with extlinux (`/boot/extlinux/extlinux.conf`, line `fdtoverlays`) or with GRUB and a device tree
(file `/etc/armbian-grub-with-dtb`). `module_devicetree_overlays` handles GRUB with a device tree.
It does not handle extlinux: such an image has no `/boot/armbianEnv.txt`. There, the `fdtoverlays` line
lists the overlay files with their full path, separated by spaces. Ask the user before you edit that line.
Check which one this machine uses:

```
ls /boot/boot.scr /boot/extlinux/extlinux.conf /etc/armbian-grub-with-dtb 2>/dev/null
```

More than one can exist. `/etc/armbian-grub-with-dtb` means GRUB. U-Boot looks for `extlinux/extlinux.conf`
before `boot.scr` in its standard boot order, so with both files it reads extlinux. A board can change that order:
when both exist, tell the user and ask before you edit.

## Find overlay names

```
grep overlay_prefix /boot/armbianEnv.txt
ls /boot/dtb/overlay/*.dtbo /boot/dtb/*/overlay/*.dtbo 2>/dev/null | sed 's|.*/||; s|\.dtbo$||' | sort | head -100
ls /boot/dtb/overlay/README* /boot/dtb/*/overlay/README* 2>/dev/null
```

The README files (some families) list each overlay and its parameters, for example
`/boot/dtb/rockchip/overlay/README.rockchip-overlays`.

Overlay names often match the bus: `i2c1`, `spi0`, `spidev0`, `uart3`, `pwm1`, `w1-gpio`.
A board can need a board-specific overlay (prefix of the board, for example in `overlay_prefix=rk3588 ...`).
The first prefix in `overlay_prefix` is the most specific.

## Parameters

Some families (Allwinner sunxi) read extra keys in `/boot/armbianEnv.txt` in their fixup script. Examples:

| Key | Use |
|---|---|
| `param_spidev_spi_bus=0` | SPI bus for the `spi-spidev` overlay |
| `param_spidev_spi_cs=0` | Chip select for spidev |
| `param_spidev_max_freq=1000000` | Max SPI clock in Hz |
| `param_w1_pin=PA20` | Pin for the `w1-gpio` overlay |
| `param_uart1_rtscts=1` | RTS/CTS on UART1 |

Names differ between families and kernels. Read the README of this machine first.

## Edit armbianEnv.txt by hand

Prefer `module_devicetree_overlays install` and `remove`. To edit by hand:

```
sudo cp /boot/armbianEnv.txt /boot/armbianEnv.txt.bak
sudoedit /boot/armbianEnv.txt
```

- One `overlays=` line only. A second line overwrites the first.
- Do not change `rootdev=`, `rootfstype=` or `fdtfile=` unless the user asks.
- Unix line ends only.

If the board does not boot after a change, the user puts the SD card in another computer and copies
`armbianEnv.txt.bak` over `armbianEnv.txt`. Tell the user this before the reboot.

## Own overlay

Source file `my-device.dts`:

```
/dts-v1/;
/plugin/;

/ {
    fragment@0 {
        target = <&i2c1>;
        __overlay__ {
            status = "okay";
            #address-cells = <1>;
            #size-cells = <0>;
            rtc@68 {
                compatible = "dallas,ds1307";
                reg = <0x68>;
            };
        };
    };
};
```

The label (`&i2c1`) must exist in the board device tree. Check: `dtc -I dtb -O dts /boot/dtb/<fdtfile> | grep -n 'i2c1'`,
or the `__symbols__` node of the live tree: `ls /proc/device-tree/__symbols__/`.

```
sudo armbian-add-overlay my-device.dts
grep user_overlays /boot/armbianEnv.txt
```

- `armbian-add-overlay` uses `dtc` from the kernel headers or package `device-tree-compiler`.
- Sources with `#include <dt-bindings/...>` need `cpp` and the kernel headers: `sudo armbian-config --api module_headers install`.
- Overlays from the Raspberry Pi or vendor kernels often do not fit the mainline kernel. Check `compatible` and labels.

## Decode an overlay

```
dtc -I dtb -O dts /boot/dtb/rockchip/overlay/rockchip-i2c1.dtbo
fdtdump /boot/overlay-user/my-device.dtbo | head -40
```

## Sources

- Armbian: `config/kernel.md`, sections "Device Tree Overlays" and "Boot Environment"
- Overlay sources and READMEs: https://github.com/armbian/build/tree/main/patch/kernel/archive (`<family>/overlay/`)
- Kernel: https://docs.kernel.org/devicetree/overlay-notes.html
