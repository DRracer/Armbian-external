//! The wizard without a user interface: the answers, the rules, the page order and the
//! presets. A front end shows the state, passes the input here and runs the work that
//! the methods ask for (a lookup, a page change).

use crate::data::{self, Item, Location};
use crate::i18n::{fill, n_, tr};
use crate::{git, github, wifi};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

pub const PRESET: &str = "/root/.not_logged_in_yet";
pub const CONFIG: &str = "/etc/armbian/firstrun-gui.conf";
/// "n" in the presets: no location lookup.
const LOCATION_VAR: &str = "SET_LANG_BASED_ON_LOCATION";
/// ONLINE_LOOKUPS=no here: no request to an external server that the user did not ask for.
const ONLINE_LOOKUPS: &str = "/etc/default/armbian-online-lookups";
pub const FIRSTLOGIN: &str = "/usr/lib/armbian/armbian-firstlogin";
/// Dry run: root-only /run, not the shared /tmp.
pub const DRY_RUN_OUT: &str = "/run/armbian-firstrun-gui.preset";
/// Answers kept over the restart that loads a new keyboard layout.
pub const RESUME: &str = "/run/armbian-firstrun-gui.resume";

pub const PAGE_CHECK: i32 = 0;
pub const PAGE_WIFI: i32 = 1;
pub const PAGE_ACCOUNT: i32 = 2;
pub const PAGE_REGION: i32 = 3;
pub const PAGE_APPLY: i32 = 4;
pub const PAGE_INSTALL: i32 = 5;

/// Root logs in over SSH with a key only. On by default. The wizard writes it only when
/// the option is on: off keeps root password login, as without the wizard.
pub const ROOT_SSH_VAR: &str = "PRESET_DISABLE_ROOT_SSH_PASSWORD";
/// The SSH keys of the git account, as the lookup found them. armbian-firstlogin reads
/// them from here (PRESET_USER_KEY="file://..."): a second download can fail or come back
/// empty, for example with the rate limit of GitHub. Only root can read it.
pub const KEYS_FILE: &str = "/run/armbian-firstrun-gui.keys";
/// Presets from the git account. The wizard writes them only after a successful lookup.
pub const GIT_VARS: [&str; 5] = ["PRESET_USER_KEY", "PRESET_DOTFILES_URL", "PRESET_GIT_ACCOUNT", "PRESET_GIT_HOME", "PRESET_GIT_EMAIL"];
/// Pause after the last key press in the git field, before the lookup.
pub const GIT_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(600);

/// KEY=value lines of a shell variables file. Quotes are removed.
pub fn read_vars(path: &str) -> BTreeMap<String, String> {
    let mut vars = BTreeMap::new();
    for line in fs::read_to_string(path).unwrap_or_default().lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            let v = v
                .strip_prefix('\'')
                .and_then(|v| v.strip_suffix('\''))
                .or_else(|| v.strip_prefix('"').and_then(|v| v.strip_suffix('"')))
                .unwrap_or(v);
            vars.insert(k.trim().to_string(), v.to_string());
        }
    }
    vars
}

/// ONLINE_LOOKUPS in the variables of that file. Default: yes.
fn online_lookups(vars: &BTreeMap<String, String>) -> bool {
    !vars.get("ONLINE_LOOKUPS").is_some_and(|v| v == "no")
}

/// The location lookup, as in armbian-firstlogin: the preset decides. Without a preset, only
/// with online lookups.
fn geolocation(preset: &BTreeMap<String, String>, lookups: bool) -> bool {
    match preset.get(LOCATION_VAR).map(String::as_str) {
        None | Some("") => lookups,
        Some(v) => !v.eq_ignore_ascii_case("n"),
    }
}

pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// A list with a search filter. `shown` holds indexes into `all`.
pub struct List {
    pub all: Vec<Item>,
    pub shown: Vec<usize>,
    pub value: String,
    pub search: String,
}

impl List {
    pub fn new(all: Vec<Item>, value: String) -> Self {
        let shown = (0..all.len()).collect();
        List { all, shown, value, search: String::new() }
    }
    pub fn filter(&mut self, text: &str) {
        self.search = text.to_string();
        let t = text.to_lowercase();
        self.shown = (0..self.all.len()).filter(|&i| self.all[i].label.to_lowercase().contains(&t)).collect();
    }
    /// The labels of the shown rows.
    pub fn rows(&self) -> Vec<&str> {
        self.shown.iter().map(|&i| self.all[i].label.as_str()).collect()
    }
    pub fn current(&self) -> i32 {
        self.shown.iter().position(|&i| self.all[i].value == self.value).map_or(-1, |p| p as i32)
    }
    pub fn pick(&mut self, row: i32) {
        if let Some(&i) = usize::try_from(row).ok().and_then(|r| self.shown.get(r)) {
            self.value = self.all[i].value.clone();
        }
    }
    /// A search hides the value: take the best match. That is the shortest label
    /// that starts with the search text ("german" gives "German (de)"), else the first one.
    pub fn take_match(&mut self, text: &str) {
        if self.shown.len() == self.all.len() || self.shown.iter().any(|&i| self.all[i].value == self.value) {
            return;
        }
        let t = text.to_lowercase();
        let best = self
            .shown
            .iter()
            .filter(|&&i| self.all[i].label.to_lowercase().starts_with(&t))
            .min_by_key(|&&i| self.all[i].label.len())
            .or(self.shown.first());
        if let Some(&i) = best {
            self.value = self.all[i].value.clone();
        }
    }
    pub fn label(&self) -> String {
        self.all.iter().find(|i| i.value == self.value).map_or(self.value.clone(), |i| i.label.clone())
    }
}

/// Messages from the worker threads.
pub enum Msg {
    /// Result of the network check. Online without a location: the location service failed.
    Checked { id: u64, online: bool, loc: Option<Location>, quiet: bool },
    Scanned(Result<Vec<wifi::Net>, String>),
    Connected(Result<(), String>),
    Git { acc: git::Account, result: git::Lookup },
    /// GitHub sign-in: the code to show. `id`: the sign-in that it is for.
    Device { id: u64, result: Result<github::DeviceCode, String> },
    SignedIn { id: u64, result: Result<github::SignedIn, String> },
    /// The supported desktops: name, title, description.
    Desktops(Vec<(String, String, String)>),
    /// The kernels: the installed one and the newest of each branch. None: no switch.
    Kernels(Option<(Kernel, Vec<Kernel>)>),
}

/// A kernel branch and its Linux version.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kernel {
    pub branch: String,
    pub linux: String,
}

/// Removed before each write: no choice, no switch.
const KERNEL_VARS: [&str; 1] = ["PRESET_KERNEL"];

/// What a branch is for, to translate with tr().
pub fn kernel_detail(branch: &str) -> &'static str {
    match branch {
        "legacy" => n_("Older kernel, for hardware that needs it"),
        "vendor" => n_("Kernel of the board maker"),
        "current" => n_("Recommended kernel"),
        "edge" => n_("Newest kernel, less tested"),
        _ => "",
    }
}

/// The kernels from the JSON of "module_armbian_firmware list": the installed kernel and
/// the newest kernel of each branch. Held kernels or no installed kernel: None.
pub fn parse_kernels(out: &str) -> Option<(Kernel, Vec<Kernel>)> {
    let json = out.find('{').map_or("", |i| &out[i..]);
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v["held"].as_bool() == Some(true) {
        return None;
    }
    let kernel = |b: &serde_json::Value, l: &serde_json::Value| Some(Kernel { branch: b.as_str()?.to_string(), linux: l.as_str().unwrap_or("").to_string() });
    let now = kernel(&v["installed"]["branch"], &v["installed"]["linux"])?;
    let all = v["branches"].as_array()?.iter().filter_map(|b| kernel(&b["branch"], &b["versions"][0]["linux"])).collect();
    Some((now, all))
}

/// A kernel image of the branch is installed: the switch of armbian-firstlogin worked.
pub fn kernel_installed(branch: &str) -> bool {
    let out = Command::new("dpkg-query").args(["-W", "-f", "${db:Status-Abbrev} ${Package}\n", "linux-image-*"]).stderr(Stdio::null()).output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.starts_with("ii") && l.split_whitespace().nth(1).is_some_and(|p| p.starts_with(&format!("linux-image-{branch}-")))))
}

/// The kernel switch request of a live ISO install: the copy takes it to the target,
/// and armbian-kernel-switch installs the kernel at its first start (armbian/build).
pub const KERNEL_SWITCH: &str = "/etc/armbian/kernel/switch";

/// Write the request for this branch. None: remove an earlier request.
pub fn kernel_request(branch: Option<&str>) -> std::io::Result<()> {
    match branch {
        Some(b) => fs::create_dir_all("/etc/armbian/kernel").and_then(|()| fs::write(KERNEL_SWITCH, format!("KERNEL={}\n", shell_quote(b)))),
        None => match fs::remove_file(KERNEL_SWITCH) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

/// The packages of the new kernel go to the apt cache of the live ISO. The copy takes
/// them along: the first start only installs. A failure only costs time: the first
/// start downloads them.
pub fn kernel_download(branch: &str) {
    let ok = Command::new("armbian-config")
        .args(["--api", "module_armbian_firmware", "download", branch])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        eprintln!("kernel download for {branch} failed: the first start downloads the packages");
    }
}

/// Restart the system: the new kernel starts.
pub fn reboot() {
    let _ = Command::new("systemctl").arg("reboot").status();
}

/// The kernels of the apt index, in a thread.
pub fn spawn_kernels(tx: &Sender<Msg>) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let out = Command::new("armbian-config")
            .args(["--api", "module_armbian_firmware", "list"])
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let _ = tx.send(Msg::Kernels(parse_kernels(&out)));
    });
}

