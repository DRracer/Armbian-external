# armbian-desktopswitch-gui

Choose another desktop and its package tier on a running Armbian system.

- The list shows the supported desktops of `armbian-config --api module_desktops supported`, each with an icon of its layout (`icons/gen.py`).
- Apply downloads the packages at once (`pkexec armbian-desktop-switch --request <desktop> <tier>`).
- The switch runs at the next start, before the display manager (`armbian-desktop-switch.service`).
- The old desktop goes after the new one starts.
- A request that did not start can be cancelled.

A live system does not keep the switch: install Armbian first.

Needs `armbian-desktop-switch` with `--request` (armbian/build#11828) and `module_desktops switch` (armbian/configng#1232).

## Build

Cargo uses a patched copy of `i-slint-backend-winit` in `target/`. Make it first:

```sh
make -f debian/rules override_dh_auto_configure
cargo build --release
cargo test --release
```
