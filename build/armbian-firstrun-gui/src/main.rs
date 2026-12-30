//! Armbian first-run wizard.
//!
//! The wizard is a frontend only. It writes the answers as PRESET_* variables to
//! /root/.not_logged_in_yet and runs armbian-firstlogin, which applies them unattended.
//! Network is optional: without it, the values start from the image defaults.
//! The logic is in the wizard module. This file shows it with Slint.

mod clone;
mod data;
mod git;
mod github;
mod i18n;
mod osk;
mod tui;
mod wifi;
mod wizard;

use slint::{ComponentHandle, ModelRc, SharedString, StandardListViewItem, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::fs;
use std::os::fd::AsFd;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use i18n::{fill, tr};
use wizard::{Msg, Wizard, PAGE_ACCOUNT, PAGE_APPLY, PAGE_CHECK, PAGE_INSTALL, PAGE_REGION, PAGE_WIFI};

slint::include_modules!();

const DEFAULT_FONT: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";

/// The page "Applying settings" shows for this time at least: it must not flash.
const APPLY_MIN: std::time::Duration = std::time::Duration::from_millis(1500);

struct Args {
    preset: String,
    config: String,
    firstlogin: String,
    dry_run: bool,
    /// The wizard in the terminal, not on the screen.
    text: bool,
    /// Only answer: does the service start a wizard? Exit code 0: yes.
    should_run: bool,
    /// The service: the graphical wizard, or the text wizard on tty1 (see decide()).
    service: bool,
    /// The text wizard with fake data, screen by screen. No setup.
    demo: bool,
}

fn args() -> Args {
    let mut a = Args { preset: wizard::PRESET.into(), config: wizard::CONFIG.into(), firstlogin: wizard::FIRSTLOGIN.into(), dry_run: false, text: false, should_run: false, service: false, demo: false };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--dry-run" => a.dry_run = true,
            "--text" => a.text = true,
            "--should-run" => a.should_run = true,
            "--service" => a.service = true,
            "--demo" => {
                a.demo = true;
                a.text = true;
                a.dry_run = true;
            }
            "--preset" => a.preset = it.next().unwrap_or_default(),
            "--config" => a.config = it.next().unwrap_or_default(),
            "--firstlogin" => a.firstlogin = it.next().unwrap_or_default(),
            _ => {
                eprintln!("Usage: armbian-firstrun-gui [--text | --service | --should-run | --demo] [--dry-run] [--preset FILE] [--config FILE] [--firstlogin FILE]");
                std::process::exit(2);
            }
        }
    }
    a
}

/// The wizard and what the window needs besides it.
struct State {
    w: Wizard,
    /// Draws without X11 or Wayland: a new layout needs a restart.
    kms: bool,
    /// The account whose picture the window shows: the value of `filled` then.
    avatar_shown: Cell<i32>,
    /// English instead of the language of the locale.
    english: bool,
}

/// Match touchscreen event devices on the seat used by the LinuxKMS backend.
fn is_touchscreen(device: &udev::Device) -> bool {
    device.sysname().to_string_lossy().starts_with("event")
        && device.devnode().is_some()
        && device.property_value("ID_INPUT_TOUCHSCREEN").is_some_and(|value| value == "1")
        && device.property_value("ID_SEAT").is_none_or(|seat| seat == "seat0")
        && device.property_value("LIBINPUT_IGNORE_DEVICE").is_none_or(|value| value != "1")
}

fn touchscreens() -> std::io::Result<BTreeSet<PathBuf>> {
    let mut devices = udev::Enumerator::new()?;
    devices.match_subsystem("input")?;
    devices.match_sysname("event*")?;
    devices.match_property("ID_INPUT_TOUCHSCREEN", "1")?;
    Ok(devices.scan_devices()?.filter(is_touchscreen).map(|device| device.syspath().to_owned()).collect())
}

fn monitor_touchscreens(ui: &slint::Weak<AppWindow>) -> std::io::Result<()> {
    use nix::poll::{poll, PollFd, PollFlags, PollTimeout};

    // Subscribe before scanning so devices probed during startup are not missed.
    // Udev events include device classification, unlike raw kernel events.
    let monitor = udev::MonitorBuilder::new()?.match_subsystem("input")?.listen()?;
    let mut fds = [PollFd::new(monitor.as_fd(), PollFlags::POLLIN)];
    let mut devices = touchscreens()?;
    loop {
        let present = !devices.is_empty();
        if ui.upgrade_in_event_loop(move |ui| ui.global::<InputCapabilities>().set_has_touchscreen(present)).is_err() {
            return Ok(());
        }
        loop {
            match poll(&mut fds, PollTimeout::NONE) {
                Ok(_) => break,
                Err(nix::errno::Errno::EINTR) => continue,
                Err(e) => return Err(e.into()),
            }
        }
        let events = fds[0].revents().unwrap_or(PollFlags::empty());
        if events.intersects(PollFlags::POLLERR | PollFlags::POLLHUP | PollFlags::POLLNVAL) {
            return Err(std::io::Error::other("input device monitor disconnected"));
        }
        for event in monitor.iter() {
            // A remove event is authoritative even if sysfs still contains the device.
            if event.event_type() == udev::EventType::Remove || !is_touchscreen(&event) {
                devices.remove(event.syspath());
            } else {
                devices.insert(event.syspath().to_owned());
            }
        }
    }
}

/// Copy the input of the window to the wizard.
fn pull(ui: &AppWindow, w: &mut Wizard) {
    let f = &mut w.form;
    f.account = ui.get_account().into();
    f.realname = ui.get_realname().into();
    f.username = ui.get_username().into();
    f.password = ui.get_password().into();
    f.password2 = ui.get_password2().into();
    f.shell = ui.get_shell().into();
    f.import_keys = ui.get_import_keys();
    f.import_dotfiles = ui.get_import_dotfiles();
    f.root_ssh_key_only = ui.get_root_ssh_key_only();
    if let Some(item) = usize::try_from(ui.get_desk_index()).ok().and_then(|i| w.desk.all.get(i)) {
        w.desk.value = item.value.clone();
        w.tier = ui.get_desk_tier().into();
    }
    if let Some(k) = usize::try_from(ui.get_kern_index()).ok().and_then(|i| w.kernels.get(i)) {
        w.kernel = k.branch.clone();
    }
    // A change during a sign-in starts a new one: its scopes were for the other mode.
    if let Some((id, cancel)) = w.set_gh_push(ui.get_gh_push()) {
        wizard::spawn_signin(&w.tx, id, cancel, w.form.gh_push);
    }
}

/// The desktop list: the account page offers it on an image, the install page on a live ISO.
fn show_desktops(ui: &AppWindow, w: &Wizard) {
    let strings = |v: Vec<String>| ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()));
    ui.set_desk_names(strings(w.desk.all.iter().map(|i| i.value.clone()).collect()));
    ui.set_desk_titles(strings(w.desk.all.iter().map(|i| i.label.clone()).collect()));
    ui.set_desk_details(strings(w.desk_details.clone()));
    let now = w.desk.all.iter().position(|i| i.value == w.desk_now).map_or(-1, |p| p as i32);
    ui.set_desk_now(now);
    ui.set_desk_index(w.desk.current());
    ui.set_tier_now(w.tier_now.as_str().into());
    ui.set_desk_tier(w.tier.as_str().into());
    ui.set_desk_live(clone::live());
}

/// The kernel list of the account page: the newest kernel of each branch. Nothing to
/// choose, or no network: no list, and the page offers no kernel.
fn show_kernels(ui: &AppWindow, w: &Wizard) {
    let strings = |v: Vec<String>| ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()));
    if !w.kernel_offer() {
        ui.set_kern_titles(strings(vec![]));
        ui.set_kern_now(-1);
        return;
    }
    ui.set_kern_titles(strings(w.kernels.iter().map(|k| format!("{} · {}", k.branch, k.linux)).collect()));
    let detail = |b: &str| Some(wizard::kernel_detail(b)).filter(|d| !d.is_empty()).map(tr).unwrap_or_default();
    ui.set_kern_details(strings(w.kernels.iter().map(|k| detail(&k.branch)).collect()));
    let at = |b: &str| w.kernels.iter().position(|k| k.branch == b).map_or(-1, |p| p as i32);
    ui.set_kern_now(at(&w.kernel_now.branch));
    ui.set_kern_index(at(&w.kernel));
}

/// The branch of the kernel row: "edge · 7.3.8" gives "edge".
fn kernel_pick(ui: &AppWindow) -> Option<String> {
    use slint::Model;
    let title = usize::try_from(ui.get_kern_index()).ok().and_then(|i| ui.get_kern_titles().row_data(i))?;
    title.split(" · ").next().map(str::to_string)
}

/// A live ISO: the copy takes the switch request to the target. Its first boot switches
/// the desktop. No change: no request. Ok: the desktop and tier of the request.
fn desktop_request(ui: &AppWindow) -> Result<Option<(String, String)>, String> {
    use slint::Model;
    let (i, now) = (ui.get_desk_index(), ui.get_desk_now());
    let name = usize::try_from(i).ok().and_then(|i| ui.get_desk_names().row_data(i));
    let tier = ui.get_desk_tier();
    match name {
        Some(name) if now >= 0 && (i != now || tier != ui.get_tier_now()) => {
            let text = format!("DESKTOP={}\nDESKTOP_TIER={}\n", wizard::shell_quote(&name), wizard::shell_quote(&tier));
            fs::create_dir_all("/etc/armbian/desktop").and_then(|()| fs::write(wizard::DESKTOP_SWITCH, text)).map_err(|e| e.to_string())?;
            Ok(Some((name.to_string(), tier.to_string())))
        }
        _ => match fs::remove_file(wizard::DESKTOP_SWITCH) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(None),
        },
    }
}