/// The desktop switch request on the system: armbian-desktop-switch reads it.
pub const DESKTOP_SWITCH: &str = "/etc/armbian/desktop/switch";
pub const TIERS: [&str; 3] = ["minimal", "mid", "full"];
/// The tier as the user reads it. The request keeps the value.
pub fn tier_label(tier: &str) -> String {
    match tier {
        "minimal" => tr("minimal"),
        "mid" => tr("mid"),
        "full" => tr("full"),
        t => t.to_string(),
    }
}

/// Removed before each write: no choice, no switch.
const DESKTOP_VARS: [&str; 2] = ["PRESET_DESKTOP", "PRESET_DESKTOP_TIER"];

/// The installed desktop and its tier, from /etc/armbian/desktop/<name>.tier.
pub fn installed_desktop() -> Option<(String, String)> {
    let mut found: Vec<(String, String)> = fs::read_dir("/etc/armbian/desktop")
        .ok()?
        .filter_map(|e| {
            let path = e.ok()?.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".tier")?.to_string();
            let tier = fs::read_to_string(&path).ok()?.trim().to_string();
            TIERS.contains(&tier.as_str()).then_some((name, tier))
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The available desktops from the JSON of "module_desktops supported": name, title, description.
/// "XFCE - lightweight and fast desktop" gives the title "XFCE".
pub fn parse_desktops(out: &str) -> Vec<(String, String, String)> {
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
            Some((name, title, detail))
        })
        .collect()
}

/// The supported desktops for this release and architecture, in a thread.
pub fn spawn_desktops(tx: &Sender<Msg>) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let out = Command::new("armbian-config")
            .args(["--api", "module_desktops", "supported", "status=supported"])
            .stderr(Stdio::null())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let _ = tx.send(Msg::Desktops(parse_desktops(&out)));
    });
}

/// Wi-Fi scan in a thread.
pub fn spawn_scan(tx: &Sender<Msg>, iface: String) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(Msg::Scanned(wifi::scan(&iface)));
    });
}

/// Wi-Fi connection in a thread.
pub fn spawn_connect(tx: &Sender<Msg>, iface: String, net: wifi::Net, password: String, dry_run: bool) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(Msg::Connected(wifi::connect(&iface, &net, &password, dry_run)));
    });
}

/// Git account lookup in a thread.
pub fn spawn_lookup(tx: &Sender<Msg>, acc: git::Account) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let result = git::lookup(&acc);
        let _ = tx.send(Msg::Git { acc, result });
    });
}

/// GitHub sign-in in a thread: get a code, then poll until the user enters it, the code
/// expires or `cancel` is set.
/// `push`: ask for the scopes of push too.
pub fn spawn_signin(tx: &Sender<Msg>, id: u64, cancel: Arc<AtomicBool>, push: bool) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        let dev = match github::device_code(push) {
            Ok(d) => d,
            Err(e) => {
                let _ = tx.send(Msg::Device { id, result: Err(e) });
                return;
            }
        };
        let _ = tx.send(Msg::Device { id, result: Ok(dev.clone()) });
        let start = std::time::Instant::now();
        let mut interval = dev.interval;
        let result = loop {
            // Sleep in small steps: Cancel must stop the poll soon.
            for _ in 0..interval * 4 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
            }
            if start.elapsed().as_secs() > dev.expires_in {
                break Err(tr("The code expired. Sign in again."));
            }
            match github::poll(&dev) {
                github::Poll::Pending => {}
                github::Poll::SlowDown => interval += 5,
                github::Poll::Token(t) => break github::account(&t),
                github::Poll::Denied => break Err(tr("The sign-in was cancelled on GitHub.")),
                github::Poll::Expired => break Err(tr("The code expired. Sign in again.")),
                github::Poll::Failed(e) => break Err(fill(&tr("GitHub sign-in failed: {}"), &[&e])),
            }
        };
        if !cancel.load(Ordering::Relaxed) {
            let _ = tx.send(Msg::SignedIn { id, result });
        }
    });
}

pub fn user_exists(name: &str) -> bool {
    fs::read_to_string("/etc/passwd").unwrap_or_default().lines().any(|l| l.split(':').next() == Some(name))
}

pub fn username_error(user: &str) -> Option<&'static str> {
    let valid = !user.is_empty()
        && user.len() <= 32
        && user.starts_with(|c: char| c.is_ascii_lowercase())
        && user.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !valid {
        return Some(n_("Username: start with a lower case letter. Use only a-z, 0-9, - and _."));
    }
    if user == "root" || user_exists(user) {
        return Some(n_("This username exists already."));
    }
    None
}

/// True when /etc/shells lists zsh.
pub fn has_zsh() -> bool {
    fs::read_to_string("/etc/shells").unwrap_or_default().lines().any(|l| l.trim().ends_with("/zsh"))
}

/// IPv4 addresses of the network interfaces, without container and VM bridges.
pub fn ip_addresses() -> String {
    let out = Command::new("ip").args(["-o", "-4", "addr", "show", "scope", "global"]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    parse_ip_addresses(&text)
}

/// Container and VM interfaces. Docker networks are "br-" and 12 hex digits;
/// host bridges such as br-lan stay.
fn is_container_iface(iface: &str) -> bool {
    const SKIP: [&str; 5] = ["docker", "veth", "virbr", "lxc", "cni"];
    let docker_net = iface.strip_prefix("br-").is_some_and(|id| id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit()));
    docker_net || SKIP.iter().any(|p| iface.starts_with(p))
}

/// `ip -o -4 addr` lines: "2: eth0    inet 10.0.2.15/24 ...". Returns "10.0.2.15, ...".
pub fn parse_ip_addresses(text: &str) -> String {
    let mut addrs: Vec<&str> = vec![];
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let (Some(iface), Some(addr)) = (f.get(1), f.iter().position(|w| *w == "inet").and_then(|i| f.get(i + 1))) else {
            continue;
        };
        if is_container_iface(iface) {
            continue;
        }
        let addr = addr.split('/').next().unwrap_or(addr);
        if !addrs.contains(&addr) {
            addrs.push(addr);
        }
    }
    addrs.join(", ")
}

/// The full name is optional. Without one, armbian-firstlogin uses the username with
/// a capital first letter: the wizard writes the same, so that no question comes.
pub fn realname_or_username(realname: &str, username: &str) -> String {
    let name = realname.trim();
    if !name.is_empty() {
        return name.to_string();
    }
    let mut c = username.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Keep the lines of the existing file. Replace the variables that the wizard sets.
/// The git presets are always removed first: an earlier write must not leave them.
pub fn write_preset(path: &str, vars: &[(&str, String)]) -> std::io::Result<()> {
    let mut out = String::new();
    for line in fs::read_to_string(path).unwrap_or_default().lines() {
        let key = line.split('=').next().unwrap_or("").trim();
        // An option that is off removes the value of the image too.
        if !vars.iter().any(|(k, _)| *k == key) && !GIT_VARS.contains(&key) && key != ROOT_SSH_VAR && !DESKTOP_VARS.contains(&key) && !KERNEL_VARS.contains(&key) {
            out.push_str(line);
            out.push('\n');
        }
    }
    for (k, v) in vars {
        out.push_str(&format!("{k}={}\n", shell_quote(v)));
    }
    wifi::write_private(path, out.as_bytes())
}

/// The variables as lines for the dry run. Passwords are hidden.
pub fn dry_run_lines(vars: &[(&str, String)]) -> Vec<String> {
    vars.iter().map(|(k, v)| if k.contains("PASSWORD") { format!("{k}='********'") } else { format!("{k}={}", shell_quote(v)) }).collect()
}

/// Remove escape sequences (colors, clear screen) from firstlogin output.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

/// Progress of armbian-firstlogin from its output: known steps, else a small step per line.
pub fn setup_progress(line: &str, current: f32) -> f32 {
    const STEPS: [(&str, f32); 10] = [
        ("Switching the desktop", 0.02),
        ("Switching the kernel", 0.02),
        ("Waiting for system to finish booting", 0.10),
        ("Waiting for network startup", 0.20),
        ("Welcome to", 0.30),
        ("Shell:", 0.40),
        ("has been created", 0.60),
        ("Keyboard:", 0.85),
        ("Applying dotfiles from", 0.88),
        ("Now starting desktop", 0.95),
    ];
    let step = STEPS.iter().filter(|(s, _)| line.contains(s)).map(|(_, p)| *p).fold(0.0, f32::max);
    // A desktop switch prints thousands of package lines: they do not move the bar.
    const APT: [&str; 9] = ["Get:", "Unpacking", "Setting up", "Selecting", "Preparing", "Removing", "Purging", "Processing", "Reading"];
    if APT.iter().any(|a| line.trim_start().starts_with(a)) {
        return step.max(current);
    }
    step.max(current).max((current + 0.02).min(0.9))
}

/// Run armbian-firstlogin and wait for it. `line` gets the progress and each line of the
/// output, without escape sequences. Ok(true): the setup worked.
/// `locked`: the caller holds the lock of armbian-firstlogin (the text wizard): the child
/// must not take it again (ARMBIAN_FIRSTLOGIN_LOCKED).
pub fn run_firstlogin(firstlogin: &str, locked: bool, mut line: impl FnMut(f32, &str)) -> Result<bool, String> {
    // armbian-firstlogin needs a terminal (tty -s): run it in one with script(1).
    // One stream keeps the order of the lines.
    let mut child = Command::new("script")
        .args(["-q", "-e", "-c", &format!("bash {}", shell_quote(firstlogin)), "/dev/null"])
        .env("TERM", "dumb")
        .env("ARMBIAN_FIRSTLOGIN_LOCKED", if locked { "1" } else { "" })
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| fill(&tr("Cannot start {}: {}"), &[firstlogin, &e.to_string()]))?;
    let mut progress = 0.05f32;
    if let Some(out) = child.stdout.take() {
        // Bytes, not lines(): a line that is not UTF-8 must not stop the reading.
        let mut reader = BufReader::new(out);
        let mut buf = Vec::new();
        while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
            let text = strip_ansi(String::from_utf8_lossy(&buf).trim_end_matches('\n'));
            buf.clear();
            if text.trim().is_empty() {
                continue;
            }
            progress = setup_progress(&text, progress);
            line(progress, &text);
        }
    }
    Ok(child.wait().map(|s| s.success()).unwrap_or(false))
}

