//! armbian-desktopswitch-gui: choose another desktop and its tier. The packages
//! download now (pkexec armbian-desktop-switch --request). The switch runs at
//! the next start, before the display manager.

use slint::{ComponentHandle, ModelRc, SharedString, VecModel, Weak};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

slint::include_modules!();

const SWITCH: &str = "/usr/lib/armbian/armbian-desktop-switch";
const RECORDS: &str = "/etc/armbian/desktop";
const TIERS: [&str; 3] = ["minimal", "mid", "full"];
// The parser of `module_desktops supported`. armbian-config itself asks for root.
const DESKTOPS: &str = "/usr/share/armbian-config/desktops";

/// A desktop of the list: name, title, details.
#[derive(Clone, Debug, PartialEq)]
struct Desktop {
    name: String,
    title: String,
    detail: String,
}

/// The available desktops in the output of `armbian-config --api module_desktops supported`.
fn parse_desktops(out: &str) -> Vec<Desktop> {
    let json = out.find('[').map_or("", |i| &out[i..]);
    let Ok(serde_json::Value::Array(all)) = serde_json::from_str::<serde_json::Value>(json) else {
        return vec![];
    };
    all.iter()
        .filter(|d| d["available"].as_bool() == Some(true))
        .filter_map(|d| {
            let name = d["name"].as_str()?.to_string();
            let desc = d["description"].as_str().unwrap_or(&name).to_string();
            let (title, detail) = desc.split_once(" - ").map_or((desc.clone(), String::new()), |(t, d)| (t.to_string(), d.to_string()));
            Some(Desktop { name, title, detail })
        })
        .collect()
}

/// The installed desktop and its tier: <dir>/<name>.tier.
fn installed(dir: &Path) -> Option<(String, String)> {
    let mut found: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "tier")).collect();
    found.sort();
    let path = found.first()?;
    let tier = std::fs::read_to_string(path).ok()?.trim().to_string();
    Some((path.file_stem()?.to_string_lossy().into_owned(), tier))
}

/// DESKTOP and DESKTOP_TIER of a request file. None while a switch runs (STAGE).
fn request(text: &str) -> Option<(String, String)> {
    let get = |key: &str| {
        text.lines().find_map(|l| l.strip_prefix(key).and_then(|v| v.strip_prefix('='))).map(|v| v.trim().trim_matches(|c| c == '\'' || c == '"').to_string())
    };
    if get("STAGE").is_some_and(|s| !s.is_empty()) {
        return None;
    }
    Some((get("DESKTOP").filter(|d| !d.is_empty())?, get("DESKTOP_TIER").unwrap_or_default()))
}

/// VERSION_CODENAME of an os-release file.
fn codename(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix("VERSION_CODENAME=")).map(|v| v.trim_matches('"').to_string()).filter(|v| !v.is_empty())
}

/// The output of `armbian-config --api module_desktops supported status=supported`, without root.
fn desktop_list() -> String {
    let run = |cmd: &mut Command| cmd.stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let release = std::fs::read_to_string("/etc/os-release").ok().and_then(|t| codename(&t));
    let arch = run(Command::new("dpkg").arg("--print-architecture")).map(|a| a.trim().to_string());
    let parser = format!("{DESKTOPS}/scripts/parse_desktop_yaml.py");
    if let (Some(release), Some(arch)) = (release, arch) {
        if Path::new(&parser).exists() {
            if let Some(out) = run(Command::new("python3").args([&parser, &format!("{DESKTOPS}/yaml"), "--list-json", &release, &arch, "--status", "supported"])) {
                return out;
            }
        }
    }
    run(Command::new("armbian-config").args(["--api", "module_desktops", "supported", "status=supported"])).unwrap_or_default()
}

fn live() -> bool {
    std::fs::read_to_string("/proc/cmdline").is_ok_and(|c| c.split_whitespace().any(|w| w == "boot=live"))
}

fn tier_index(tier: &str) -> i32 {
    TIERS.iter().position(|t| *t == tier).map_or(1, |i| i as i32)
}

/// The window state that changes after the start.
struct State {
    list: Vec<Desktop>,
    now: Option<(String, String)>,
    asked: Option<(String, String)>,
}

impl State {
    fn read() -> Self {
        let asked = std::fs::read_to_string(Path::new(RECORDS).join("switch")).ok().and_then(|t| request(&t));
        State { list: vec![], now: installed(Path::new(RECORDS)), asked }
    }

    fn title(&self, name: &str) -> String {
        self.list.iter().find(|d| d.name == name).map_or(name.to_string(), |d| d.title.clone())
    }