/// The packages of the new desktop go to the apt cache of the live ISO. The copy takes
/// them along: the first boot only installs. A failure only costs time: the first boot
/// downloads them.
fn desktop_download(de: &str, tier: &str) {
    let ok = Command::new("armbian-config")
        .args(["--api", "module_desktops", "switch", &format!("de={de}"), &format!("tier={tier}"), "stage=download"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        eprintln!("desktop download for {de} failed: the first boot downloads the packages");
    }
}

/// Show the wizard in the window. A text property changes only when its value changes:
/// a field that the user types in keeps its cursor.
fn push(ui: &AppWindow, st: &State) {
    let w = &st.w;
    macro_rules! text {
        ($get:ident, $set:ident, $v:expr) => {
            if ui.$get().as_str() != $v.as_str() {
                ui.$set($v.as_str().into());
            }
        };
    }
    let (f, g) = (&w.form, &w.git);
    text!(get_realname, set_realname, f.realname);
    text!(get_username, set_username, f.username);
    text!(get_shell, set_shell, f.shell);
    ui.set_import_keys(f.import_keys);
    ui.set_import_dotfiles(f.import_dotfiles);
    ui.set_root_ssh_key_only(f.root_ssh_key_only);
    ui.set_gh_push(f.gh_push);
    text!(get_ip_address, set_ip_address, w.ip);
    ui.set_git_title(g.title.as_str().into());
    // The dotfiles page has its own line in the card.
    let (detail, link) = g.detail.split_once('\n').unwrap_or((g.detail.as_str(), ""));
    ui.set_git_detail(detail.into());
    ui.set_git_link(link.into());
    ui.set_git_found(g.found);
    ui.set_git_warn(g.warn);
    ui.set_git_checking(g.checking);
    ui.set_git_name(g.name.as_str().into());
    ui.set_git_username(g.username.as_str().into());
    ui.set_git_source(g.source.as_str().into());
    ui.set_git_keys(g.keys);
    ui.set_git_keys_url(g.keys_url.as_str().into());
    ui.set_git_dotfiles_url(g.dotfiles_url.as_str().into());
    match g.avatar.as_deref() {
        None => ui.set_git_has_avatar(false),
        Some(bytes) if st.avatar_shown.get() != g.filled => match round_avatar(bytes) {
            Some(img) => {
                ui.set_git_avatar(img);
                ui.set_git_has_avatar(true);
            }
            None => ui.set_git_has_avatar(false),
        },
        Some(_) => {}
    }
    st.avatar_shown.set(g.filled);
    // The focus moves to the password on a new account: set it last.
    if ui.get_git_filled() != g.filled {
        ui.set_git_filled(g.filled);
    }
    ui.set_gh_offered(w.signin_offered());
    let (state, code, uri, message) = match &w.signin {
        wizard::SignIn::Idle => (0, "", "", String::new()),
        wizard::SignIn::Starting => (1, "", "", String::new()),
        wizard::SignIn::Code(d) => (2, d.user_code.as_str(), d.uri.as_str(), String::new()),
        wizard::SignIn::Done(s) => (3, "", "", fill(&tr("Signed in as {}. Commits use {}."), &[&s.login, &s.email])),
        wizard::SignIn::Failed(e) => (4, "", "", e.clone()),
    };
    if ui.get_gh_code().as_str() != code {
        ui.set_gh_code(code.into());
        if let Some(img) = (!uri.is_empty()).then(|| qr_image(uri)).flatten() {
            ui.set_gh_qr(img);
        }
    }
    // The page without "https://": shorter to read and to type.
    ui.set_gh_uri(uri.trim_start_matches("https://").into());
    ui.set_gh_state(state);
    ui.set_gh_message(message.into());
    ui.set_account_error(w.account_error.as_str().into());
    ui.set_can_apply(w.can_apply);
}

/// Write the preset file with `vars`, then run armbian-firstlogin. Its last lines go to the
/// log on the page. `github`: the signed-in account, the username and push. The SSH key of
/// the device goes to the account first. A failure there does not stop the setup.
fn run_firstlogin(ui: &AppWindow, firstlogin: &str, preset: &str, mut vars: Vec<(&'static str, String)>, github: Option<(github::SignedIn, String, bool)>, kernel: Option<String>) {
    let weak = ui.as_weak();
    let (firstlogin, preset) = (firstlogin.to_string(), preset.to_string());
    std::thread::spawn(move || {
        let start = std::time::Instant::now();
        let _ = weak.upgrade_in_event_loop(move |ui| ui.set_progress(0.05));
        // A copy to another drive needs the small system: the wizard resizes later. The
        // drive scan can still run: wait here, not on the thread that draws.
        if !clone::wait_targets().is_empty() {
            vars.push((clone::DEFER_VAR, "1".into()));
        }
        if let Err(e) = wizard::write_preset(&preset, &vars) {
            let text = fill(&tr("Cannot write {}: {}"), &[&preset, &e.to_string()]);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_log(text.into());
                ui.set_busy(false);
                ui.set_failed(true);
            });
            return;
        }
        let mut lines: Vec<String> = Vec::new();
        // A skipped GitHub setup: the account setup goes on, the page shows why at the end.
        let mut skipped = None;
        // A note on the GitHub setup that went on: the push key is not on the security key.
        let mut note: Option<String> = None;
        if let Some((g, user, gh_push)) = github {
            let w = weak.clone();
            let touch = move |on: bool| {
                let text = if on { tr("Touch the security key: it makes the GitHub push key.") } else { String::new() };
                let _ = w.upgrade_in_event_loop(move |ui| ui.set_apply_touch(text.into()));
            };
            let done = github::prepare(&g, &user, gh_push, touch).and_then(|n| {
                vars.push(("PRESET_GIT_HOME", github::BUNDLE.into()));
                wizard::write_preset(&preset, &vars).map(|()| n).map_err(|e| e.to_string())
            });
            match done {
                Ok(n) => note = n,
                Err(e) => {
                    let text = fill(&tr("GitHub setup skipped: {}"), &[&e]);
                    lines.push(text.clone());
                    skipped = Some(text);
                }
            }
        }
        let result = wizard::run_firstlogin(&firstlogin, false, |progress, line| {
            lines.push(line.to_string());
            // The log shows only after a failure.
            let text = lines[lines.len().saturating_sub(12)..].join("\n");
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_log(text.into());
                ui.set_progress(progress);
            });
        });
        // The new kernel starts after a restart: the page offers it.
        let restart = matches!(result, Ok(true)) && kernel.is_some_and(|b| wizard::kernel_installed(&b));
        match result {
            Ok(true) if skipped.is_some() || note.is_some() || restart => {
                // The account is ready, GitHub is not, or the kernel changed: the user reads
                // why, then closes or restarts.
                let mut parts = vec![];
                if let Some(s) = skipped {
                    parts.push(format!("{s}\n\n{}", github::later_steps()));
                }
                if let Some(n) = note {
                    parts.push(n);
                }
                if restart {
                    parts.push(tr("The new kernel starts after a restart."));
                }
                let text = parts.join("\n\n");
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_progress(1.0);
                    ui.set_log(text.into());
                    ui.set_busy(false);
                    ui.set_restart_offer(restart);
                    ui.set_warned(true);
                    ui.set_finished(true);
                });
            }
            Ok(true) => {
                // Success: the line goes to its end, then the wizard gives the screen to tty1
                // or to the display manager. A very fast setup stays in view for a moment.
                let _ = weak.upgrade_in_event_loop(|ui| ui.set_progress(1.0));
                let end = std::time::Duration::from_millis(600);
                std::thread::sleep(end.max(APPLY_MIN.saturating_sub(start.elapsed())));
                // Another drive for a copy: the user chooses first.
                if !clone::targets().is_empty() {
                    let _ = weak.upgrade_in_event_loop(|ui| show_install(&ui));
                    return;
                }
                std::process::exit(0);
            }
            Ok(false) => {
                let _ = weak.upgrade_in_event_loop(|ui| {
                    ui.set_busy(false);
                    ui.set_failed(true);
                });
            }
            Err(msg) => {
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_log(msg.into());
                    ui.set_busy(false);
                    ui.set_failed(true);
                });
            }
        }
    });
}

/// SIGTERM or SIGHUP in the graphical wizard. During a copy: the wizard ends after the
/// copy. Else the default action.
extern "C" fn on_stop(sig: nix::libc::c_int) {
    if clone::COPYING.load(std::sync::atomic::Ordering::SeqCst) {
        clone::STOPPED.store(true, std::sync::atomic::Ordering::SeqCst);
        return;
    }
    // SAFETY: signal() and raise() are async-signal-safe.
    unsafe {
        nix::libc::signal(sig, nix::libc::SIG_DFL);
        nix::libc::raise(sig);
    }
}