/// The account form. The front end copies the input here.
#[derive(Clone, Debug, Default)]
pub struct Form {
    /// A local username, or "@user" for a git account.
    pub account: String,
    pub realname: String,
    pub username: String,
    pub password: String,
    pub password2: String,
    /// "bash" or "zsh".
    pub shell: String,
    pub import_keys: bool,
    pub import_dotfiles: bool,
    /// Disable root password login over SSH: root logs in with a key only. On by default.
    pub root_ssh_key_only: bool,
    /// GitHub: push from this device too. Off by default: the device only signs commits.
    pub gh_push: bool,
}

/// What the git account line shows.
#[derive(Clone, Debug, Default)]
pub struct GitView {
    pub title: String,
    pub detail: String,
    pub found: bool,
    pub warn: bool,
    pub checking: bool,
    /// The values that the account filled.
    pub name: String,
    pub username: String,
    pub source: String,
    pub keys: i32,
    pub keys_url: String,
    pub dotfiles_url: String,
    /// The profile picture file. None: no picture.
    pub avatar: Option<Vec<u8>>,
    /// Counts the accounts that filled the fields. The focus moves on each new one.
    pub filled: i32,
}

/// GitHub sign-in, as the account page shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SignIn {
    /// Not started. The page offers it for a GitHub account.
    #[default]
    Idle,
    /// Waiting for the code.
    Starting,
    /// The user enters the code.
    Code(github::DeviceCode),
    Done(github::SignedIn),
    Failed(String),
}

pub struct Wizard {
    pub form: Form,
    pub signin: SignIn,
    /// Number of the newest sign-in: answers of older ones are ignored.
    signin_id: u64,
    signin_cancel: Option<Arc<AtomicBool>>,
    /// The account of the sign-in. Another account in the first field ends the sign-in.
    signin_acc: Option<git::Account>,
    /// armbian-firstlogin installs PRESET_GIT_HOME. Else the sign-in is not offered: the key
    /// would go to the account, but not to the device.
    pub git_home_ok: bool,
    pub git: GitView,
    pub tz: List,
    pub locale: List,
    pub kb: List,
    /// List 3: the desktops to switch to. Empty: no desktop, or no list yet.
    pub desk: List,
    /// The installed desktop and its tier. Empty: no desktop.
    pub desk_now: String,
    pub tier_now: String,
    /// The tier of the chosen desktop.
    pub tier: String,
    /// The desktop descriptions, as `desk.all`.
    pub desk_details: Vec<String>,
    /// The kernels to switch to: the newest of each branch. Empty: no switch.
    pub kernels: Vec<Kernel>,
    /// The installed kernel.
    pub kernel_now: Kernel,
    /// The branch of the chosen kernel.
    pub kernel: String,
    /// A network check found the network: a kernel switch can download.
    pub online: bool,
    /// The user changed the value: detection must not replace it.
    pub touched: [bool; 3],
    /// The username follows the first field (or the git login) until the user edits it.
    pub username_auto: bool,
    /// The full name follows the git account until the user edits it.
    pub name_auto: bool,
    /// The "@user" account in the first field that a lookup runs for. None: no lookup.
    git_current: Option<git::Account>,
    /// The account that filled the fields, and what it has. Its presets go to the file.
    pub git_result: Option<(git::Account, git::Found)>,
    /// Results per account: the GitHub API allows 60 requests per hour without a sign-in.
    git_cache: HashMap<git::Account, git::Lookup>,
    /// The account whose import choices (SSH keys, dotfiles) the check boxes show.
    git_choice: Option<git::Account>,
    /// Git presets of the image (PRESET_USER_KEY). They stay when no account fills the fields.
    git_keep: Vec<(&'static str, String)>,
    /// KEYS_FILE holds the keys of the account: PRESET_USER_KEY points to it.
    keys_file: bool,
    pub has_zsh: bool,
    /// The IPv4 addresses. Empty: no network.
    pub ip: String,
    /// The layout that the input uses now.
    pub active_kb: String,
    pub wifi_iface: Option<String>,
    pub wifi_nets: Vec<wifi::Net>,
    checking: bool,
    /// Number of the newest network check: the results of older checks are ignored.
    check_id: u64,
    pub dry_run: bool,
    /// Off with ONLINE_LOOKUPS=no: the network check asks no server.
    lookups: bool,
    /// Off with the preset SET_LANG_BASED_ON_LOCATION=n, as in armbian-firstlogin: the time
    /// zone, locale and keyboard of the image stay.
    geolocation: bool,
    /// Values before the region page opened: Cancel restores them.
    saved: Option<([String; 3], [bool; 3])>,
    /// The form can be sent.
    pub can_apply: bool,
    /// The username error to show. Empty: none.
    pub account_error: String,
    pub tx: Sender<Msg>,
    /// The English keyboard names ("Slovenian (si)"), by value: the labels in the language
    /// in use come from them.
    kb_english: HashMap<String, String>,
}

/// The step of the setup that a line of armbian-firstlogin starts. The text for the
/// progress, to translate with tr().
pub fn setup_step(line: &str) -> Option<&'static str> {
    const STEPS: [(&str, &str); 12] = [
        ("Touch the security key: it makes the GitHub push key.", n_("Touch the security key: it makes the GitHub push key.")),
        ("Switching the desktop", n_("Switching the desktop")),
        ("Switching the kernel", n_("Switching the kernel")),
        ("Waiting for system to finish booting", n_("Waiting for the system to start")),
        ("Waiting for network startup", n_("Waiting for the network")),
        ("Shell:", n_("Setting the shell")),
        ("has been created", n_("Account created")),
        ("Detected timezone", n_("Setting the time zone")),
        ("Generating locales", n_("Setting the language")),
        ("Keyboard:", n_("Setting the keyboard")),
        ("Applying dotfiles from", n_("Applying dotfiles")),
        ("Now starting desktop", n_("Starting the desktop")),
    ];
    STEPS.iter().find(|(s, _)| line.contains(s)).map(|(_, t)| *t)
}

