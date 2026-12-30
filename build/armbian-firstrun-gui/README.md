# armbian-firstrun-gui

First-run wizard, graphical or in a terminal. The graphical wizard runs on the screen at the first boot, without X11 or Wayland (DRM/KMS, else `/dev/fb0`). The text wizard (`--text`) shows the same pages in a terminal: the Linux console or a serial console.

Which one: the service runs the graphical wizard on desktop images (a display manager is installed: SDDM, LightDM, GDM, the COSMIC greeter or cutefish-dm) and on a touchscreen without a keyboard. On CLI images it runs the text wizard on tty1, also with a screen, in place of the login: no automatic root login shows on the screen, and after the setup tty1 shows the login prompt. Presets that answer everything, no screen, or `/root/provisioning.sh` (it needs the console session) keep the login: `armbian-firstlogin` runs there, and starts the text wizard itself. A serial console or SSH login also gets the text wizard. `MODE=auto|graphical|text` in the configuration and the kernel option `armbian.firstrun=graphical|text` override it. `armbian-firstrun-gui --should-run` prints the decision.

It asks for a wireless network (only without a connection), the user account and shell (zsh when it is installed, else bash), and the time zone, locale and keyboard. The wizard shows the IP address, for SSH. The location preselects the time zone, locale and keyboard. Without a network, the image defaults stay. They also stay with `SET_LANG_BASED_ON_LOCATION=n` in `/root/.not_logged_in_yet`: the wizard then asks no location service. With `ONLINE_LOOKUPS=no` in `/etc/default/armbian-online-lookups` that is the default, and the network check looks for a default route only: it asks no server.

The wizard is a frontend. It writes `PRESET_*` variables to `/root/.not_logged_in_yet` and runs `armbian-firstlogin`, which applies them. When presets answer everything, the wizard does not start. A login on a serial console or SSH gets the text wizard.

Order: with a network, Quick setup comes first: the username or "@user", the password, and optional settings under Customize. Without a network and with Wi-Fi, the Wi-Fi page comes first. It has the keyboard choice, because the Wi-Fi password uses the keyboard.

Git account (optional, needs a network): type `@user` in the username field for GitHub, or `@user@host` for GitLab, Codeberg or another server. The wizard reads public data only: the SSH keys (`https://<host>/<user>.keys`), the display name, and a public repository with the name `armbian-dotfiles`. The fixed name keeps it apart from a `dotfiles` repository for other systems. The account fills in the name and username. The wizard writes `PRESET_USER_KEY` (the keys URL) and `PRESET_DOTFILES_URL` (the repository), only for the items that exist. `armbian-firstlogin` puts the keys into `authorized_keys`. It clones and applies the repository as the user only when it supports `PRESET_DOTFILES_URL` (armbian/build#11435); an older one ignores the preset.

GitHub sign-in (optional): a found GitHub account offers "Sign in" (text wizard: F3). The wizard shows the code, the page and a QR code of the page (OAuth device flow, app "Armbian"). The text wizard draws the QR code in half blocks where it fits, and needs a font with them (not on an ASCII terminal). On Set up, it makes an SSH key of the device and adds it to the account as a signing key: by default the device only signs commits, and the sign-in asks only for `write:ssh_signing_key` and `user:email`. "Push from this device" (graphical: a check box on the account page; text: Customize) also adds the key as an authentication key and keeps the GitHub CLI login; that key can push to every repository of the account. A change of the option ends the sign-in, because its scopes differ. It writes `PRESET_GIT_HOME`: a root-only directory in `/run` with the key, `known_hosts` and the commit email, and with push the gh login and the file `push`. `armbian-firstlogin` installs them for the user (armbian/build). Without a sign-in, a found account still sets the git name (the full name) and email: `PRESET_GIT_EMAIL`, the public email of the profile, or on GitHub the noreply address. The SSH keys of the account go to `/run/armbian-firstrun-gui.keys` and `PRESET_USER_KEY` points to it, so `armbian-firstlogin` does not download them again. A dry run signs in, but adds no key. The sign-in shows only with an `armbian-firstlogin` that installs `PRESET_GIT_HOME` (armbian/build#11629). A failed GitHub setup does not stop the account setup: the last page shows why.

## Use

- Image: install the package, for example in the package list of a desktop. The service starts only while `/root/.not_logged_in_yet` exists.
- Test without changes: `armbian-firstrun-gui --dry-run` as root on a free console (`chvt 8; systemd-run armbian-firstrun-gui --dry-run`). The answers go to `/tmp/armbian-firstrun-gui.preset`.
- Theme: `/etc/armbian/firstrun-gui.conf` (`BACKGROUND`, `LOGO`, `TITLE`, `FONT`, `ACCENT`, `MODE`).
- Display mode: the graphical wizard uses the mode that `video=` on the kernel command line sets, for example `video=HDMI-A-1:1920x1080@60` in `extraargs` of `/boot/armbianEnv.txt`. Without it, it uses the preferred mode of the display. `SLINT_DRM_OUTPUT` and `SLINT_DRM_MODE` in the environment override both.
- Text wizard: `armbian-firstrun-gui --text [--dry-run]` in a terminal. On a large Linux console it loads a larger Terminus font and restores the font at the end. A serial line without a size gets the size of the terminal, else 80x24. Ctrl-C leaves to the text prompts of `armbian-firstlogin`.
- Languages: the language follows the locale (detected or chosen). F2, or the button in the top corner, switches to English and back. The Linux console shows Chinese, Japanese and Korean in English: it has no font for them.
- Screen keyboard: available when a touchscreen is detected. A mouse or touchpad alone does not enable it.
  Device detection follows udev events, including touchscreens that become available after the wizard starts.
  Tap a text field to type. Use Shift for capitals and 123 for numbers and symbols.
  Hide closes it; tapping the field opens it again. Physical typing also hides it.
  Hide the keyboard to change the shell or region settings on the account page.
  The screen keyboard uses a fixed US layout. The keyboard layout setting controls the physical keyboard.

## Develop

Run `make -f debian/rules override_dh_auto_configure` before a Cargo build.
It downloads the LinuxKMS backend, checks its SHA256 and applies the rotated-input fix.
The patched source stays under `target/`. Other crate dependencies use Cargo as usual.

`cargo build --features dev` draws in an X11 window. `FRG_FAKE_WIFI=1` shows fake wireless networks. Keep `rust-version` at the oldest Rust that Slint and the releases allow (1.95; trixie: `rustc-web` 1.96): `resolver = "3"` keeps `Cargo.lock` compatible.

Code: `src/wizard.rs` (answers, rules, page order, presets; no Slint), `src/main.rs` (the window), `src/tui.rs` (the text wizard), `src/i18n.rs` (translations), `src/data.rs` (lists, location), `src/git.rs` (git account lookup), `src/wifi.rs` (NetworkManager or netplan), `ui/app.slint` (layout).

Translations: `po/<lang>/LC_MESSAGES/armbian-firstrun-gui.po`, for both front ends. Mark a text with `@tr()` in Slint, `tr()`, `trn()` or `n_()` in Rust, then run `python3 po/update.py`: it updates the template and lists the missing translations. Keyboard names: `po/xkeyboard-config/`, from `python3 po/xkb.py`.