/// Page 5: copy this system to another drive, or keep running from this media.
fn show_install(ui: &AppWindow) {
    // A live ISO keeps nothing: row 0 says so.
    let keep = if clone::live() { tr("Changes are lost at power-off.") } else { clone::source_label() };
    let mut rows = vec![SharedString::from(keep)];
    rows.extend(clone::targets().iter().map(|t| SharedString::from(t.label.as_str())));
    ui.set_install_rows(ModelRc::new(VecModel::from(rows)));
    let mut devs = vec![SharedString::new()];
    devs.extend(clone::targets().iter().map(|t| SharedString::from(t.dev.as_str())));
    ui.set_install_devs(ModelRc::new(VecModel::from(devs)));
    // Row 0 keeps this media. Then 1: copy (or install) to the whole drive, 2: install next to Windows.
    let mut kinds = vec![0];
    kinds.extend(clone::targets().iter().map(|t| if matches!(t.kind, clone::Kind::Dual(_)) { 2 } else { 1 }));
    ui.set_install_kinds(ModelRc::new(VecModel::from(kinds)));
    ui.set_install_dual(false);
    ui.set_install_live(clone::live());
    ui.set_install_choice(0);
    ui.set_install_state(0);
    ui.set_install_off(false);
    ui.set_install_sure(false);
    ui.set_install_error("".into());
    ui.set_progress(0.0);
    ui.set_page(PAGE_INSTALL);
}

/// The button of page 5: the choice, the confirmation, the copy, the power-off.
fn install_go(ui: &AppWindow) {
    let targets = clone::targets();
    match ui.get_install_state() {
        0 => {
            let choice = ui.get_install_choice();
            match usize::try_from(choice - 1).ok().and_then(|i| targets.get(i)) {
                Some(t) => {
                    ui.set_install_dev(t.dev.as_str().into());
                    ui.set_install_sure(false);
                    if let clone::Kind::Dual(d) = &t.kind {
                        ui.set_install_size_min(d.min.try_into().unwrap_or(i32::MAX));
                        ui.set_install_size_max(d.max.try_into().unwrap_or(i32::MAX));
                        ui.set_install_size(d.start().try_into().unwrap_or(i32::MAX));
                        ui.set_install_free_mib(d.free_mib.try_into().unwrap_or(i32::MAX));
                        ui.set_install_after_mib(d.after_mib.try_into().unwrap_or(i32::MAX));
                        ui.set_install_blocker(d.blocker.as_str().into());
                        // Where Armbian goes: 0 a new partition, then the Linux installs to replace.
                        let mut places = vec![SharedString::new()];
                        places.extend(d.replace.iter().map(|o| SharedString::from(o.label())));
                        ui.set_install_places(ModelRc::new(VecModel::from(places)));
                        let mut parts = vec![SharedString::new()];
                        parts.extend(d.replace.iter().map(|o| SharedString::from(o.parts.join(", "))));
                        ui.set_install_place_parts(ModelRc::new(VecModel::from(parts)));
                        let mut gib = vec![0];
                        gib.extend(d.replace.iter().map(|o| i32::try_from(o.gib()).unwrap_or(i32::MAX)));
                        ui.set_install_place_gib(ModelRc::new(VecModel::from(gib)));
                        // No room for a new partition: the first Linux install is the choice.
                        let full = d.max < d.min && d.blocker.is_empty();
                        ui.set_install_place(i32::from(full && !d.replace.is_empty()));
                    }
                    ui.set_install_dual(matches!(t.kind, clone::Kind::Dual(_)));
                    // The copy starts only with u-boot in SPI: a second confirmation.
                    ui.set_install_spi(t.spi);
                    ui.set_install_spi_sure(false);
                    // Advanced: the file systems and encryption that armbian-install offers here.
                    let adv = t.adv.clone().unwrap_or_default();
                    let mut fs: Vec<SharedString> = adv.fs.iter().map(|f| SharedString::from(f.as_str())).collect();
                    ui.set_install_adv(!fs.is_empty());
                    // The copy on an installed system: "as is" first, the copy. A file system
                    // or encryption makes it an install.
                    let as_is = if matches!(t.kind, clone::Kind::Copy) && !clone::live() && !fs.is_empty() { tr("as is") } else { String::new() };
                    if !as_is.is_empty() {
                        fs.insert(0, as_is.as_str().into());
                    }
                    ui.set_install_fs_copy(as_is.as_str().into());
                    // Else the first file system that armbian-install offers: its default. On a
                    // live ISO with a btrfs image that is btrfs, the clone of the image.
                    let first = adv.fs.first().map(String::as_str).unwrap_or("ext4");
                    ui.set_install_fs(if as_is.is_empty() { first.into() } else { as_is.as_str().into() });
                    ui.set_install_fs_list(ModelRc::new(VecModel::from(fs)));
                    ui.set_install_crypt(adv.crypt);
                    ui.set_install_key_offer(adv.key);
                    ui.set_install_key_present(adv.key && clone::key_present());
                    ui.set_install_key(false);
                    ui.set_install_login_key(true);
                    ui.set_install_recovery("".into());
                    ui.set_install_recovery_uuid("".into());
                    ui.set_install_recovery_sure(false);
                    ui.set_install_recovery_missing(false);
                    ui.set_install_sticks(ModelRc::default());
                    ui.set_install_stick_devs(ModelRc::default());
                    ui.set_install_stick_state(0);
                    ui.set_install_stick_msg("".into());
                    ui.set_install_adv_open(false);
                    ui.set_install_encrypt(false);
                    ui.set_install_pass("".into());
                    ui.set_install_pass2("".into());
                    ui.set_install_state(1);
                }
                None => {
                    clone::keep();
                    std::process::exit(0);
                }
            }
        }
        1 if ui.get_install_ok() => {
            let Some(t) = usize::try_from(ui.get_install_choice() - 1).ok().and_then(|i| targets.get(i)).cloned() else { return };
            let replace = match &t.kind {
                clone::Kind::Dual(d) => usize::try_from(ui.get_install_place() - 1)
                    .ok()
                    .and_then(|i| d.replace.get(i))
                    .map(|o| o.parts.join(","))
                    .unwrap_or_default(),
                clone::Kind::Copy => String::new(),
            };
            let c = clone::Choice {
                replace,
                size: u32::try_from(ui.get_install_size()).unwrap_or(0),
                fs: ui.get_install_fs().to_string(),
                encrypt: ui.get_install_encrypt() && t.adv.as_ref().is_some_and(|a| a.crypt),
                // A security key replaces the passphrase.
                passphrase: if ui.get_install_key_on() { String::new() } else { ui.get_install_pass().to_string() },
                security_key: ui.get_install_key_on(),
                login_user: if ui.get_install_key_on() && ui.get_install_login_key() && !ui.get_dry_run() { ui.get_username().to_string() } else { String::new() },
                shrink_ok: ui.get_install_shrink() && ui.get_install_sure(),
            };
            ui.set_install_error("".into());
            // An installed system copies its own desktop: no request.
            let desk = if ui.get_dry_run() || !clone::live() {
                None
            } else {
                match desktop_request(ui) {
                    Ok(d) => d,
                    Err(e) => {
                        ui.set_install_error(fill(&tr("The desktop choice cannot be saved: {}"), &[&e]).into());
                        return;
                    }
                }
            };
            // A live ISO: the copy takes the kernel request to the installed system.
            let kern = if clone::live() && !ui.get_dry_run() {
                let branch = kernel_pick(ui).filter(|_| ui.get_kern_index() != ui.get_kern_now());
                if let Err(e) = wizard::kernel_request(branch.as_deref()) {
                    ui.set_install_error(fill(&tr("The kernel choice cannot be saved: {}"), &[&e.to_string()]).into());
                    return;
                }
                branch
            } else {
                None
            };
            // The passphrase does not stay in the window.
            ui.set_install_pass("".into());
            ui.set_install_pass2("".into());
            let dual = matches!(t.kind, clone::Kind::Dual(_));
            ui.set_install_state(2);
            // No percentage yet: "Preparing the copy" until the first one.
            ui.set_progress(-1.0);
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                if let Some((de, tier)) = desk {
                    desktop_download(&de, &tier);
                }
                if let Some(b) = kern {
                    wizard::kernel_download(&b);
                }
                let w = weak.clone();
                let login = !c.login_user.is_empty();
                let key_install = c.security_key;
                let r = clone::run(&t, &c, move |p| {
                    let touch = clone::touch_text(login).unwrap_or_default();
                    let _ = w.upgrade_in_event_loop(move |ui| {
                        ui.set_progress(p);
                        ui.set_install_touch(touch.into());
                    });
                });
                let _ = weak.upgrade_in_event_loop(|ui| ui.set_install_touch("".into()));
                // A stop signal came during the copy: the setup is complete, the wizard ends.
                if clone::STOPPED.load(std::sync::atomic::Ordering::SeqCst) {
                    std::process::exit(0);
                }
                let _ = weak.upgrade_in_event_loop(move |ui| match r {
                    Ok(secs) => {
                        let (key, uuid) = clone::take_recovery().unwrap_or_default();
                        // A security key install without its recovery key: no power off.
                        ui.set_install_recovery_missing(key_install && key.is_empty());
                        ui.set_install_recovery(key.into());
                        ui.set_install_recovery_uuid(uuid.into());
                        ui.set_progress(1.0);
                        ui.set_install_seconds(secs.try_into().unwrap_or(i32::MAX));
                        ui.set_install_state(3);
                    }
                    Err(e) => {
                        // A failed install: its recovery key does not stay in /run.
                        let _ = clone::take_recovery();
                        let text = if dual { tr("The install failed: {}") } else { tr("The copy failed: {}") };
                        ui.set_install_error(fill(&text, &[&e]).into());
                        ui.set_install_state(0);
                    }
                });
            });
        }
        // A recovery key: power off only when the user wrote it down.
        3 if !ui.get_install_off() && ui.get_install_off_ok() => {
            // The page shows "Powering off" at once. A failure enables the button again.
            ui.set_install_off(true);
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                if !clone::poweroff() {
                    let _ = weak.upgrade_in_event_loop(|ui| ui.set_install_off(false));
                }
            });
        }
        _ => {}
    }
}