impl Wizard {
    /// Start values: presets, else the answers before the restart, else the image defaults.
    pub fn new(preset: &BTreeMap<String, String>, resume: &BTreeMap<String, String>, tx: Sender<Msg>, dry_run: bool) -> Self {
        let lookups = online_lookups(&read_vars(ONLINE_LOOKUPS));
        let has = |k: &str| preset.get(k).is_some_and(|v| !v.is_empty());
        let (tz, locale, kb) = data::system_defaults();
        let resumed = !resume.is_empty();
        let start = |p: &str, r: &str, d: String| {
            let some = |v: &&String| !v.is_empty();
            preset.get(p).filter(some).or(resume.get(r).filter(some)).cloned().unwrap_or(d)
        };
        let kb_preset = preset.get("PRESET_KEYBOARD_LAYOUT").filter(|l| !l.is_empty()).map(|l| {
            match preset.get("PRESET_KEYBOARD_VARIANT").filter(|v| !v.is_empty()) {
                Some(v) => format!("{l}:{v}"),
                None => l.clone(),
            }
        });
        let active_kb = match (std::env::var("XKB_DEFAULT_LAYOUT"), std::env::var("XKB_DEFAULT_VARIANT")) {
            (Ok(l), Ok(v)) if !v.is_empty() => format!("{l}:{v}"),
            (Ok(l), _) => l,
            _ => kb.clone(),
        };
        let zsh = has_zsh();
        let get = |k: &str| resume.get(k).cloned().unwrap_or_default();
        let form = Form {
            account: get("ACCOUNT"),
            realname: get("NAME"),
            username: get("USER"),
            shell: resume.get("SHELL").filter(|v| !v.is_empty()).cloned().unwrap_or_else(|| (if zsh { "zsh" } else { "bash" }).into()),
            import_keys: resume.get("IMPORT_KEYS").is_none_or(|v| v != "0"),
            import_dotfiles: resume.get("IMPORT_DOTFILES").is_none_or(|v| v != "0"),
            // On, unless the image preset says otherwise.
            root_ssh_key_only: resume.get("ROOT_SSH_KEY_ONLY").map_or_else(|| preset.get(ROOT_SSH_VAR).is_none_or(|v| v == "yes" || v.is_empty()), |v| v == "1"),
            gh_push: resume.get("GH_PUSH").is_some_and(|v| v == "1"),
            ..Default::default()
        };
        let git_result = resume.get("GIT").map(|g| git::parse(g)).and_then(|i| match i {
            git::Input::Ok(acc) => Some((
                acc,
                git::Found {
                    name: resume.get("GIT_NAME").cloned(),
                    keys: resume.get("GIT_KEYS").and_then(|k| k.parse().ok()).unwrap_or(0),
                    dotfiles: resume.get("GIT_DOTFILES").is_some_and(|d| d == "1"),
                    avatar: None,
                    // Not kept over a restart: the setup then downloads the keys.
                    key_lines: String::new(),
                    email: resume.get("GIT_EMAIL").filter(|e| !e.is_empty()).cloned(),
                },
            )),
            _ => None,
        });
        // A dry run on a system without a desktop: GNOME, for a look at the desktop page.
        let desk_now = installed_desktop().or_else(|| dry_run.then(|| ("gnome".to_string(), "mid".to_string()))).unwrap_or_default();
        // The start choice: the answer before a restart, else the preset of the image.
        let pick = |r: &str, p: &str| resume.get(r).or_else(|| preset.get(p)).filter(|v| !v.is_empty()).cloned();
        let desk_start = pick("DESKTOP", "PRESET_DESKTOP");
        let tier_start = pick("DESKTOP_TIER", "PRESET_DESKTOP_TIER").filter(|t| TIERS.contains(&t.as_str()));
        let mut w = Wizard {
            form,
            signin: SignIn::Idle,
            signin_id: 0,
            signin_cancel: None,
            signin_acc: None,
            // A dry run installs nothing. The front end checks armbian-firstlogin.
            git_home_ok: dry_run,
            git: GitView { name: get("GIT_NAME"), username: get("GIT_USERNAME"), source: get("GIT_SOURCE"), ..Default::default() },
            tz: {
                let value = start("PRESET_TIMEZONE", "TZ", tz);
                let mut all = data::timezones();
                data::add_timezone(&mut all, &value);
                List::new(all, value)
            },
            locale: List::new(data::locales(), start("PRESET_LOCALE", "LOCALE", locale)),
            kb: List::new(data::keyboards(), kb_preset.clone().or_else(|| resume.get("KB").cloned()).unwrap_or(kb)),
            desk: List::new(vec![], desk_start.unwrap_or_default()),
            desk_now: desk_now.0.clone(),
            tier_now: desk_now.1.clone(),
            tier: tier_start.unwrap_or(desk_now.1),
            desk_details: vec![],
            kernels: vec![],
            kernel_now: Kernel::default(),
            kernel: pick("KERNEL", "PRESET_KERNEL").unwrap_or_default(),
            // A keyboard layout restart keeps the result of the network check.
            online: resume.get("ONLINE").is_some_and(|v| v == "1"),
            touched: [has("PRESET_TIMEZONE") || resumed, has("PRESET_LOCALE") || resumed, kb_preset.is_some() || resumed],
            // After a restart: the user edited a field when its flag is 0.
            username_auto: resume.get("USER_AUTO").is_none_or(|v| v != "0"),
            name_auto: resume.get("NAME_AUTO").is_none_or(|v| v != "0"),
            git_current: None,
            // A finished lookup keeps its import choices.
            git_choice: git_result.as_ref().map(|(acc, _)| acc.clone()),
            git_result,
            git_cache: HashMap::new(),
            git_keep: GIT_VARS.iter().filter_map(|&k| preset.get(k).filter(|v| !v.is_empty()).map(|v| (k, v.clone()))).collect(),
            keys_file: false,
            has_zsh: zsh,
            ip: ip_addresses(),
            active_kb,
            wifi_iface: wifi::interface(),
            wifi_nets: vec![],
            checking: false,
            check_id: 0,
            dry_run,
            lookups,
            geolocation: geolocation(preset, lookups),
            saved: None,
            can_apply: false,
            account_error: String::new(),
            tx,
            kb_english: HashMap::new(),
        };
        w.kb_english = w.kb.all.iter().map(|i| (i.value.clone(), i.label.clone())).collect();
        if let Some((acc, f)) = w.git_result.clone() {
            let r = git::Lookup::Found(f.clone());
            w.status(&git::title(&acc, &r), &git::detail(&acc, &r), true, false, false);
            w.show_found(&acc, &f);
        }
        w.update_ready();
        w
    }

    /// The keyboard names in the language in use (i18n). The list keeps its search.
    pub fn relabel_keyboards(&mut self) {
        for item in &mut self.kb.all {
            if let Some(en) = self.kb_english.get(&item.value) {
                // "Slovenian (si)": the name, then the layout in brackets.
                item.label = match en.rsplit_once(" (") {
                    Some((name, code)) => format!("{} ({code}", crate::i18n::tr_keyboard(name)),
                    None => crate::i18n::tr_keyboard(en),
                };
            }
        }
        self.kb.all.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
        let search = self.kb.search.clone();
        self.kb.filter(&search);
    }

    /// The first field starts with "@": a git account.
    pub fn is_git(&self) -> bool {
        self.form.account.trim_start().starts_with('@')
    }

    /// A new keyboard layout is chosen but not active yet.
    pub fn layout_changed(&self) -> bool {
        self.kb.value != self.active_kb
    }

    /// The keyboard as layout and variant.
    pub fn kb_parts(&self) -> (&str, &str) {
        self.kb.value.split_once(':').unwrap_or((&self.kb.value, ""))
    }