    /// A choice that changes the system, and is not the request already.
    fn changes(&self, pick: &(String, String)) -> bool {
        self.now.as_ref() != Some(pick) && self.asked.as_ref() != Some(pick)
    }
}

/// The messages of the program. The window text has its own translations (@tr).
fn tr(text: &str) -> String {
    text.to_string()
}

fn fill(text: &str, args: &[&str]) -> String {
    args.iter().fold(text.to_string(), |s, a| s.replacen("{}", a, 1))
}

fn show(ui: &AppWindow, st: &State) {
    let now = st.now.as_ref().map_or(tr("No desktop is installed."), |(n, t)| fill(&tr("Installed: {} ({})"), &[&st.title(n), t]));
    ui.set_installed(now.into());
    ui.set_has_request(st.asked.is_some());
    if let Some((d, t)) = &st.asked {
        ui.set_status(fill(&tr("The desktop switches to {} ({}) at the next start."), &[&st.title(d), t]).into());
        ui.set_status_error(false);
    }
}

fn pick(ui: &AppWindow, st: &State) -> Option<(String, String)> {
    let d = st.list.get(usize::try_from(ui.get_desktop()).ok()?)?;
    Some((d.name.clone(), TIERS.get(usize::try_from(ui.get_tier()).ok()?)?.to_string()))
}

/// An apt "Get:" line of a package, not of an index file. A package line names the
/// suite, the architecture, the package, its architecture and its version before the
/// size: "Get:5 http://host/debian trixie/main amd64 xfce4 amd64 4.20 [12 kB]".
/// Index lines have fewer fields: "Get:1 http://host/debian trixie InRelease [140 kB]".
/// A flat repository has a suite such as "./" and no component or architecture:
/// "Get:1 file:/repo ./ xfce4 4.20 [12 kB]". The size is the last "[": an IPv6 host
/// has one too.
fn is_package_get(line: &str) -> bool {
    let Some((head, _)) = line.rsplit_once(" [") else { return false };
    let f: Vec<&str> = head.split_whitespace().collect();
    let flat = f.get(2).is_some_and(|s| s.ends_with('/'));
    f.first().is_some_and(|g| g.starts_with("Get:")) && f.len() >= if flat { 5 } else { 7 }
}