/// Restart with the chosen keyboard layout, so that the passwords use it.
/// `next`: the page after the restart, PAGE_WIFI or PAGE_ACCOUNT.
/// Returns only when the answers cannot be saved: then the page stays, with the error.
fn restart_with_layout(ui: &AppWindow, st: &mut State, next: i32) {
    pull(ui, &mut st.w);
    if let Err(e) = fs::write(wizard::RESUME, st.w.resume_text(next)) {
        ui.set_error(fill(&tr("Cannot save the answers: {}"), &[&e.to_string()]).into());
        return;
    }
    let (layout, variant) = st.w.kb_parts();
    let exe = std::env::current_exe().unwrap_or_else(|_| "/usr/bin/armbian-firstrun-gui".into());
    let _ = ui.hide();
    let err = Command::new(exe).args(std::env::args().skip(1)).env("XKB_DEFAULT_LAYOUT", layout).env("XKB_DEFAULT_VARIANT", variant).exec();
    eprintln!("Cannot restart: {err}");
    std::process::exit(1);
}

/// Show the account page. A new keyboard layout restarts the wizard first.
/// False: the restart failed, the page did not change.
fn goto_account(ui: &AppWindow, st: &mut State) -> bool {
    if st.kms && st.w.layout_changed() {
        restart_with_layout(ui, st, PAGE_ACCOUNT);
        return false;
    }
    ui.set_page(account_page(ui));
    true
}

/// The Customize page opened the region lists: they return to it.
const PAGE_CUSTOMIZE: i32 = 8;
fn account_page(ui: &AppWindow) -> i32 {
    if ui.get_customize_open() { PAGE_CUSTOMIZE } else { PAGE_ACCOUNT }
}

/// Show the Wi-Fi page. A new keyboard layout restarts the wizard first: the password
/// must use it. False: the restart failed, the page did not change.
fn goto_wifi(ui: &AppWindow, st: &mut State) -> bool {
    if st.kms && st.w.layout_changed() {
        restart_with_layout(ui, st, PAGE_WIFI);
        return false;
    }
    ui.set_page(PAGE_WIFI);
    start_scan(ui, st);
    true
}

fn goto(ui: &AppWindow, st: &mut State, page: i32) {
    if page == PAGE_WIFI {
        goto_wifi(ui, st);
    } else {
        goto_account(ui, st);
    }
}

fn start_scan(ui: &AppWindow, st: &State) {
    let Some(iface) = st.w.wifi_iface.clone() else { return };
    ui.set_wifi_busy(true);
    ui.set_wifi_status(tr("Searching for networks").into());
    wizard::spawn_scan(&st.w.tx, iface);
}

/// Start a git lookup after the pause in the typing.
fn lookup_later(debounce: &slint::Timer, tx: &Sender<Msg>, acc: Option<git::Account>) {
    debounce.stop();
    let Some(acc) = acc else { return };
    let tx = tx.clone();
    debounce.start(slint::TimerMode::SingleShot, wizard::GIT_DEBOUNCE, move || wizard::spawn_lookup(&tx, acc.clone()));
}

fn handle(ui: &AppWindow, st: &mut State, msg: Msg, debounce: &slint::Timer) {
    match msg {
        Msg::Checked { id, online, loc, quiet } => {
            pull(ui, &mut st.w);
            let page = st.w.checked(ui.get_page(), id, online, loc, quiet);
            // The network decides whether the kernel shows.
            show_kernels(ui, &st.w);
            if let Some(page) = page {
                goto(ui, st, page);
            }
        }
        Msg::Scanned(Err(e)) => {
            ui.set_wifi_busy(false);
            ui.set_wifi_status("".into());
            ui.set_error(e.into());
        }
        Msg::Scanned(Ok(nets)) => {
            ui.set_wifi_busy(false);
            ui.set_wifi_status(if nets.is_empty() { tr("No networks found.").into() } else { "".into() });
            let rows: Vec<WifiNet> =
                nets.iter().map(|n| WifiNet { ssid: n.ssid.as_str().into(), signal: n.signal, secure: n.secure() }).collect();
            ui.set_wifi_model(ModelRc::new(VecModel::from(rows)));
            ui.set_wifi_current(if nets.is_empty() { -1 } else { 0 });
            ui.set_wifi_password("".into());
            st.w.wifi_nets = nets;
        }
        Msg::Connected(Ok(())) => {
            ui.set_wifi_busy(false);
            if st.w.dry_run {
                // Nothing changed: no network to check.
                goto_account(ui, st);
                return;
            }
            // The account page shows at once, with the new address. The location comes
            // later and fills the region values that the user did not change.
            st.w.set_ip(wizard::ip_addresses());
            goto_account(ui, st);
            st.w.start_check(false);
            pull(ui, &mut st.w);
            let acc = st.w.git_changed();
            lookup_later(debounce, &st.w.tx, acc);
        }
        Msg::Connected(Err(e)) => {
            ui.set_wifi_busy(false);
            ui.set_wifi_status("".into());
            ui.set_error(e.into());
        }
        Msg::Git { acc, result } => {
            st.w.git_answer(acc, result);
        }
        Msg::Device { id, result } => st.w.signin_code(id, result),
        Msg::SignedIn { id, result } => st.w.signin_done(id, result),
        Msg::Desktops(found) => {
            st.w.set_desktops(found);
            show_desktops(ui, &st.w);
        }
        Msg::Kernels(found) => {
            st.w.set_kernels(found);
            show_kernels(ui, &st.w);
        }
    }
}

/// A QR code as an image: black modules on white, with a quiet zone of 2 modules.
fn qr_image(text: &str) -> Option<slint::Image> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let n = code.width();
    let (quiet, scale) = (2usize, 8usize);
    let side = (n + 2 * quiet) * scale;
    let colors = code.to_colors();
    let mut buf = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(side as u32, side as u32);
    for (i, px) in buf.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i % side) / scale, (i / side) / scale);
        let dark = x >= quiet && y >= quiet && x < n + quiet && y < n + quiet && colors[(y - quiet) * n + (x - quiet)] == qrcode::Color::Dark;
        let v = if dark { 0 } else { 255 };
        *px = slint::Rgb8Pixel { r: v, g: v, b: v };
    }
    Some(slint::Image::from_rgb8(buf))
}

/// The profile picture as a round image of 96x96 pixels: the corners are transparent.
/// The software renderer cannot clip a picture to a circle, so the picture itself is round.
fn round_avatar(bytes: &[u8]) -> Option<slint::Image> {
    const N: u32 = 96;
    let img = image::load_from_memory(bytes).ok()?.resize_to_fill(N, N, image::imageops::FilterType::Triangle).to_rgba8();
    let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(N, N);
    let r = N as f32 / 2.0;
    for (i, (dst, src)) in buf.make_mut_slice().iter_mut().zip(img.pixels()).enumerate() {
        let (x, y) = ((i as u32 % N) as f32 + 0.5 - r, (i as u32 / N) as f32 + 0.5 - r);
        // One pixel of soft edge.
        let cover = (r - (x * x + y * y).sqrt()).clamp(0.0, 1.0);
        let a = (src[3] as f32 * cover) as u8;
        *dst = slint::Rgba8Pixel { r: src[0], g: src[1], b: src[2], a };
    }
    Some(slint::Image::from_rgba8(buf))
}

fn screen_modes() -> (String, Vec<(u32, u32)>) {
    let Ok(dir) = fs::read_dir("/sys/class/drm") else { return Default::default() };
    let mut dirs: Vec<_> = dir.flatten().map(|e| e.path()).collect();
    dirs.sort();
    let wanted = std::env::var("SLINT_DRM_OUTPUT").ok();
    dirs.iter()
        .filter(|d| !d.file_name().is_some_and(|n| n.to_string_lossy().contains("-Writeback-")))
        .filter(|d| fs::read_to_string(d.join("status")).is_ok_and(|s| s.trim() == "connected"))
        .filter(|d| {
            let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            wanted.as_ref().is_none_or(|w| name.split_once('-').is_some_and(|(_, n)| n == w))
        })
        .find_map(|d| {
            let modes: Vec<(u32, u32)> = fs::read_to_string(d.join("modes"))
                .ok()?
                .lines()
                .filter_map(|l| {
                    let (w, h) = l.split_once('x')?;
                    Some((w.parse().ok()?, h.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?))
                })
                .collect();
            let name = d.file_name()?.to_string_lossy().split_once('-')?.1.to_string();
            (!modes.is_empty()).then_some((name, modes))
        })
        .unwrap_or_default()
}