    /// Network check and location lookup in a thread. `quiet`: a background check on the Wi-Fi page.
    /// A new check replaces a running one: only the newest result counts.
    pub fn start_check(&mut self, quiet: bool) {
        if quiet && self.checking {
            return;
        }
        self.checking = true;
        self.check_id += 1;
        let id = self.check_id;
        let tx = self.tx.clone();
        let (lookups, locate) = (self.lookups, self.geolocation);
        std::thread::spawn(move || {
            // A cable with a link: wait up to 20 s for the address (DHCP). Else check once:
            // the Wi-Fi page checks again every 5 s, for a cable that comes later.
            let start = std::time::Instant::now();
            let (online, loc) = loop {
                let r = if wifi::fake_offline() { (false, None) } else { data::detect(lookups, locate) };
                if r.0 || quiet || !wifi::wired_link() || start.elapsed().as_secs() >= 20 {
                    break r;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            };
            let _ = tx.send(Msg::Checked { id, online, loc, quiet });
        });
    }

    /// The result of a network check, on `page`. Returns the page to go to.
    pub fn checked(&mut self, page: i32, id: u64, online: bool, loc: Option<Location>, quiet: bool) -> Option<i32> {
        // An older check.
        if id != self.check_id {
            return None;
        }
        self.checking = false;
        self.online |= online;
        if page == PAGE_ACCOUNT {
            // The account page shows already (after Wi-Fi): the location comes late.
            // Empty fields: all three values change, and a new keyboard layout restarts the
            // wizard as usual. After the first typed character: the keyboard stays, because
            // the user types the password with it.
            let loc = loc?;
            let f = &self.form;
            let empty = f.account.is_empty() && f.realname.is_empty() && f.username.is_empty() && f.password.is_empty() && f.password2.is_empty();
            self.apply_location(&loc, empty);
            return empty.then_some(PAGE_ACCOUNT);
        }
        // The user is on another page now.
        if ![PAGE_CHECK, PAGE_WIFI].contains(&page) {
            return None;
        }
        if let Some(loc) = loc {
            self.apply_location(&loc, true);
        }
        if online {
            // Without a location: the image defaults.
            Some(PAGE_ACCOUNT)
        } else if quiet {
            // Background check on the Wi-Fi page: still offline.
            None
        } else if self.wifi_iface.is_some() {
            Some(PAGE_WIFI)
        } else {
            // No network and no Wi-Fi: the image defaults.
            Some(PAGE_ACCOUNT)
        }
    }

    /// Use the location for the values that the user did not change.
    /// `keyboard`: false keeps the keyboard, when the user types with it already.
    pub fn apply_location(&mut self, loc: &Location, keyboard: bool) {
        if !self.touched[0] {
            data::add_timezone(&mut self.tz.all, &loc.timezone);
            if self.tz.all.iter().any(|i| i.value == loc.timezone) {
                self.tz.value = loc.timezone.clone();
                self.tz.filter("");
            }
        }
        if !self.touched[1] {
            if let Some(l) = data::locale_for(&self.locale.all, &loc.country_code) {
                self.locale.value = l;
            }
        }
        if keyboard && !self.touched[2] {
            if let Some(k) = data::keyboard_for(&self.kb.all, &loc.country_code) {
                self.kb.value = k;
            }
        }
    }

    /// Pick a row of a list: 0 time zone, 1 locale, 2 keyboard. True: the value changed.
    pub fn pick(&mut self, n: usize, row: i32) -> bool {
        let list = self.list(n);
        let before = list.value.clone();
        list.pick(row);
        let changed = list.value != before;
        if changed {
            if let Some(t) = self.touched.get_mut(n) {
                *t = true;
            }
        }
        changed
    }

    pub fn list(&mut self, n: usize) -> &mut List {
        match n {
            0 => &mut self.tz,
            1 => &mut self.locale,
            3 => &mut self.desk,
            _ => &mut self.kb,
        }
    }

    /// The supported desktops came. The installed desktop is in the list, also when it is
    /// not supported here.
    pub fn set_desktops(&mut self, found: Vec<(String, String, String)>) {
        if self.desk_now.is_empty() {
            return;
        }
        let mut found = found;
        if !found.iter().any(|(n, _, _)| *n == self.desk_now) {
            found.insert(0, (self.desk_now.clone(), self.desk_now.clone(), String::new()));
        }
        let item = |value: &str, label: &str| Item { value: value.into(), label: label.into(), countries: vec![] };
        // A start choice (preset or restart) that the list has, else the installed desktop.
        let start = if found.iter().any(|(n, _, _)| *n == self.desk.value) {
            self.desk.value.clone()
        } else {
            // The list rejects the desktop of the start choice: its tier goes too.
            if !self.desk.value.is_empty() {
                self.tier = self.tier_now.clone();
            }
            self.desk_now.clone()
        };
        self.desk = List::new(found.iter().map(|(n, t, _)| item(n, t)).collect(), start);
        self.desk_details = found.into_iter().map(|(_, _, d)| d).collect();
    }

    /// The chosen desktop and tier, when they differ from the installed ones.
    pub fn desktop_choice(&self) -> Option<(String, String)> {
        let changed = !self.desk_now.is_empty() && !self.desk.value.is_empty() && (self.desk.value != self.desk_now || self.tier != self.tier_now);
        changed.then(|| (self.desk.value.clone(), self.tier.clone()))
    }

    /// The kernels came. The installed branch is in the list, also when the index has no
    /// kernel of it. A start choice that the list does not have goes.
    pub fn set_kernels(&mut self, found: Option<(Kernel, Vec<Kernel>)>) {
        let Some((now, mut all)) = found else {
            self.kernels.clear();
            self.kernel.clear();
            return;
        };
        if !all.iter().any(|k| k.branch == now.branch) {
            all.insert(0, now.clone());
        }
        if !all.iter().any(|k| k.branch == self.kernel) {
            self.kernel = now.branch.clone();
        }
        self.kernel_now = now;
        self.kernels = all;
    }

    /// A kernel switch is possible: another branch exists, and the network to download it.
    pub fn kernel_offer(&self) -> bool {
        self.online && self.kernels.len() > 1
    }

    /// The chosen branch, when it differs from the installed one.
    pub fn kernel_choice(&self) -> Option<String> {
        (self.kernel_offer() && !self.kernel.is_empty() && self.kernel != self.kernel_now.branch).then(|| self.kernel.clone())
    }

    /// The chosen kernel as the user reads it: "edge · 7.3.8".
    pub fn kernel_label(&self) -> String {
        self.kernels.iter().find(|k| k.branch == self.kernel).map_or_else(String::new, |k| format!("{} · {}", k.branch, k.linux))
    }

    /// The next (1) or previous (-1) branch, for the text setup.
    pub fn step_kernel(&mut self, by: isize) {
        let n = self.kernels.len() as isize;
        if n == 0 {
            return;
        }
        let i = self.kernels.iter().position(|k| k.branch == self.kernel).map_or(0, |i| (i as isize + by).rem_euclid(n));
        self.kernel = self.kernels[i as usize].branch.clone();
    }

    /// The next tier, for the text setup.
    pub fn next_tier(&mut self) {
        let i = TIERS.iter().position(|t| *t == self.tier).map_or(0, |i| (i + 1) % TIERS.len());
        self.tier = TIERS[i].into();
    }

    /// The region page opens: keep the values for Cancel.
    pub fn region_open(&mut self) {
        self.saved = Some(([self.tz.value.clone(), self.locale.value.clone(), self.kb.value.clone()], self.touched));
    }

    /// The region page closes with OK. A search that hides the value takes its best match.
    /// `keyboard_only`: the keyboard step before the Wi-Fi page. The keyboard counts as chosen.
    pub fn region_done(&mut self, keyboard_only: bool) {
        for n in 0..3 {
            let list = self.list(n);
            let (before, text) = (list.value.clone(), list.search.clone());
            list.take_match(&text);
            let changed = list.value != before;
            list.filter("");
            if changed {
                self.touched[n] = true;
            }
        }
        if keyboard_only {
            self.touched[2] = true;
        }
    }

    /// The page after the region page shows. The values from before are not needed now.
    /// The front end calls it only after the page changed: after a failed restart, Cancel
    /// still restores the layout that is active.
    pub fn region_closed(&mut self) {
        self.saved = None;
    }

    /// Cancel on the region page: the values from before.
    pub fn region_cancel(&mut self) {
        if let Some(([tz, locale, kb], touched)) = self.saved.take() {
            self.tz.value = tz;
            self.locale.value = locale;
            self.kb.value = kb;
            self.touched = touched;
        }
        for n in 0..3 {
            self.list(n).filter("");
        }
    }

    /// The first field changed. A plain name is the local username. "@user" is a git account.
    /// Returns the account to look up after a pause in the typing.
    pub fn account_edited(&mut self, text: &str) -> Option<git::Account> {
        self.form.account = text.to_string();
        if !self.is_git() && self.username_auto {
            self.form.username = text.trim().to_string();
        }
        let acc = self.git_changed();
        self.update_ready();
        acc
    }

    pub fn realname_edited(&mut self, text: &str) {
        self.form.realname = text.to_string();
        self.name_auto = false;
    }

    pub fn username_edited(&mut self, text: &str) {
        self.form.username = text.to_string();
        self.username_auto = false;
        self.update_ready();
    }

    /// The network came or went. True: the git field must be looked up again.
    pub fn set_ip(&mut self, ip: String) -> bool {
        let changed = ip.is_empty() != self.ip.is_empty();
        self.ip = ip;
        changed && self.is_git()
    }

    /// The first field changed, or the network came or went. Returns the account to look
    /// up after a pause in the typing. None: a local account, or the result is known.
    pub fn git_changed(&mut self) -> Option<git::Account> {
        self.git_current = None;
        // Another account ends the sign-in. A network change keeps it.
        if self.signin_acc.is_some() && !matches!(git::parse(&self.form.account), git::Input::Ok(a) if Some(&a) == self.signin_acc.as_ref()) {
            self.signin_stop();
        }
        let acc = match git::parse(&self.form.account) {
            // A local account.
            git::Input::Name => {
                self.git_drop();
                None
            }
            _ if self.ip.is_empty() => {
                self.git_drop();
                self.status(&tr("A git account needs a network connection"), &tr("Remove the @ to create a local account."), false, true, false);
                None
            }
            git::Input::Partial => {
                self.git_drop();
                self.status(&tr("Type your GitHub username"), &tr("For another server: @user@server"), false, false, false);
                None
            }
            git::Input::Invalid(e) => {
                self.git_drop();
                self.status(&tr(e), "", false, true, false);
                None
            }
            git::Input::Ok(acc) => Some(acc),
        };
        let acc = acc?;
        self.git_drop();
        self.git_current = Some(acc.clone());
        if let Some(r) = self.git_cache.get(&acc).cloned() {
            self.git_show(&acc, r);
            self.update_ready();
            return None;
        }
        self.status(&fill(&tr("Looking up {} on {}"), &[&acc.user, &git::source_name(&acc.host)]), "", false, false, true);
        self.update_ready();
        Some(acc)
    }

    /// A lookup answered. False: the input changed in the meantime.
    pub fn git_answer(&mut self, acc: git::Account, result: git::Lookup) -> bool {
        // No answer is not kept: the next try can work.
        if result != git::Lookup::Unreachable {
            self.git_cache.insert(acc.clone(), result.clone());
        }
        if self.git_current.as_ref() != Some(&acc) {
            return false;
        }
        self.git_show(&acc, result);
        self.update_ready();
        true
    }

    fn status(&mut self, title: &str, detail: &str, found: bool, warn: bool, checking: bool) {
        let g = &mut self.git;
        g.title = title.into();
        g.detail = detail.into();
        g.found = found;
        g.warn = warn;
        g.checking = checking;
    }

    /// Forget the account that filled the fields. The fields it filled are cleared again.
    fn git_drop(&mut self) {
        self.status("", "", false, false, false);
        if self.git_result.take().is_none() {
            return;
        }
        let g = &mut self.git;
        g.name.clear();
        g.username.clear();
        g.keys = 0;
        g.avatar = None;
        g.keys_url.clear();
        g.dotfiles_url.clear();
        if self.name_auto {
            self.form.realname.clear();
        }
        if self.username_auto {
            self.form.username = if self.is_git() { String::new() } else { self.form.account.trim().to_string() };
        }
    }

    fn show_found(&mut self, acc: &git::Account, f: &git::Found) {
        let g = &mut self.git;
        g.keys = f.keys as i32;
        g.keys_url = if f.keys > 0 { acc.keys_url().trim_start_matches("https://").into() } else { String::new() };
        g.dotfiles_url = if f.dotfiles { acc.dotfiles_page() } else { String::new() };
    }

    /// Show the result. A found account fills the full name and the username that the
    /// user did not edit, and offers its SSH keys and dotfiles. The password is next.
    fn git_show(&mut self, acc: &git::Account, r: git::Lookup) {
        let found = matches!(r, git::Lookup::Found(_));
        self.status(&git::title(acc, &r), &git::detail(acc, &r), found, !found, false);
        let git::Lookup::Found(f) = r else { return };
        self.git_current = None;
        self.git.source = git::source_name(&acc.host);
        let name = f.name.clone().unwrap_or_else(|| acc.user.clone());
        if self.name_auto {
            self.form.realname = name.clone();
        }
        self.git.name = name;
        // The git login is the username too, when it is a valid Linux username.
        if self.username_auto {
            let user = git::linux_username(&acc.user);
            self.form.username = user.clone();
            self.git.username = user;
        }
        self.show_found(acc, &f);
        self.git.avatar = f.avatar.clone();
        // A new account offers everything again. The same account keeps the user's choices,
        // also when a lookup repeats after the network comes back.
        if self.git_choice.as_ref() != Some(acc) {
            self.form.import_keys = true;
            self.form.import_dotfiles = true;
            self.git_choice = Some(acc.clone());
        }
        self.git_result = Some((acc.clone(), f));
        self.git.filled += 1;
    }

    /// The account page offers the GitHub sign-in: a found GitHub account, and a network.
    pub fn signin_offered(&self) -> bool {
        matches!(&self.git_result, Some((acc, _)) if acc.kind == git::Kind::GitHub) && !self.ip.is_empty() && self.git_home_ok
    }

    /// Start the sign-in. Returns its number and its cancel flag for spawn_signin().
    pub fn signin_start(&mut self) -> Option<(u64, Arc<AtomicBool>)> {
        if !self.signin_offered() {
            return None;
        }
        self.signin_stop();
        self.signin_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        self.signin_cancel = Some(cancel.clone());
        self.signin_acc = self.git_result.as_ref().map(|(a, _)| a.clone());
        self.signin = SignIn::Starting;
        Some((self.signin_id, cancel))
    }

    /// Push from this device, or only sign commits. The sign-in asks GitHub for the scopes of
    /// one of them: a change during or after a sign-in starts a new sign-in at once, with a
    /// new code. Else the setup would continue without GitHub, and nothing would tell why.
    /// Returns the new sign-in for spawn_signin().
    pub fn set_gh_push(&mut self, on: bool) -> Option<(u64, Arc<AtomicBool>)> {
        if self.form.gh_push == on {
            return None;
        }
        self.form.gh_push = on;
        let active = !matches!(self.signin, SignIn::Idle | SignIn::Failed(_));
        self.signin_stop();
        if active { self.signin_start() } else { None }
    }

    /// End the sign-in, or forget the signed-in account.
    pub fn signin_stop(&mut self) {
        if let Some(c) = self.signin_cancel.take() {
            c.store(true, Ordering::Relaxed);
        }
        self.signin_acc = None;
        self.signin = SignIn::Idle;
    }

    pub fn signin_code(&mut self, id: u64, result: Result<github::DeviceCode, String>) {
        if id != self.signin_id || self.signin != SignIn::Starting {
            return;
        }
        self.signin = match result {
            Ok(d) => SignIn::Code(d),
            Err(e) => SignIn::Failed(e),
        };
    }

    /// The sign-in ended. The account must be the one in the first field.
    pub fn signin_done(&mut self, id: u64, result: Result<github::SignedIn, String>) {
        if id != self.signin_id || !matches!(self.signin, SignIn::Code(_)) {
            return;
        }
        self.signin_cancel = None;
        let want = self.signin_acc.as_ref().map(|a| a.user.clone()).unwrap_or_default();
        self.signin = match result {
            Ok(s) if s.login.eq_ignore_ascii_case(&want) => {
                // The profile name, when the lookup did not get it: the full name the
                // user did not edit follows it.
                if let Some(name) = s.name.clone() {
                    if self.name_auto {
                        self.form.realname = name.clone();
                    }
                    self.git.name = name.clone();
                    // A later lookup of the same account (from the cache) keeps this name.
                    if let (Some((acc, f)), Some(sacc)) = (self.git_result.as_mut(), self.signin_acc.as_ref()) {
                        if acc == sacc {
                            f.name = Some(name.clone());
                        }
                    }
                    if let Some(git::Lookup::Found(f)) = self.signin_acc.as_ref().and_then(|a| self.git_cache.get_mut(a)) {
                        f.name = Some(name);
                    }
                }
                SignIn::Done(s)
            }
            Ok(s) => SignIn::Failed(fill(&tr("You signed in as {}, not as {}. Sign in again."), &[&s.login, &want])),
            Err(e) => SignIn::Failed(e),
        };
    }

    /// The signed-in account, when the sign-in belongs to the account that filled the fields.
    pub fn signed_in(&self) -> Option<&github::SignedIn> {
        match (&self.signin, &self.git_result, &self.signin_acc) {
            (SignIn::Done(s), Some((acc, _)), Some(sacc)) if acc == sacc => Some(s),
            _ => None,
        }
    }

    /// The form can be sent: a username without an error, and no "@user" that is still
    /// open. The passwords are checked on apply.
    pub fn update_ready(&mut self) {
        let git = self.is_git();
        let user = &self.form.username;
        // The username that the setup uses, from the field, the git login or Customize.
        let error = if user.is_empty() { None } else { username_error(user) };
        // The error shows once there is a username to judge: not during a lookup.
        let shown = if git && self.git_result.is_none() { None } else { error };
        self.account_error = shown.map(tr).unwrap_or_default();
        self.can_apply = !user.is_empty() && error.is_none() && (!git || self.git_result.is_some()) && !self.git.checking;
    }

    /// The account is complete and valid: the git account and the username. Else the error to show.
    pub fn check_account(&self) -> Result<(), String> {
        // "@user" that did not fill the fields yet.
        if self.is_git() && self.git_result.is_none() {
            return Err(if self.git.warn { self.git.title.clone() } else { tr("Wait for the git account, or remove the @ for a local account.") });
        }
        if let Some(e) = username_error(&self.form.username) {
            return Err(tr(e));
        }
        Ok(())
    }

    /// All answers are complete and valid. Else the error to show.
    pub fn check(&self) -> Result<(), String> {
        self.check_account()?;
        // A sign-in that runs: apply would continue without GitHub.
        if matches!(self.signin, SignIn::Starting | SignIn::Code(_)) {
            return Err(tr("Finish the GitHub sign-in, or cancel it."));
        }
        if self.form.password.is_empty() {
            return Err(tr("Enter a password."));
        }
        if self.form.password != self.form.password2 {
            return Err(tr("The passwords are not the same."));
        }
        Ok(())
    }

    /// Write the keys of the git account to KEYS_FILE, before preset_vars(). A failure keeps
    /// the download: PRESET_USER_KEY then holds the URL.
    pub fn write_keys(&mut self) {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        self.keys_file = false;
        let Some((_, found)) = self.git_result.as_ref() else { return };
        if found.key_lines.is_empty() || !self.form.import_keys {
            return;
        }
        let _ = fs::remove_file(KEYS_FILE);
        self.keys_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(KEYS_FILE)
            .and_then(|mut f| f.write_all(found.key_lines.as_bytes()))
            .is_ok();
    }

    /// The PRESET_* variables for armbian-firstlogin.
    pub fn preset_vars(&self) -> Vec<(&'static str, String)> {
        let (layout, variant) = self.kb_parts();
        let f = &self.form;
        let mut vars = vec![
            ("PRESET_ROOT_PASSWORD", f.password.clone()),
            ("PRESET_USER_NAME", f.username.clone()),
            ("PRESET_USER_PASSWORD", f.password.clone()),
            ("PRESET_DEFAULT_REALNAME", realname_or_username(&f.realname, &f.username)),
            ("PRESET_TIMEZONE", self.tz.value.clone()),
            ("PRESET_LOCALE", self.locale.value.clone()),
            (LOCATION_VAR, if self.geolocation { "y".into() } else { "n".into() }),
            ("PRESET_KEYBOARD_LAYOUT", layout.into()),
            ("PRESET_KEYBOARD_VARIANT", variant.into()),
            ("PRESET_USER_SHELL", if self.has_zsh && f.shell == "zsh" { "zsh".into() } else { "bash".into() }),
        ];
        if f.root_ssh_key_only {
            vars.push((ROOT_SSH_VAR, "yes".into()));
        }
        // armbian-firstlogin switches the desktop before it starts.
        if let Some((de, tier)) = self.desktop_choice() {
            vars.push(("PRESET_DESKTOP", de));
            vars.push(("PRESET_DESKTOP_TIER", tier));
        }
        // armbian-firstlogin installs the newest kernel of the branch. A live ISO: the
        // installed system does, from the request of the install.
        if let Some(branch) = self.kernel_choice().filter(|_| !crate::clone::live()) {
            vars.push(("PRESET_KERNEL", branch));
        }
        vars.extend(self.git_vars());
        vars
    }

    /// Presets from the git account that filled the fields, without the parts the user
    /// turned off. Without an account: the ones of the image.
    fn git_vars(&self) -> Vec<(&'static str, String)> {
        let Some((acc, found)) = self.git_result.as_ref() else {
            return self.git_keep.clone();
        };
        let mut vars = vec![];
        if found.keys > 0 && self.form.import_keys {
            // The keys that the lookup found, else a download by armbian-firstlogin.
            let key = if self.keys_file { format!("file://{KEYS_FILE}") } else { acc.keys_url() };
            vars.push(("PRESET_USER_KEY", key));
        }
        if found.dotfiles && self.form.import_dotfiles {
            vars.push(("PRESET_DOTFILES_URL", acc.dotfiles_url()));
        }
        vars.push(("PRESET_GIT_ACCOUNT", format!("{}/{}", acc.host, acc.user)));
        // git user.email without a sign-in. A sign-in gives the verified email instead.
        if let Some(email) = &found.email {
            vars.push(("PRESET_GIT_EMAIL", email.clone()));
        }
        vars
    }

    /// The answers for the restart with a new keyboard layout. `next`: the page after it.
    /// Passwords are not kept.
    pub fn resume_text(&self, next: i32) -> String {
        let (git, keys, dotfiles, email) = match &self.git_result {
            Some((acc, f)) => (format!("@{}@{}", acc.user, acc.host), f.keys, u8::from(f.dotfiles), f.email.clone().unwrap_or_default()),
            None => (String::new(), 0, 0, String::new()),
        };
        let one = |s: &str| s.replace('\n', " ");
        let (f, g) = (&self.form, &self.git);
        format!(
            "NEXT={next}\nDESKTOP={}\nDESKTOP_TIER={}\nKERNEL={}\nONLINE={}\nTZ={}\nLOCALE={}\nKB={}\nACCOUNT={}\nNAME_AUTO={}\nUSER_AUTO={}\nIMPORT_KEYS={}\nIMPORT_DOTFILES={}\nROOT_SSH_KEY_ONLY={}\nGH_PUSH={}\nNAME={}\nUSER={}\nSHELL={}\nGIT={git}\nGIT_KEYS={keys}\nGIT_DOTFILES={dotfiles}\nGIT_EMAIL={email}\nGIT_NAME={}\nGIT_USERNAME={}\nGIT_SOURCE={}\n",
            self.desk.value,
            self.tier,
            self.kernel,
            u8::from(self.online),
            self.tz.value,
            self.locale.value,
            self.kb.value,
            one(&f.account),
            u8::from(self.name_auto),
            u8::from(self.username_auto),
            u8::from(f.import_keys),
            u8::from(f.import_dotfiles),
            u8::from(f.root_ssh_key_only),
            u8::from(f.gh_push),
            one(&f.realname),
            one(&f.username),
            f.shell,
            one(&g.name),
            one(&g.username),
            one(&g.source)
        )
    }

    /// After a restart: a "@user" whose lookup ran during the restart starts again.
    pub fn resume_lookup(&mut self) -> Option<git::Account> {
        if self.git_result.is_none() && self.is_git() {
            return self.git_changed();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_switch_lines_do_not_move_the_bar() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(setup_progress("Switching the desktop to xfce.", 0.0), 0.02));
        assert!(near(setup_progress("Get:12 http://archive.ubuntu.com x", 0.05), 0.05));
        assert!(near(setup_progress("Setting up xfce4 (4.20) ...", 0.05), 0.05));
        assert!(near(setup_progress("Waiting for system to finish booting", 0.05), 0.10));
    }

    #[test]
    fn kernels_from_json() {
        let out = r#"noise {"installed":{"package":"linux-image-current-x86","branch":"current","version":"26.11.4","linux":"6.18.65"},
            "held":false,"branches":[{"branch":"legacy","versions":[{"version":"26.11.6","linux":"6.12.121"},{"version":"26.11.4","linux":"6.12.119"}]},
            {"branch":"current","versions":[{"version":"26.11.6","linux":"6.18.67"}]},{"branch":"edge","versions":[{"version":"26.11.6","linux":"7.3.8"}]}]}"#;
        let (now, all) = parse_kernels(out).unwrap();
        assert_eq!(now, Kernel { branch: "current".into(), linux: "6.18.65".into() });
        assert_eq!(all.iter().map(|k| format!("{} {}", k.branch, k.linux)).collect::<Vec<_>>(), ["legacy 6.12.121", "current 6.18.67", "edge 7.3.8"]);
        assert!(parse_kernels(&out.replace("\"held\":false", "\"held\":true")).is_none());
        assert!(parse_kernels(r#"{"installed":null,"held":false,"branches":[]}"#).is_none());
        assert!(parse_kernels("no json").is_none());
    }

    #[test]
    fn kernel_choice_and_preset() {
        let k = |b: &str, l: &str| Kernel { branch: b.into(), linux: l.into() };
        let mut w = wizard();
        w.online = true;
        w.kernel = "vendor".into();
        w.set_kernels(Some((k("current", "6.18.65"), vec![k("current", "6.18.67"), k("edge", "7.3.8")])));
        // A start choice that the list does not have: the installed branch.
        assert_eq!(w.kernel, "current");
        assert!(w.kernel_choice().is_none());
        assert!(!w.preset_vars().iter().any(|(k, _)| *k == "PRESET_KERNEL"));
        w.step_kernel(1);
        assert_eq!(w.kernel_label(), "edge · 7.3.8");
        assert!(w.preset_vars().contains(&("PRESET_KERNEL", "edge".into())));
        assert!(w.resume_text(0).contains("\nKERNEL=edge\nONLINE=1\n"));
        w.step_kernel(1);
        assert_eq!(w.kernel, "current");
        w.step_kernel(-1);
        assert_eq!(w.kernel, "edge");
        // No network: no switch.
        w.online = false;
        assert!(!w.kernel_offer() && w.kernel_choice().is_none());
        w.online = true;
        // No list: no switch.
        w.set_kernels(None);
        assert!(!w.kernel_offer() && w.kernel_choice().is_none());
    }

    #[test]
    fn desktops_from_json() {
        let out = "noise\n[{\"name\":\"xfce\",\"description\":\"XFCE - lightweight and fast desktop\",\"available\":true},\
                   {\"name\":\"mate\",\"description\":\"MATE\",\"available\":false},{\"name\":\"gnome\",\"available\":true}]";
        let d = parse_desktops(out);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0], ("xfce".into(), "XFCE".into(), "lightweight and fast desktop".into()));
        assert_eq!(d[1], ("gnome".into(), "gnome".into(), String::new()));
        assert!(parse_desktops("no json").is_empty());
    }