fn set(weak: &Weak<AppWindow>, f: impl FnOnce(&AppWindow) + Send + 'static) {
    let weak = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            f(&ui);
        }
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    // The desktop file name: the dock and the overview show its icon. After
    // the platform starts (AppWindow::new), before the window shows (run).
    let _ = slint::set_xdg_app_id("armbian-desktopswitch-gui");
    let st = std::sync::Arc::new(std::sync::Mutex::new(State::read()));
    show(&ui, &st.lock().unwrap());

    if live() {
        ui.set_state(4);
        ui.set_status(tr("This is a live system. Install Armbian first, then switch the desktop.").into());
        ui.set_status_error(true);
    } else {
        let weak = ui.as_weak();
        let st2 = st.clone();
        std::thread::spawn(move || {
            let list = parse_desktops(&desktop_list());
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = weak.upgrade() else { return };
                let mut s = st2.lock().unwrap();
                s.list = list;
                if s.list.is_empty() {
                    ui.set_state(4);
                    ui.set_status(tr("The desktop list is not available. Check that armbian-config is installed.").into());
                    ui.set_status_error(true);
                    return;
                }
                let items: Vec<Desk> =
                    s.list.iter().map(|d| Desk { name: d.name.as_str().into(), title: d.title.as_str().into(), detail: d.detail.as_str().into() }).collect();
                ui.set_desktops(ModelRc::new(VecModel::from(items)));
                ui.set_installed_name(s.now.as_ref().map_or(SharedString::new(), |(n, _)| n.as_str().into()));
                let start = s.asked.clone().or(s.now.clone());
                if let Some((d, t)) = start {
                    ui.set_desktop(s.list.iter().position(|x| x.name == d).map_or(-1, |i| i as i32));
                    ui.set_tier(tier_index(&t));
                }
                show(&ui, &s);
                ui.set_can_apply(pick(&ui, &s).is_some_and(|p| s.changes(&p)));
                ui.set_state(1);
            });
        });
    }

    let st2 = st.clone();
    let weak = ui.as_weak();
    ui.on_changed(move || {
        let Some(ui) = weak.upgrade() else { return };
        // The list loader sets the choice with the lock held, and then can-apply itself.
        let Ok(s) = st2.try_lock() else { return };
        ui.set_can_apply(pick(&ui, &s).is_some_and(|p| s.changes(&p)));
    });

    let st2 = st.clone();
    let weak = ui.as_weak();
    ui.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return };
        let Some((de, tier)) = pick(&ui, &st2.lock().unwrap()) else { return };
        let title = st2.lock().unwrap().title(&de);
        ui.set_state(2);
        ui.set_status_error(false);
        ui.set_status(fill(&tr("Downloading {} ..."), &[&title]).into());
        let weak = ui.as_weak();
        let st3 = st2.clone();
        std::thread::spawn(move || {
            // pkexec asks for the password of an administrator.
            let child = Command::new("pkexec").args([SWITCH, "--request", &de, &tier]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
            let mut child = match child {
                Ok(c) => c,
                Err(e) => {
                    let msg = fill(&tr("The switch cannot start: {}"), &[&e.to_string()]);
                    set(&weak, move |ui| {
                        ui.set_state(1);
                        ui.set_status(msg.into());
                        ui.set_status_error(true);
                    });
                    return;
                }
            };
            let stderr = child.stderr.take();
            let errors = std::thread::spawn(move || {
                stderr.map(|e| BufReader::new(e).lines().map_while(Result::ok).filter(|l| l.starts_with("Error") || l.starts_with("E:")).collect::<Vec<_>>()).unwrap_or_default()
            });
            let mut got = 0;
            if let Some(out) = child.stdout.take() {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if is_package_get(&line) {
                        got += 1;
                        let msg = fill(&tr("Downloading {}: {} packages"), &[&title, &got.to_string()]);
                        set(&weak, move |ui| ui.set_status(msg.into()));
                    }
                }
            }
            let code = child.wait().ok().and_then(|s| s.code());
            let errors = errors.join().unwrap_or_default();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = weak.upgrade() else { return };
                let mut s = st3.lock().unwrap();
                match code {
                    Some(0) => {
                        s.asked = Some((de.clone(), tier.clone()));
                        ui.set_state(3);
                        ui.set_has_request(true);
                        ui.set_status(fill(&tr("Ready. The desktop switches to {} at the next start. This takes a few minutes."), &[&title]).into());
                    }
                    // pkexec: 126, the dialog was closed; 127, no authorization.
                    Some(126) | Some(127) => {
                        ui.set_state(1);
                        ui.set_status(tr("No change: the password was not given.").into());
                        ui.set_status_error(true);
                    }
                    _ => {
                        ui.set_state(1);
                        let why = errors.last().cloned().unwrap_or_else(|| tr("Unknown error."));
                        ui.set_status(fill(&tr("The download failed. {}"), &[&why]).into());
                        ui.set_status_error(true);
                    }
                }
                ui.set_can_apply(pick(&ui, &s).is_some_and(|p| s.changes(&p)));
            });
        });
    });

    let st2 = st.clone();
    let weak = ui.as_weak();
    ui.on_cancel_request(move || {
        let Some(ui) = weak.upgrade() else { return };
        // pkexec can wait for the password: not in the window callback.
        let before = ui.get_state();
        ui.set_state(2);
        ui.set_status(tr("Cancelling the switch ...").into());
        ui.set_status_error(false);
        let weak = ui.as_weak();
        let st3 = st2.clone();
        std::thread::spawn(move || {
            let ok = Command::new("pkexec").args([SWITCH, "--cancel"]).status().is_ok_and(|s| s.success());
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = weak.upgrade() else { return };
                let mut s = st3.lock().unwrap();
                if ok {
                    s.asked = None;
                }
                show(&ui, &s);
                let msg = if ok { "The switch is cancelled. The installed desktop stays." } else { "The switch is not cancelled." };
                ui.set_status(tr(msg).into());
                ui.set_status_error(!ok);
                // A cancelled request needs no restart. A failed cancel keeps the screen.
                ui.set_state(if ok { 1 } else { before });
                ui.set_can_apply(pick(&ui, &s).is_some_and(|p| s.changes(&p)));
            });
        });
    });

    let weak = ui.as_weak();
    ui.on_restart(move || {
        // polkit can ask for a password: not in the window callback. State 2
        // disables Cancel until the restart answer comes.
        if let Some(ui) = weak.upgrade() {
            ui.set_state(2);
            ui.set_status(tr("Restarting ...").into());
            ui.set_status_error(false);
        }
        let weak = weak.clone();
        std::thread::spawn(move || {
            let why = match Command::new("systemctl").arg("reboot").status() {
                Ok(s) if s.success() => return,
                Ok(s) => s.code().map_or(tr("Unknown error."), |c| fill(&tr("systemctl exit status {}."), &[&c.to_string()])),
                Err(e) => e.to_string(),
            };
            // The request stays: a later start switches.
            let msg = fill(&tr("The restart failed. {} Restart later: the switch runs then."), &[&why]);
            set(&weak, move |ui| {
                ui.set_state(3);
                ui.set_status(msg.into());
                ui.set_status_error(true);
            });
        });
    });

    ui.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_get_lines() {
        assert!(is_package_get("Get:5 http://deb.debian.org/debian trixie/main amd64 xfce4 amd64 4.20.0-1 [12.3 kB]"));
        assert!(is_package_get("Get:12 http://ports.ubuntu.com resolute/main arm64 gdm3 arm64 50.3-0ubuntu0.2 [890 kB]"));
        assert!(!is_package_get("Get:1 http://deb.debian.org/debian trixie InRelease [140 kB]"));
        assert!(!is_package_get("Get:2 http://deb.debian.org/debian trixie/main amd64 Packages [9,670 kB]"));
        assert!(!is_package_get("Get:3 http://deb.debian.org/debian trixie/main Translation-en [6,486 kB]"));
        assert!(!is_package_get("Get:4 http://archive.ubuntu.com/ubuntu resolute/main amd64 DEP-11 Metadata [421 kB]"));
        assert!(!is_package_get("Get:6 http://archive.ubuntu.com/ubuntu resolute/main DEP-11 48x48 Icons [100 kB]"));
        assert!(!is_package_get("Hit:1 http://deb.debian.org/debian trixie InRelease"));
        assert!(is_package_get("Get:1 file:/repo ./ xfce4 4.20 [12 kB]"));
        assert!(is_package_get("Get:7 http://example.com/repo ./ xfce4 amd64 4.20 [12 kB]"));
        assert!(!is_package_get("Get:1 file:/repo ./ InRelease [1,234 B]"));
        assert!(!is_package_get("Get:2 file:/repo ./ Packages [5,678 B]"));
        assert!(is_package_get("Get:8 http://[2001:db8::1]/debian trixie/main amd64 xfce4 amd64 4.20 [12 kB]"));
        assert!(!is_package_get("Get:1 http://[2001:db8::1]/debian trixie InRelease [140 kB]"));
    }

    #[test]
    fn desktops_from_json() {
        let out = "noise\n[{\"name\":\"xfce\",\"description\":\"XFCE - lightweight and fast desktop\",\"available\":true},\
            {\"name\":\"kde\",\"description\":\"KDE\",\"available\":false}]";
        let d = parse_desktops(out);
        assert_eq!(d, vec![Desktop { name: "xfce".into(), title: "XFCE".into(), detail: "lightweight and fast desktop".into() }]);
        assert!(parse_desktops("no json").is_empty());
    }

    #[test]
    fn os_release_codename() {
        assert_eq!(codename("NAME=\"Ubuntu\"\nVERSION_CODENAME=resolute\n"), Some("resolute".into()));
        assert_eq!(codename("VERSION_CODENAME=\n"), None);
    }

    #[test]
    fn request_file() {
        assert_eq!(request("DESKTOP=xfce\nDESKTOP_TIER=mid\nATTEMPT=0\nSTAGE=\n"), Some(("xfce".into(), "mid".into())));
        // A switch that runs: no request to change.
        assert_eq!(request("DESKTOP=xfce\nDESKTOP_TIER=mid\nSTAGE=remove\n"), None);
        assert_eq!(request("DESKTOP=''\n"), None);
    }

    #[test]
    fn installed_desktop() {
        let dir = std::env::temp_dir().join(format!("dsw-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(installed(&dir), None);
        std::fs::write(dir.join("gnome.tier"), "mid\n").unwrap();
        std::fs::write(dir.join("gnome.packages"), "gdm3\n").unwrap();
        assert_eq!(installed(&dir), Some(("gnome".into(), "mid".into())));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn changes_need_a_new_choice() {
        let st = State { list: vec![], now: Some(("gnome".into(), "mid".into())), asked: Some(("xfce".into(), "mid".into())) };
        assert!(!st.changes(&("gnome".into(), "mid".into())));
        assert!(!st.changes(&("xfce".into(), "mid".into())));
        assert!(st.changes(&("gnome".into(), "full".into())));
        assert_eq!(tier_index("full"), 2);
        assert_eq!(tier_index("bad"), 1);
    }
}