/// A DRM card (/dev/dri/card*) for the drm crate.
struct Card(fs::File);
impl std::os::fd::AsFd for Card {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl drm::Device for Card {}
impl drm::control::Device for Card {}

/// The DRM cards that open, in the order of their names.
fn drm_cards() -> Vec<Card> {
    let mut paths: Vec<PathBuf> = fs::read_dir("/dev/dri")
        .map(|dir| dir.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    paths.retain(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("card")));
    paths.sort();
    paths.iter().filter_map(|p| fs::OpenOptions::new().read(true).write(true).open(p).ok().map(Card)).collect()
}

/// Firmware display drivers: the display driver of the board replaces them when it loads.
const FIRMWARE_DRM: &[&str] = &["simpledrm", "efidrm", "ofdrm", "vesadrm"];

/// A DRM card of a display driver, not a firmware one, with a connected output.
fn display_ready() -> bool {
    use drm::control::Device as _;
    use drm::Device as _;
    drm_cards().iter().any(|card| {
        let firmware = card.get_driver().is_ok_and(|d| FIRMWARE_DRM.iter().any(|f| d.name() == *f));
        !firmware
            && card.resource_handles().is_ok_and(|r| {
                r.connectors().iter().any(|&h| {
                    card.get_connector(h, false).is_ok_and(|c| c.state() == drm::control::connector::State::Connected)
                })
            })
    })
}

/// The boot screen is on a firmware display (EFI framebuffer, simple-framebuffer, simpledrm).
fn firmware_display() -> bool {
    use drm::Device as _;
    let fb = fs::read_to_string("/sys/class/graphics/fb0/name").unwrap_or_default();
    matches!(fb.trim(), "EFI VGA" | "simple" | "VESA VGA")
        || drm_cards().iter().any(|card| card.get_driver().is_ok_and(|d| FIRMWARE_DRM.iter().any(|f| d.name() == *f)))
}

/// Some boards load the display driver late, after the root mount. A wizard that starts
/// on the firmware display shows a black screen when the display driver replaces it.
/// Wait up to 10 seconds for the display driver. Also wait without any display: the
/// driver removed the firmware display and did not register its own yet.
fn wait_for_display() {
    // The firmware state first: the driver can remove the firmware display meanwhile.
    let firmware = firmware_display();
    if display_ready() {
        return;
    }
    // A native framebuffer without DRM: no driver comes.
    if !firmware && std::path::Path::new("/dev/fb0").exists() {
        return;
    }
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(10) {
        std::thread::sleep(std::time::Duration::from_millis(250));
        if display_ready() {
            return;
        }
    }
    eprintln!("No display driver after 10 s: the wizard uses the firmware display");
}

/// The mode that `video=` on the kernel command line sets for a connected output, for
/// example `video=HDMI-A-1:1920x1080@60`: the output name, as Slint names it, and the
/// index of the mode in the mode list of the output. The kernel marks this mode as
/// user-defined. Only SLINT_DRM_OUTPUT, when it is set.
fn video_mode() -> Option<(String, usize)> {
    use drm::control::Device as _;
    let wanted = std::env::var("SLINT_DRM_OUTPUT").ok();
    for card in drm_cards() {
        let Ok(resources) = card.resource_handles() else { continue };
        for &handle in resources.connectors() {
            // Without a probe: Slint reads the same mode list, so the index is the same.
            let Ok(info) = card.get_connector(handle, false) else { continue };
            if info.state() != drm::control::connector::State::Connected {
                continue;
            }
            let output = format!("{}-{}", info.interface().as_str(), info.interface_id());
            if wanted.as_ref().is_some_and(|w| *w != output) {
                continue;
            }
            if let Some(index) = info.modes().iter().position(|m| m.mode_type().contains(drm::control::ModeTypeFlags::USERDEF)) {
                return Some((output, index));
            }
        }
    }
    None
}

/// The connected built-in panel (DSI, eDP, LVDS, DPI): its output name, as Slint names it,
/// and the SLINT_KMS_ROTATION for its "panel orientation" (how the panel is mounted).
fn panel_output() -> Option<(String, Option<&'static str>)> {
    use drm::control::Device as _;
    for card in drm_cards() {
        let Ok(resources) = card.resource_handles() else { continue };
        for &handle in resources.connectors() {
            let Ok(info) = card.get_connector(handle, false) else { continue };
            let kind = info.interface().as_str();
            if info.state() != drm::control::connector::State::Connected || !["DSI", "eDP", "LVDS", "DPI"].contains(&kind) {
                continue;
            }
            // Slint turns the picture to the right with 90, to the left with 270.
            let rotation = card.get_properties(handle).ok().and_then(|props| {
                props.iter().find_map(|(&id, &raw)| {
                    let prop = card.get_property(id).ok()?;
                    if prop.name().to_bytes() != b"panel orientation" {
                        return None;
                    }
                    let drm::control::property::ValueType::Enum(values) = prop.value_type() else { return None };
                    let (_, entries) = values.values();
                    match entries.iter().find(|e| e.value() == raw)?.name().to_bytes() {
                        b"Upside Down" => Some("180"),
                        b"Left Side Up" => Some("270"),
                        b"Right Side Up" => Some("90"),
                        _ => None,
                    }
                })
            });
            return Some((format!("{kind}-{}", info.interface_id()), rotation));
        }
    }
    None
}

/// Sets SLINT_DRM_MODE (the size of a smaller mode with the same aspect) or SLINT_SCALE_FACTOR.
/// The size, not the index: sysfs lists modes that the kernel does not give to Slint (the
/// same size again with another picture aspect), so the indexes differ.
fn choose_mode() {
    if std::env::var_os("SLINT_DRM_MODE").is_some() || std::env::var_os("SLINT_SCALE_FACTOR").is_some() {
        return;
    }
    let (output, modes) = screen_modes();
    let Some(&(pw, ph)) = modes.first() else { return };
    // A panel turned by 90 degrees: its width is the height of the picture.
    let turned = std::env::var("SLINT_KMS_ROTATION").is_ok_and(|r| r == "90" || r == "270");
    let height = |(w, h): (u32, u32)| if turned { w } else { h };
    let picture_height = height((pw, ph));
    if picture_height <= 1200 {
        return;
    }
    let smaller = modes
        .iter()
        .filter(|&&(w, h)| (720..=1200).contains(&height((w, h))) && w * ph == h * pw)
        .max_by_key(|&&(w, h)| w * h);
    match smaller {
        Some((w, h)) => {
            // The mode belongs to this display: Slint must use the same one.
            std::env::set_var("SLINT_DRM_OUTPUT", output);
            std::env::set_var("SLINT_DRM_MODE", format!("{w}x{h}"));
        }
        None => {
            let scale = ((picture_height as f32 / 900.0) * 4.0).floor() / 4.0;
            std::env::set_var("SLINT_SCALE_FACTOR", scale.to_string());
        }
    }
}

/// Display managers, as armbian-firstlogin looks for them: a desktop image.
/// COSMIC: the cosmic-greeter unit (greetd).
const DISPLAY_MANAGERS: [&str; 5] = [
    "/usr/bin/sddm",
    "/usr/sbin/lightdm",
    "/usr/sbin/gdm3",
    "/usr/lib/systemd/system/cosmic-greeter.service",
    "/usr/bin/cutefish-dm",
];

/// True when an input device on seat0 has the udev property set to 1.
fn input_with(property: &str) -> bool {
    let Ok(mut e) = udev::Enumerator::new() else { return false };
    if e.match_subsystem("input").is_err() || e.match_property(property, "1").is_err() {
        return false;
    }
    e.scan_devices().map(|mut d| d.any(|d| d.property_value("ID_SEAT").is_none_or(|s| s == "seat0"))).unwrap_or(false)
}

/// What the service runs at boot.
#[derive(PartialEq)]
enum Mode {
    Graphical,
    /// The text wizard on tty1, in place of the login.
    Text,
    /// Nothing: tty1 starts with its login, which runs armbian-firstlogin.
    Login,
}

/// /root/provisioning.sh: armbian-firstlogin runs it at its end, in the login on the console.
const PROVISIONING: &str = "/root/provisioning.sh";
/// The text wizard of the service ended without a setup (Ctrl-C, an error). The login on
/// tty1 then asks with the text prompts of armbian-firstlogin, not with the wizard again.
const TEXT_LEFT: &str = "/run/armbian-firstrun-gui.text-left";

/// What the service runs, and why (for the journal).
/// - Presets that answer everything, or no screen: the login (armbian-firstlogin).
/// - The kernel option armbian.firstrun=graphical|text, then MODE= of the configuration.
/// - auto: a desktop image (a display manager), or a touchscreen without a keyboard:
///   graphical. A CLI image: the text wizard on tty1, also with a screen.
/// - /root/provisioning.sh: the login, also for text. The script needs the console session.
fn decide(conf: &std::collections::BTreeMap<String, String>, preset: &std::collections::BTreeMap<String, String>) -> (Mode, &'static str) {
    let has = |k: &str| preset.get(k).is_some_and(|v| !v.is_empty());
    if has("PRESET_ROOT_PASSWORD") || has("PRESET_USER_NAME") {
        return (Mode::Login, "presets: armbian-firstlogin applies them");
    }
    // Render-only cards and disconnected connectors cannot show a wizard.
    let screen = !screen_modes().1.is_empty() || std::path::Path::new("/dev/fb0").exists();
    if !screen {
        return (Mode::Login, "no screen");
    }
    let text = |why| if std::path::Path::new(PROVISIONING).exists() { (Mode::Login, "a provisioning script: it runs in the login") } else { (Mode::Text, why) };
    let cmdline = fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let forced = cmdline.split_whitespace().find_map(|w| w.strip_prefix("armbian.firstrun=")).map(str::to_string);
    match forced.as_deref().or(conf.get("MODE").map(|m| m.as_str())).unwrap_or("auto") {
        "graphical" => return (Mode::Graphical, "graphical mode is set"),
        "text" => return text("text mode is set"),
        _ => {}
    }
    if DISPLAY_MANAGERS.iter().any(|p| std::path::Path::new(p).exists()) {
        return (Mode::Graphical, "desktop image");
    }
    if input_with("ID_INPUT_TOUCHSCREEN") && !input_with("ID_INPUT_KEYBOARD") {
        return (Mode::Graphical, "touchscreen without a keyboard");
    }
    text("CLI image")
}

/// The text wizard of the service: tty1 is its terminal, as a getty would set it up.
fn attach_tty1() -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let tty = fs::OpenOptions::new().read(true).write(true).open("/dev/tty1")?;
    let fd = tty.as_raw_fd();
    // SAFETY: plain setsid, ioctl and dup2 on a file descriptor that stays open (forget below).
    unsafe {
        // systemd starts the service in a new session without a terminal: take tty1.
        nix::libc::setsid();
        nix::libc::ioctl(fd, nix::libc::TIOCSCTTY, 1);
        for target in 0..3 {
            if nix::libc::dup2(fd, target) < 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
    }
    std::mem::forget(tty);
    if std::env::var("TERM").map_or(true, |t| t.is_empty() || t == "dumb") {
        std::env::set_var("TERM", "linux");
    }
    Ok(())
}

fn main() {
    let a = args();
    if a.should_run {
        let (mode, why) = decide(&wizard::read_vars(&a.config), &wizard::read_vars(&a.preset));
        match mode {
            Mode::Graphical => println!("first-run wizard: graphical ({why})"),
            Mode::Text => println!("first-run wizard: text on tty1 ({why})"),
            Mode::Login => {
                println!("no first-run wizard at boot: {why}");
                std::process::exit(1);
            }
        }
        return;
    }
    // The service decides again: a provisioning script or presets can appear after ExecCondition.
    let mode = a.service.then(|| decide(&wizard::read_vars(&a.config), &wizard::read_vars(&a.preset)).0);
    if mode == Some(Mode::Login) {
        println!("no first-run wizard: the login runs the setup");
        return;
    }
    let text = a.text || mode == Some(Mode::Text);
    wifi::init();

    // Presets that answer everything: armbian-firstlogin runs unattended without the wizard.
    let preset = wizard::read_vars(&a.preset);
    let has = |k: &str| preset.get(k).is_some_and(|v| !v.is_empty());
    if !a.dry_run && (has("PRESET_ROOT_PASSWORD") || has("PRESET_USER_NAME")) {
        println!("{}: presets found, armbian-firstlogin runs unattended", a.preset);
        return;
    }
    // The drives for a copy of this system, ready at the end of the setup.
    if !a.dry_run && !a.demo {
        clone::probe();
    }
    let conf = wizard::read_vars(&a.config);
    if text {
        if a.service {
            if let Err(e) = attach_tty1() {
                eprintln!("Cannot use tty1: {e}");
                let _ = fs::write(TEXT_LEFT, "");
                std::process::exit(1);
            }
            // The boot can still run: systemd shows no status lines on the console over the wizard.
            // SAFETY: a signal to PID 1, as plymouth sends it.
            unsafe { nix::libc::kill(1, nix::libc::SIGRTMIN() + 21) };
        }
        let title = conf.get("TITLE").filter(|t| !t.is_empty()).cloned();
        let code = tui::run(&preset, &a.preset, &a.firstlogin, title, a.dry_run, a.demo);
        // 1: the text prompts on the login. 3 and 4: another console has the setup.
        if a.service && code == 1 {
            let _ = fs::write(TEXT_LEFT, "");
        }
        std::process::exit(code);
    }

    // Theme. FONT is a font file or a font family. Default: DejaVu Sans, which has the password bullet.
    let font = conf.get("FONT").cloned().filter(|f| !f.is_empty()).unwrap_or_else(|| DEFAULT_FONT.into());
    if font.starts_with('/') && std::path::Path::new(&font).exists() {
        std::env::set_var("SLINT_DEFAULT_FONT", &font);
    }

    // Without X11 and Wayland the wizard draws on DRM/KMS, or on /dev/fb0 without DRM.
    let kms = std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none();
    if kms {
        wait_for_display();
    }
    let has_drm = fs::read_dir("/dev/dri").map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("card"))).unwrap_or(false);
    if kms && !has_drm && std::path::Path::new("/dev/fb0").exists() {
        std::env::set_var("SLINT_BACKEND_LINUXFB", "1");
    }
    // KMS input: libxkbcommon uses "us" without these, not /etc/default/keyboard. The
    // wizard takes the system layout as the active one: the input must use it too.
    if kms && std::env::var_os("XKB_DEFAULT_LAYOUT").is_none() {
        let (_, _, kb) = data::system_defaults();
        let (layout, variant) = kb.split_once(':').unwrap_or((&kb, ""));
        std::env::set_var("XKB_DEFAULT_LAYOUT", layout);
        std::env::set_var("XKB_DEFAULT_VARIANT", variant);
    }

    // Large screens: a mode of 1200 lines or less, else a scale factor. The software
    // renderer draws every pixel: 2880x1800 is slow on small CPUs.
    if kms && has_drm {
        // A touchscreen belongs to the built-in panel: draw there, turned as the panel is
        // mounted. Without this, Slint takes the first connected output, often HDMI.
        if input_with("ID_INPUT_TOUCHSCREEN") && std::env::var_os("SLINT_DRM_OUTPUT").is_none() {
            if let Some((output, rotation)) = panel_output() {
                std::env::set_var("SLINT_DRM_OUTPUT", &output);
                if let (Some(rotation), None) = (rotation, std::env::var_os("SLINT_KMS_ROTATION")) {
                    std::env::set_var("SLINT_KMS_ROTATION", rotation);
                }
            }
        }
        // A mode on the kernel command line (video=): draw in that mode, as the console
        // does. Without it, Slint takes the preferred mode of the display, which some
        // boards cannot drive: the display stays black.
        if std::env::var_os("SLINT_DRM_MODE").is_none() {
            if let Some((output, index)) = video_mode() {
                std::env::set_var("SLINT_DRM_OUTPUT", output);
                std::env::set_var("SLINT_DRM_MODE", index.to_string());
            }
        }
        choose_mode();
    }

    let ui = AppWindow::new().expect("cannot create the window");
    // SAFETY: the handler only reads and stores atomics, or restores the default action.
    unsafe {
        nix::libc::signal(nix::libc::SIGTERM, on_stop as nix::libc::sighandler_t);
        nix::libc::signal(nix::libc::SIGHUP, on_stop as nix::libc::sighandler_t);
    }
    ui.set_dry_run(a.dry_run);
    // A live ISO: the install page offers the desktop and the kernel.
    ui.set_desk_live(clone::live());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        if let Err(e) = monitor_touchscreens(&weak) {
            eprintln!("Cannot monitor touchscreen devices: {e}");
            let _ = weak.upgrade_in_event_loop(|ui| ui.global::<InputCapabilities>().set_has_touchscreen(false));
        }
    });
    if !font.starts_with('/') {
        ui.set_font_family(font.into());
    }
    if let Some(title) = conf.get("TITLE").filter(|t| !t.is_empty()) {
        ui.set_product(title.into());
    }
    if let Some(c) = conf.get("ACCENT").and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok()) {
        ui.global::<Theme>().set_accent(slint::Color::from_argb_encoded(0xff00_0000 | c));
    }
    if let Some(logo) = conf.get("LOGO").filter(|l| !l.is_empty()) {
        match slint::Image::load_from_path(std::path::Path::new(logo)) {
            Ok(img) => ui.set_logo(img),
            Err(_) => eprintln!("Cannot load the logo {logo}"),
        }
    }
    if let Some(bg) = conf.get("BACKGROUND").filter(|b| !b.is_empty()) {
        match slint::Image::load_from_path(std::path::Path::new(bg)) {
            Ok(img) => {
                ui.set_background_image(img);
                ui.set_has_background(true);
            }
            Err(_) => eprintln!("Cannot load the background {bg}"),
        }
    }

    let resume = wizard::read_vars(wizard::RESUME);
    let _ = fs::remove_file(wizard::RESUME);
    let resumed = !resume.is_empty();
    let (tx, rx): (Sender<Msg>, Receiver<Msg>) = channel();
    let mut w = Wizard::new(&preset, &resume, tx, a.dry_run);
    // The GitHub sign-in needs an armbian-firstlogin that installs PRESET_GIT_HOME.
    w.git_home_ok = a.dry_run || fs::read_to_string(&a.firstlogin).is_ok_and(|t| t.contains("PRESET_GIT_HOME"));

    // The on-screen keyboard follows the layout of the physical keyboard.
    {
        let rows = |rows: Vec<Vec<osk::Key>>| -> ModelRc<ModelRc<KeyModel>> {
            let rows: Vec<ModelRc<KeyModel>> = rows
                .into_iter()
                .map(|r| {
                    let keys: Vec<KeyModel> = r.into_iter().map(|(n, s)| KeyModel { normal: n.into(), shifted: s.into() }).collect();
                    ModelRc::new(VecModel::from(keys))
                })
                .collect();
            ModelRc::new(VecModel::from(rows))
        };
        let screen = osk::layout(&w.active_kb);
        ui.set_screen_letters(rows(screen.letters));
        ui.set_screen_latin(rows(screen.latin.unwrap_or_default()));
        ui.set_screen_layout(screen.label.into());
    }
    ui.set_has_zsh(w.has_zsh);
    ui.set_account(w.form.account.as_str().into());
    let st = Rc::new(RefCell::new(State { w, kms, avatar_shown: Cell::new(0), english: false }));
    push(&ui, &st.borrow());

    // Models keep their identity; only their rows change. Then the list views keep their state.
    let tz_rows = Rc::new(VecModel::<StandardListViewItem>::default());
    let locale_rows = Rc::new(VecModel::<StandardListViewItem>::default());
    let kb_rows = Rc::new(VecModel::<StandardListViewItem>::default());
    ui.set_tz_model(ModelRc::from(tz_rows.clone()));
    ui.set_locale_model(ModelRc::from(locale_rows.clone()));
    ui.set_kb_model(ModelRc::from(kb_rows.clone()));

    let refresh: Rc<dyn Fn(bool)> = {
        let weak = ui.as_weak();
        let st = st.clone();
        Rc::new(move |rows: bool| {
            let ui = weak.unwrap();
            // The language follows the locale: the window, the messages of the wizard and
            // the keyboard names.
            let mut rows = rows;
            {
                let mut state = st.borrow_mut();
                let detected = i18n::language_of(&state.w.locale.value).unwrap_or("");
                let want = if state.english { "" } else { detected };
                if i18n::current() != want {
                    let locale = state.w.locale.value.clone();
                    let lang = i18n::set(if want.is_empty() { "" } else { &locale });
                    let _ = slint::select_bundled_translation(lang);
                    state.w.relabel_keyboards();
                    rows = true;
                }
                ui.set_language_switch(match (detected, state.english) {
                    ("", _) => "".into(),
                    (d, true) => i18n::native_name(d).into(),
                    (_, false) => "English".into(),
                });
            }
            let state = st.borrow();
            let s = &state.w;
            let items = |l: &wizard::List| l.rows().into_iter().map(StandardListViewItem::from).collect::<Vec<_>>();
            if rows {
                tz_rows.set_vec(items(&s.tz));
                locale_rows.set_vec(items(&s.locale));
                kb_rows.set_vec(items(&s.kb));
            }
            ui.set_tz_current(s.tz.current());
            ui.set_timezone(s.tz.label().into());
            ui.set_locale_current(s.locale.current());
            ui.set_locale(s.locale.label().into());
            ui.set_kb_current(s.kb.current());
            ui.set_keyboard(s.kb.label().into());
        })
    };
    refresh(true);

    {
        let (st2, r2) = (st.clone(), refresh.clone());
        ui.on_toggle_english(move || {
            let english = !st2.borrow().english;
            st2.borrow_mut().english = english;
            r2(false);
        });
    }

    // Lists: search and pick.
    macro_rules! wire_list {
        ($search:ident, $pick:ident, $n:expr) => {{
            let (st2, r2) = (st.clone(), refresh.clone());
            ui.$search(move |t: SharedString| {
                st2.borrow_mut().w.list($n).filter(&t);
                r2(true);
            });
            let (st2, r2) = (st.clone(), refresh.clone());
            ui.$pick(move |row| {
                let changed = st2.borrow_mut().w.pick($n, row);
                if changed {
                    r2(false);
                }
            });
        }};
    }
    wire_list!(on_search_tz, on_pick_tz, 0);
    wire_list!(on_search_locale, on_pick_locale, 1);
    wire_list!(on_search_kb, on_pick_kb, 2);

    // The first field: a local username, or "@user" for a git account.
    let git_debounce = Rc::new(slint::Timer::default());
    let on_git: Rc<dyn Fn()> = {
        let (weak, st2, debounce) = (ui.as_weak(), st.clone(), git_debounce.clone());
        Rc::new(move || {
            let ui = weak.unwrap();
            let mut s = st2.borrow_mut();
            pull(&ui, &mut s.w);
            let acc = s.w.git_changed();
            lookup_later(&debounce, &s.w.tx, acc);
            push(&ui, &s);
        })
    };
    {
        let on_git = on_git.clone();
        ui.on_git_changed(move || on_git());
        let (weak, st2, debounce) = (ui.as_weak(), st.clone(), git_debounce.clone());
        ui.on_account_edited(move |text| {
            let ui = weak.unwrap();
            let mut s = st2.borrow_mut();
            pull(&ui, &mut s.w);
            let acc = s.w.account_edited(&text);
            lookup_later(&debounce, &s.w.tx, acc);
            push(&ui, &s);
        });
    }

    // Customize: an edit of the full name or the username keeps it.
    {
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_realname_edited(move |text| {
            let ui = weak.unwrap();
            let mut s = st2.borrow_mut();
            pull(&ui, &mut s.w);
            s.w.realname_edited(&text);
        });
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_username_edited(move |text| {
            let ui = weak.unwrap();
            let mut s = st2.borrow_mut();
            pull(&ui, &mut s.w);
            s.w.username_edited(&text);
            ui.set_error("".into());
            push(&ui, &s);
        });
    }

    // GitHub sign-in.
    {
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_gh_signin(move || {
            let ui = weak.unwrap();
            let mut s = st2.borrow_mut();
            pull(&ui, &mut s.w);
            if let Some((id, cancel)) = s.w.signin_start() {
                wizard::spawn_signin(&s.w.tx, id, cancel, s.w.form.gh_push);
            }
            push(&ui, &s);
        });
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_gh_cancel(move || {
            let ui = weak.unwrap();
            let mut s = st2.borrow_mut();
            s.w.signin_stop();
            push(&ui, &s);
        });
        // At once: a sign-in that ends later would drop the GitHub setup without a word.
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_gh_push_changed(move || {
            let ui = weak.unwrap();
            let Ok(mut s) = st2.try_borrow_mut() else { return };
            if let Some((id, cancel)) = s.w.set_gh_push(ui.get_gh_push()) {
                wizard::spawn_signin(&s.w.tx, id, cancel, s.w.form.gh_push);
            }
            push(&ui, &s);
        });
    }

    // Wi-Fi page.
    {
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_wifi_rescan(move || start_scan(&weak.unwrap(), &st2.borrow()));
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_wifi_skip(move || {
            goto_account(&weak.unwrap(), &mut st2.borrow_mut());
        });
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_wifi_connect(move || {
            let ui = weak.unwrap();
            // One attempt at a time.
            if ui.get_wifi_busy() {
                return;
            }
            let s = &st2.borrow().w;
            let (Some(iface), Some(net)) = (s.wifi_iface.clone(), usize::try_from(ui.get_wifi_current()).ok().and_then(|i| s.wifi_nets.get(i)).cloned())
            else {
                return;
            };
            let password = ui.get_wifi_password().to_string();
            if net.secure() && password.is_empty() {
                ui.set_error(tr("Enter the password of the network.").into());
                return;
            }
            ui.set_error("".into());
            ui.set_wifi_busy(true);
            ui.set_wifi_status(fill(&tr("Connecting to {}"), &[&net.ssid]).into());
            wizard::spawn_connect(&s.tx, iface, net, password, s.dry_run);
        });
    }

    // Region page. Cancel and Escape restore the values from before.
    {
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_change_region(move || {
            let ui = weak.unwrap();
            st2.borrow_mut().w.region_open();
            ui.set_error("".into());
            ui.set_page(PAGE_REGION);
        });
        // From the Wi-Fi page: the keyboard list only.
        let (weak, st2) = (ui.as_weak(), st.clone());
        ui.on_change_keyboard(move || {
            let ui = weak.unwrap();
            st2.borrow_mut().w.region_open();
            ui.set_error("".into());
            ui.set_keyboard_only(true);
            ui.set_region_tab(2);
            ui.set_page(PAGE_REGION);
        });
        let (weak, st2, r2) = (ui.as_weak(), st.clone(), refresh.clone());
        ui.on_region_done(move || {
            let ui = weak.unwrap();
            let keyboard_only = ui.get_keyboard_only();
            st2.borrow_mut().w.region_done(keyboard_only);
            r2(true);
            let mut s = st2.borrow_mut();
            // The keyboard step: the Wi-Fi page is next.
            if keyboard_only {
                if goto_wifi(&ui, &mut s) {
                    ui.set_keyboard_only(false);
                    s.w.region_closed();
                }
                return;
            }
            if goto_account(&ui, &mut s) {
                s.w.region_closed();
            }
        });
        let (weak, st2, r2) = (ui.as_weak(), st.clone(), refresh.clone());
        ui.on_region_cancel(move || {
            st2.borrow_mut().w.region_cancel();
            r2(true);
            let ui = weak.unwrap();
            if ui.get_keyboard_only() {
                ui.set_keyboard_only(false);
                ui.set_page(PAGE_WIFI);
                return;
            }
            ui.set_page(account_page(&ui));
        });
    }

    // Apply.
    {
        let weak = ui.as_weak();
        let st2 = st.clone();
        let preset_path = a.preset.clone();
        let firstlogin = a.firstlogin.clone();
        let dry_run = a.dry_run;
        ui.on_apply(move || {
            let ui = weak.unwrap();
            let mut s = st2.borrow_mut();
            pull(&ui, &mut s.w);
            if let Err(e) = s.w.check() {
                ui.set_error(e.into());
                return;
            }
            ui.set_error("".into());
            // A sign-in that did not end is not used.
            let signed = s.w.signed_in().cloned();
            if signed.is_none() {
                s.w.signin_stop();
            }
            if !dry_run {
                s.w.write_keys();
            }
            let mut vars = s.w.preset_vars();
            ui.set_page(PAGE_APPLY);
            if dry_run {
                let out = wizard::DRY_RUN_OUT;
                let mut note = String::new();
                if let Some(g) = &signed {
                    vars.push(("PRESET_GIT_HOME", github::BUNDLE.into()));
                    note = format!("\n\n{}", fill(&tr("Not done in a dry run: add an SSH key of this device to the GitHub account {}."), &[&g.login]));
                }
                match wizard::write_preset(out, &vars) {
                    Ok(()) => ui.set_log(format!("{}\n\n{}{note}", fill(&tr("Dry run. Written to {}:"), &[out]), wizard::dry_run_lines(&vars).join("\n")).into()),
                    Err(e) => ui.set_log(fill(&tr("Cannot write {}: {}"), &[out, &e.to_string()]).into()),
                }
                ui.set_finished(true);
            } else {
                ui.set_busy(true);
                let github = signed.map(|g| (g, s.w.form.username.clone(), s.w.form.gh_push));
                run_firstlogin(&ui, &firstlogin, &preset_path, vars, github, s.w.kernel_choice());
            }
        });
    }
    // Exit at once: quit_event_loop() does not end the linuxkms event loop.
    {
        let weak = ui.as_weak();
        ui.on_finish(move || {
            // The GitHub warning is read: the copy is offered next, if any.
            let ui = weak.unwrap();
            if ui.get_page() == PAGE_APPLY && ui.get_warned() && !clone::targets().is_empty() {
                show_install(&ui);
                return;
            }
            std::process::exit(0);
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_install_go(move || install_go(&weak.unwrap()));
    }
    {
        // Advanced: the security key row shows while a key is plugged in.
        let weak = ui.as_weak();
        ui.on_install_key_poll(move || {
            let ui = weak.unwrap();
            ui.set_install_key_present(clone::key_present());
        });
        // After a security key install: the USB sticks for a recovery key file.
        let weak = ui.as_weak();
        ui.on_install_stick_poll(move || {
            let ui = weak.unwrap();
            let sticks = clone::recovery_sticks();
            let labels: Vec<SharedString> = sticks.iter().map(|(l, _)| l.as_str().into()).collect();
            let devs: Vec<SharedString> = sticks.iter().map(|(_, d)| d.as_str().into()).collect();
            ui.set_install_sticks(ModelRc::new(VecModel::from(labels)));
            ui.set_install_stick_devs(ModelRc::new(VecModel::from(devs)));
        });
        let weak = ui.as_weak();
        ui.on_install_stick_write(move |dev| {
            let ui = weak.unwrap();
            let key = ui.get_install_recovery().to_string();
            let uuid = ui.get_install_recovery_uuid().to_string();
            let label = slint::Model::row_data(&ui.get_install_sticks(), 0).map(|l| l.to_string()).unwrap_or_else(|| dev.to_string());
            ui.set_install_stick_state(1);
            ui.set_install_stick_msg("".into());
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let r = clone::write_recovery_stick(&key, &uuid, &dev);
                let _ = weak.upgrade_in_event_loop(move |ui| match r {
                    Ok(_) => {
                        ui.set_install_stick_state(2);
                        ui.set_install_stick_msg(fill(&tr("{} has the recovery key file. With the stick plugged in, Armbian starts without the security key. Keep the stick away from this device."), &[&label]).into());
                    }
                    Err(e) => {
                        ui.set_install_stick_state(3);
                        ui.set_install_stick_msg(fill(&tr("The recovery key file was not written: {}"), &[&e]).into());
                    }
                });
            });
        });
        let weak = ui.as_weak();
        ui.on_install_back(move || {
            let ui = weak.unwrap();
            ui.set_install_sure(false);
            ui.set_install_spi_sure(false);
            ui.set_install_pass("".into());
            ui.set_install_pass2("".into());
            // An install without its recovery key: install again. The scan takes time:
            // "Preparing the install" until the new list.
            if ui.get_install_state() == 3 {
                ui.set_progress(-1.0);
                ui.set_install_state(2);
                let weak = ui.as_weak();
                std::thread::spawn(move || {
                    clone::retry();
                    let _ = weak.upgrade_in_event_loop(|ui| {
                        ui.set_install_recovery_missing(false);
                        ui.set_install_recovery("".into());
                        show_install(&ui);
                    });
                });
                return;
            }
            ui.set_install_state(0);
        });
    }
    ui.on_text_mode(|| std::process::exit(1));
    ui.on_restart(|| {
        wizard::reboot();
        std::process::exit(0);
    });

    // Mark screen-key events to prevent their releases from hiding the keyboard.
    {
        let weak = ui.as_weak();
        ui.on_screen_key(move |text| {
            let Some(ui) = weak.upgrade() else { return };
            ui.set_screen_key_active(true);
            let _ = ui.window().try_dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
            let _ = ui.window().try_dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
            ui.set_screen_key_active(false);
        });
    }

    // Key repeat. libinput reports one press, and the linuxkms backend of Slint does not
    // repeat. X11 and Wayland repeat in the server. Same timing as the X11 default.
    if kms {
        let held: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(None));
        let synthetic = Rc::new(std::cell::Cell::new(false));
        let delay = Rc::new(slint::Timer::default());
        let repeat = Rc::new(slint::Timer::default());
        let no_repeat: Vec<SharedString> = [
            slint::platform::Key::Shift, slint::platform::Key::ShiftR, slint::platform::Key::Control,
            slint::platform::Key::ControlR, slint::platform::Key::Alt, slint::platform::Key::AltGr,
            slint::platform::Key::Meta, slint::platform::Key::MetaR, slint::platform::Key::CapsLock,
            // Held Enter or Escape must not submit twice.
            slint::platform::Key::Return, slint::platform::Key::Escape,
        ]
        .into_iter()
        .map(SharedString::from)
        .collect();
        {
            let (held, synthetic, delay, repeat, weak) = (held.clone(), synthetic.clone(), delay.clone(), repeat.clone(), ui.as_weak());
            ui.on_key_down(move |text| {
                if synthetic.get() {
                    return;
                }
                repeat.stop();
                if no_repeat.contains(&text) || text.is_empty() {
                    *held.borrow_mut() = None;
                    delay.stop();
                    return;
                }
                *held.borrow_mut() = Some(text);
                let (held, synthetic, repeat, weak) = (held.clone(), synthetic.clone(), repeat.clone(), weak.clone());
                delay.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(500), move || {
                    let (held, synthetic, weak) = (held.clone(), synthetic.clone(), weak.clone());
                    repeat.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(33), move || {
                        let (Some(ui), Some(text)) = (weak.upgrade(), held.borrow().clone()) else { return };
                        synthetic.set(true);
                        let _ = ui.window().try_dispatch_event(slint::platform::WindowEvent::KeyPressed { text });
                        synthetic.set(false);
                    });
                });
            });
        }
        ui.on_key_up(move |text| {
            if held.borrow().as_ref() == Some(&text) {
                *held.borrow_mut() = None;
                delay.stop();
                repeat.stop();
            }
        });
    }

    // Start: after a restart on the account page, else with the network check.
    if resumed {
        // A lookup that ran during the restart starts again.
        let acc = st.borrow_mut().w.resume_lookup();
        lookup_later(&git_debounce, &st.borrow().w.tx, acc);
        push(&ui, &st.borrow());
        if resume.get("NEXT").and_then(|n| n.parse().ok()) == Some(PAGE_WIFI) {
            ui.set_page(PAGE_WIFI);
            start_scan(&ui, &st.borrow());
        } else {
            ui.set_page(PAGE_ACCOUNT);
        }
    } else {
        ui.set_page(PAGE_CHECK);
        ui.set_status(tr("Checking the network").into());
        st.borrow_mut().w.start_check(false);
    }

    // The desktops to switch to: on a system with a desktop.
    if !st.borrow().w.desk_now.is_empty() {
        wizard::spawn_desktops(&st.borrow().w.tx);
    }
    // The kernels to switch to. A live ISO: the install page offers them.
    wizard::spawn_kernels(&st.borrow().w.tx);

    // Worker results. On the Wi-Fi page: check every 5 s for a cable.
    let timer = slint::Timer::default();
    {
        let on_git = on_git.clone();
        let (weak, st2, r2, debounce) = (ui.as_weak(), st.clone(), refresh.clone(), git_debounce.clone());
        let mut ticks = 0u32;
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(200), move || {
            let ui = weak.unwrap();
            pull(&ui, &mut st2.borrow_mut().w);
            let mut any = false;
            while let Ok(msg) = rx.try_recv() {
                handle(&ui, &mut st2.borrow_mut(), msg, &debounce);
                any = true;
            }
            if any {
                r2(true);
                push(&ui, &st2.borrow());
            }
            ticks += 1;
            if ticks % 15 == 0 {
                // A "@user" lookup needs the network.
                let again = st2.borrow_mut().w.set_ip(wizard::ip_addresses());
                push(&ui, &st2.borrow());
                if again {
                    on_git();
                }
            }
            if ticks % 25 == 0 && ui.get_page() == PAGE_WIFI && !ui.get_wifi_busy() {
                st2.borrow_mut().w.start_check(true);
            }
        });
    }

    ui.run().expect("cannot run the window");
    drop(timer);
    // Exit code 1: the service starts the text mode.
    if ui.get_failed() {
        std::process::exit(1);
    }
}