    fn wizard() -> Wizard {
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut w = Wizard::new(&BTreeMap::new(), &BTreeMap::new(), tx, true);
        w.ip = "10.0.2.15".into();
        w
    }

    #[test]
    fn location_preset() {
        // Without an answer, ONLINE_LOOKUPS of this machine decides: see online_lookups_setting.
        for (value, on) in [(Some("y"), true), (Some("n"), false), (Some("N"), false)] {
            let preset = value.map(|v| (LOCATION_VAR.to_string(), v.to_string())).into_iter().collect();
            let (tx, _rx) = std::sync::mpsc::channel();
            let w = Wizard::new(&preset, &BTreeMap::new(), tx, true);
            assert_eq!(w.geolocation, on, "{value:?}");
            // armbian-firstlogin gets the same answer.
            assert!(w.preset_vars().contains(&(LOCATION_VAR, if on { "y" } else { "n" }.into())));
        }
    }

    #[test]
    fn online_lookups_setting() {
        let vars = |k: &str, v: &str| BTreeMap::from([(k.to_string(), v.to_string())]);
        assert!(online_lookups(&BTreeMap::new()));
        assert!(online_lookups(&vars("ONLINE_LOOKUPS", "yes")));
        assert!(!online_lookups(&vars("ONLINE_LOOKUPS", "no")));
        // Without online lookups, only a preset turns the location lookup on.
        assert!(geolocation(&BTreeMap::new(), true));
        assert!(!geolocation(&BTreeMap::new(), false));
        assert!(!geolocation(&vars(LOCATION_VAR, ""), false));
        assert!(geolocation(&vars(LOCATION_VAR, "y"), false));
        assert!(!geolocation(&vars(LOCATION_VAR, "n"), true));
    }

    #[test]
    fn realname_default() {
        assert_eq!(realname_or_username("  Igor Pečovnik ", "igor"), "Igor Pečovnik");
        assert_eq!(realname_or_username("", "igor"), "Igor");
        assert_eq!(realname_or_username(" ", ""), "");
    }

    #[test]
    fn quote() {
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn list_filter() {
        let mut l = List::new(
            vec![
                Item { value: "a".into(), label: "Alpha".into(), countries: vec![] },
                Item { value: "b".into(), label: "Beta".into(), countries: vec![] },
            ],
            "b".into(),
        );
        assert_eq!(l.current(), 1);
        l.filter("bet");
        assert_eq!(l.current(), 0);
        assert_eq!(l.rows(), ["Beta"]);
        l.pick(0);
        assert_eq!(l.value, "b");
    }

    #[test]
    fn strip() {
        assert_eq!(strip_ansi("\x1b[92mok\x1b[0m\r"), "ok");
    }

    #[test]
    fn progress() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(setup_progress("Shell: BASH", 0.1), 0.4));
        assert!(near(setup_progress("some line", 0.4), 0.42));
        assert!(near(setup_progress("some line", 0.9), 0.9));
        assert!(near(setup_progress("Now starting desktop environment via sddm...", 0.6), 0.95));
        assert!(near(setup_progress("some line", 0.95), 0.95));
    }

    #[test]
    fn preset_file() {
        let path = std::env::temp_dir().join(format!("frg-preset-{}", std::process::id()));
        let path = path.to_str().unwrap();
        fs::write(path, "KEEP=1\nPRESET_USER_NAME='old'\nPRESET_USER_KEY='https://x/old.keys'\nPRESET_GIT_ACCOUNT='x/old'\n").unwrap();
        write_preset(path, &[("PRESET_USER_NAME", "new".into())]).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), "KEEP=1\nPRESET_USER_NAME='new'\n");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn dotfiles_progress() {
        assert!((setup_progress("Applying dotfiles from https://github.com/u/armbian-dotfiles.git", 0.85) - 0.88).abs() < 1e-6);
    }

    #[test]
    fn ip_list() {
        let text = "2: enp1s0    inet 10.0.2.15/24 brd 10.0.2.255 scope global dynamic enp1s0\n\
                    3: docker0    inet 172.17.0.1/16 brd 172.17.255.255 scope global docker0\n\
                    4: wlan0    inet 192.168.1.20/24 brd 192.168.1.255 scope global wlan0\n\
                    5: br-3f2a9c1d8e7b    inet 172.18.0.1/16 brd 172.18.255.255 scope global br-3f2a9c1d8e7b\n\
                    6: br-lan    inet 192.168.2.1/24 brd 192.168.2.255 scope global br-lan\n";
        assert_eq!(parse_ip_addresses(text), "10.0.2.15, 192.168.1.20, 192.168.2.1");
        assert_eq!(parse_ip_addresses(""), "");
    }

    #[test]
    fn local_account() {
        let mut w = wizard();
        assert!(w.account_edited("newuser").is_none());
        assert_eq!(w.form.username, "newuser");
        assert!(w.can_apply);
        assert_eq!(w.check().unwrap_err(), "Enter a password.");
        w.form.password = "a".into();
        w.form.password2 = "b".into();
        assert_eq!(w.check().unwrap_err(), "The passwords are not the same.");
        w.form.password2 = "a".into();
        assert!(w.check().is_ok());
        let vars = w.preset_vars();
        assert!(vars.contains(&("PRESET_USER_NAME", "newuser".into())));
        assert!(vars.contains(&("PRESET_DEFAULT_REALNAME", "Newuser".into())));
    }

    #[test]
    fn signin_fills_name_and_checks_login() {
        let mut w = wizard();
        let acc = w.account_edited("@octo").expect("a lookup");
        // The profile gave no name (rate limit): the login fills the full name.
        let found = git::Found { name: None, keys: 1, dotfiles: false, avatar: None, ..Default::default() };
        assert!(w.git_answer(acc, git::Lookup::Found(found)));
        assert_eq!(w.form.realname, "octo");
        assert!(w.signin_offered());
        // An armbian-firstlogin without PRESET_GIT_HOME: no sign-in.
        w.git_home_ok = false;
        assert!(!w.signin_offered() && w.signin_start().is_none());
        w.git_home_ok = true;
        let dev = github::DeviceCode { device_code: "d".into(), user_code: "AB-12".into(), uri: "u".into(), interval: 5, expires_in: 900 };
        let signed = |login: &str| github::SignedIn { token: "t".into(), login: login.into(), name: Some("Octo Cat".into()), email: "e".into() };
        // Another GitHub account signed in: refused.
        let (id, _) = w.signin_start().unwrap();
        w.signin_code(id, Ok(dev.clone()));
        w.signin_done(id, Ok(signed("other")));
        assert!(matches!(w.signin, SignIn::Failed(_)) && w.signed_in().is_none());
        // The right account: the profile name fills the full name.
        let (id, _) = w.signin_start().unwrap();
        w.signin_code(id, Ok(dev));
        w.signin_done(id, Ok(signed("Octo")));
        assert!(w.signed_in().is_some());
        assert_eq!(w.form.realname, "Octo Cat");
        // Another account in the first field ends the sign-in.
        w.account_edited("@other");
        assert!(w.signed_in().is_none() && w.signin == SignIn::Idle);
    }

    #[test]
    fn git_email_without_signin() {
        let mut w = wizard();
        let acc = w.account_edited("@octo").expect("a lookup");
        let found = git::Found { email: Some("7+octo@users.noreply.github.com".into()), ..Default::default() };
        assert!(w.git_answer(acc, git::Lookup::Found(found)));
        let vars = w.preset_vars();
        assert!(vars.contains(&("PRESET_GIT_EMAIL", "7+octo@users.noreply.github.com".into())));
        // A restart keeps it.
        let resume = read_vars_text(&w.resume_text(PAGE_ACCOUNT));
        let (tx, _rx) = std::sync::mpsc::channel();
        let w2 = Wizard::new(&BTreeMap::new(), &resume, tx, true);
        assert_eq!(w2.git_result.as_ref().and_then(|(_, f)| f.email.clone()).as_deref(), Some("7+octo@users.noreply.github.com"));
    }

    #[test]
    fn keys_from_the_lookup() {
        let mut w = wizard();
        let acc = w.account_edited("@octo").expect("a lookup");
        let found = git::Found { keys: 2, key_lines: "ssh-ed25519 A\nssh-ed25519 B\n".into(), ..Default::default() };
        assert!(w.git_answer(acc, git::Lookup::Found(found)));
        let key = |w: &Wizard| w.preset_vars().into_iter().find(|(k, _)| *k == "PRESET_USER_KEY").map(|(_, v)| v);
        // Without the file: the URL. With it: the file.
        assert_eq!(key(&w).as_deref(), Some("https://github.com/octo.keys"));
        w.keys_file = true;
        assert_eq!(key(&w), Some(format!("file://{KEYS_FILE}")));
        // Keys off: no key at all.
        w.form.import_keys = false;
        assert_eq!(key(&w), None);
    }

    #[test]
    fn push_option() {
        let mut w = wizard();
        // Off by default: the sign-in asks only for signing.
        assert!(!w.form.gh_push);
        assert_eq!(github::scopes(false), "write:ssh_signing_key user:email");
        assert!(github::scopes(true).contains("write:public_key") && github::scopes(true).contains("write:ssh_signing_key"));
        // A change ends a sign-in: its scopes were for the other mode.
        w.signin = SignIn::Failed("x".into());
        w.set_gh_push(true);
        assert!(w.form.gh_push && w.signin == SignIn::Idle);
        // A restart keeps the choice.
        let resume = read_vars_text(&w.resume_text(PAGE_ACCOUNT));
        let (tx, _rx) = std::sync::mpsc::channel();
        assert!(Wizard::new(&BTreeMap::new(), &resume, tx, true).form.gh_push);
    }

    #[test]
    fn push_change_restarts_signin() {
        let mut w = wizard();
        let acc = w.account_edited("@octo").expect("a lookup");
        assert!(w.git_answer(acc, git::Lookup::Found(git::Found::default())));
        w.form.password = "x".into();
        w.form.password2 = "x".into();
        let dev = github::DeviceCode { device_code: "d".into(), user_code: "AB-12".into(), uri: "u".into(), interval: 5, expires_in: 900 };
        let signed = github::SignedIn { token: "t".into(), login: "octo".into(), name: None, email: "e".into() };
        let (id, _) = w.signin_start().unwrap();
        w.signin_code(id, Ok(dev));
        w.signin_done(id, Ok(signed));
        assert!(w.signed_in().is_some() && w.check().is_ok());
        // Push after the sign-in: a new sign-in starts, and apply waits for it.
        let (id2, _) = w.set_gh_push(true).expect("a new sign-in");
        assert!(id2 > id && w.signin == SignIn::Starting && w.signed_in().is_none());
        assert!(w.check().is_err());
        // Cancel: apply continues without GitHub.
        w.signin_stop();
        assert!(w.check().is_ok());
        // Without a sign-in, a change starts nothing.
        assert!(w.set_gh_push(false).is_none() && w.signin == SignIn::Idle);
    }

    #[test]
    fn root_ssh_option() {
        let mut w = wizard();
        w.account_edited("ana");
        w.form.password = "x".into();
        w.form.password2 = "x".into();
        // On by default.
        assert!(w.form.root_ssh_key_only);
        assert!(w.preset_vars().contains(&(ROOT_SSH_VAR, "yes".into())));
        // Off: no value, root keeps password login.
        w.form.root_ssh_key_only = false;
        assert!(!w.preset_vars().iter().any(|(k, _)| *k == ROOT_SSH_VAR));
        // Off: the value of the image goes too.
        let path = "/tmp/frg-root-ssh-test";
        std::fs::write(path, "PRESET_DISABLE_ROOT_SSH_PASSWORD=yes\nKEEP=1\n").unwrap();
        w.form.root_ssh_key_only = false;
        write_preset(path, &w.preset_vars()).unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        assert!(!text.contains(ROOT_SSH_VAR) && text.contains("KEEP=1"));
        // The image preset "no" turns it off at the start, and a restart keeps the choice.
        let (tx, _rx) = std::sync::mpsc::channel();
        let preset = BTreeMap::from([(ROOT_SSH_VAR.to_string(), "no".to_string())]);
        assert!(!Wizard::new(&preset, &BTreeMap::new(), tx.clone(), true).form.root_ssh_key_only);
        w.form.root_ssh_key_only = true;
        let resume = read_vars_text(&w.resume_text(PAGE_ACCOUNT));
        assert!(Wizard::new(&preset, &resume, tx, true).form.root_ssh_key_only);
        let _ = std::fs::remove_file(path);
    }

    fn read_vars_text(text: &str) -> BTreeMap<String, String> {
        text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn git_account_fills_and_drops() {
        let mut w = wizard();
        let acc = w.account_edited("@octo").expect("a lookup");
        assert!(w.git.checking && !w.can_apply);
        let found = git::Found { name: Some("Octo Cat".into()), keys: 2, dotfiles: true, avatar: None, ..Default::default() };
        assert!(w.git_answer(acc.clone(), git::Lookup::Found(found)));
        assert_eq!((w.form.username.as_str(), w.form.realname.as_str()), ("octo", "Octo Cat"));
        assert!(w.can_apply && w.git.filled == 1);
        w.form.import_dotfiles = false;
        let vars = w.preset_vars();
        assert!(vars.iter().any(|(k, _)| *k == "PRESET_USER_KEY"));
        assert!(!vars.iter().any(|(k, _)| *k == "PRESET_DOTFILES_URL"));
        // Back to a local name: the filled fields follow it again.
        assert!(w.account_edited("local").is_none());
        assert_eq!((w.form.username.as_str(), w.form.realname.as_str()), ("local", ""));
        // The same account again: from the cache, with the earlier choices.
        assert!(w.account_edited("@octo").is_none());
        assert!(!w.form.import_dotfiles && w.git.filled == 2);
    }

    #[test]
    fn rejected_preset_desktop_drops_its_tier() {
        // Installed GNOME mid: not the desktop of the build host.
        let base = || {
            let mut w = wizard();
            (w.desk_now, w.tier_now, w.tier) = ("gnome".into(), "mid".into(), "mid".into());
            w.desk.value = "gnome".into();
            w
        };
        let mut w = base();
        w.desk.value = "xfce".into();
        w.tier = "full".into();
        w.set_desktops(vec![("cinnamon".into(), "Cinnamon".into(), String::new())]);
        assert_eq!((w.desk.value.as_str(), w.tier.as_str()), ("gnome", "mid"));
        assert!(w.desktop_choice().is_none());
        // A tier-only change stays.
        let mut w = base();
        w.tier = "full".into();
        w.set_desktops(vec![("xfce".into(), "XFCE".into(), String::new())]);
        assert_eq!(w.desktop_choice(), Some(("gnome".into(), "full".into())));
    }

    #[test]
    fn git_needs_network() {
        let mut w = wizard();
        w.ip.clear();
        assert!(w.account_edited("@octo").is_none());
        assert!(w.git.warn && !w.can_apply);
        assert!(w.set_ip("10.0.0.2".into()));
    }

    #[test]
    fn resume_keeps_answers() {
        let mut w = wizard();
        let acc = w.account_edited("@octo").unwrap();
        w.git_answer(acc, git::Lookup::Found(git::Found { name: Some("Octo".into()), keys: 1, dotfiles: false, avatar: None, ..Default::default() }));
        w.username_edited("cat");
        w.online = true;
        w.kernel = "edge".into();
        let resume: BTreeMap<String, String> =
            w.resume_text(PAGE_ACCOUNT).lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
        let (tx, _rx) = std::sync::mpsc::channel();
        let r = Wizard::new(&BTreeMap::new(), &resume, tx, true);
        assert_eq!(r.form.username, "cat");
        assert!(!r.username_auto && r.git_result.is_some() && r.git.found);
        assert_eq!(r.git.keys, 1);
        // The kernel choice and the network check stay.
        assert!(r.online);
        assert_eq!(r.kernel, "edge");
    }
}
