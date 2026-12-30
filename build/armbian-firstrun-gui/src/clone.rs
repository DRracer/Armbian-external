//! Copy this system to another drive, after the setup: `armbian-install clone`
//! (armbian-config). The copy is the boot media as it is, up to the end of its last
//! partition, so it must still be small: the build defers the root filesystem resize
//! (/root/.defer_rootfs_resize) until the wizard decides.
//!
//! The first supported systems are UEFI ones: the copy holds the EFI partition with the
//! fallback boot loader, so the firmware starts it without a boot entry.
//!
//! A live ISO cannot be copied: its media is not an installed system. There the wizard
//! installs: `armbian-install --target` makes new partitions and copies the files.
//!
//! On UEFI, a drive with Windows also gets an install next to Windows:
//! `armbian-install --boot uefi-dualboot`. `armbian-install --api options` tells the
//! sizes, and why Windows cannot get smaller.

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::i18n::{fill, tr};

/// A copy runs. A stop signal must not end the wizard before the copy ends.
pub static COPYING: AtomicBool = AtomicBool::new(false);
/// A stop signal came during the copy: the wizard ends after it.
pub static STOPPED: AtomicBool = AtomicBool::new(false);
/// The touch of the security key that the copy waits for: one of the TOUCH_ values.
pub static TOUCH: AtomicU8 = AtomicU8::new(TOUCH_NONE);
pub const TOUCH_NONE: u8 = 0;
pub const TOUCH_LOGIN: u8 = 1;
pub const TOUCH_CREATE: u8 = 2;
pub const TOUCH_CONFIRM: u8 = 3;

/// The text for the touch that the copy waits for. `login`: the install registers
/// the key for login first, one touch more. None: no touch.
pub fn touch_text(login: bool) -> Option<String> {
    let total = if login { 3 } else { 2 };
    let (n, text) = match TOUCH.load(Ordering::SeqCst) {
        TOUCH_LOGIN => (1, tr("Touch the security key ({} of {}). This touch registers the key for login.")),
        TOUCH_CREATE => (total - 1, tr("Touch the security key ({} of {}). This touch makes the disk key.")),
        TOUCH_CONFIRM => (total, tr("Touch the security key again ({} of {}). This touch confirms the disk key.")),
        _ => return None,
    };
    Some(fill(&text, &[&n.to_string(), &total.to_string()]))
}

/// A "touch <step>" line of armbian-install --progress.
fn parse_touch(line: &str) -> Option<u8> {
    match line.trim().strip_prefix("touch ")? {
        "create" => Some(TOUCH_CREATE),
        "confirm" => Some(TOUCH_CONFIRM),
        "done" => Some(TOUCH_NONE),
        _ => None,
    }
}

/// Written by the build (armbian-firstrun-gui extension). Removed when the resize may run.
pub const DEFER_FLAG: &str = "/root/.defer_rootfs_resize";
/// armbian-firstlogin keeps the resize deferred with this preset.
pub const DEFER_VAR: &str = "PRESET_DEFER_ROOTFS_RESIZE";
const INSTALL: &str = "armbian-install";
/// armbian-install writes the recovery key of a security key install here.
const RECOVERY: &str = "/run/armbian-firstrun-gui.recovery";

/// A FIDO2 security key is plugged in: a hidraw node with the FIDO usage page 0xF1D0.
pub fn key_present() -> bool {
    let Ok(dir) = std::fs::read_dir("/sys/class/hidraw") else { return false };
    dir.flatten().any(|e| std::fs::read(e.path().join("device/report_descriptor")).is_ok_and(|d| d.windows(3).any(|w| w == [0x06, 0xd0, 0xf1])))
}

/// The recovery key of the last install and the LUKS UUID, once: the file goes away.
pub fn take_recovery() -> Option<(String, String)> {
    let text = std::fs::read_to_string(RECOVERY).ok()?;
    let _ = std::fs::remove_file(RECOVERY);
    parse_recovery(&text)
}

/// armbian-install writes the recovery key on line 1, the LUKS UUID on line 2.
fn parse_recovery(text: &str) -> Option<(String, String)> {
    let mut l = text.lines().map(str::trim);
    let key = l.next().filter(|k| !k.is_empty())?.to_string();
    Some((key, l.next().unwrap_or("").to_string()))
}

/// The USB stick partitions for a recovery key file: (label, device). The label shows
/// the name of the stick and its size.
pub fn recovery_sticks() -> Vec<(String, String)> {
    output(&["--api", "recovery-usb-list"]).map(|t| parse_sticks(&t)).unwrap_or_default()
}

fn parse_sticks(tsv: &str) -> Vec<(String, String)> {
    tsv.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let dev = f.first().filter(|d| d.starts_with("/dev/"))?;
            let size = f.get(2).and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
            let name = f.get(1).map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or("USB");
            Some((format!("{name} · {} · {dev}", size_text(size)), dev.to_string()))
        })
        .collect()
}

/// Write a recovery key file to the USB stick partition `dev`. Ok: the file name.
pub fn write_recovery_stick(key: &str, uuid: &str, dev: &str) -> Result<String, String> {
    let o = Command::new(INSTALL)
        .args(["--api", "recovery-usb", "--luks", &format!("UUID={uuid}"), "--usb", dev])
        .env("CRYPTROOT_RECOVERY_KEY", key)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{INSTALL}: {e}"))?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

/// The security key logs `user` in (armbian-security-key enroll-login). A live ISO copies
/// the result to the installed system. Waits for a touch.
fn enroll_login(user: &str) -> Result<(), String> {
    let o = Command::new("armbian-security-key")
        .args(["enroll-login", user])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("armbian-security-key: {e}"))?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// "/dev/nvme0n1"
    pub dev: String,
    /// "Samsung SSD 980 · 500 GB · /dev/nvme0n1"
    pub label: String,
    /// The full model and the size, for the check before the copy: the label shows the
    /// maker only, and two drives of one maker and size have the same label.
    pub model: String,
    pub kind: Kind,
    /// An install: the choices of the Advanced section. None: a raw copy, or no
    /// `--api options`.
    pub adv: Option<Advanced>,
    /// The copy starts only with u-boot in the SPI flash: `clone --spi` writes it.
    pub spi: bool,
}

/// What an install can choose, from `armbian-install --api options`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Advanced {
    /// "ext4", "btrfs", "f2fs": the ones that the running kernel can mount.
    pub fs: Vec<String>,
    /// The boot mode can have an encrypted root.
    pub crypt: bool,
    /// A security key can unlock the encrypted root (`--security-key`).
    pub key: bool,
}

/// The Advanced choices for boot mode `mode` ("uefi-dualboot", "uefi").
pub fn parse_advanced(json: &str, mode: &str) -> Option<Advanced> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let m = v["modes"].as_array()?.iter().find(|m| m["id"] == mode)?;
    let fs: Vec<String> = v["fs"].as_array()?.iter().filter_map(|f| f.as_str().map(String::from)).collect();
    let crypt = m["crypt"].as_bool().unwrap_or(false);
    (!fs.is_empty()).then(|| Advanced { fs, crypt, key: crypt && v["security_key"].as_bool().unwrap_or(false) })
}

/// The choices of the user for one run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    /// GiB for Armbian next to Windows.
    pub size: u32,
    /// The file system of the root. Empty: ext4.
    pub fs: String,
    /// Next to Windows: the partitions of the Linux install to replace, "/dev/sda5,/dev/sda6".
    /// Empty: a new partition of `size` GiB.
    pub replace: String,
    /// An encrypted root.
    pub encrypt: bool,
    /// The passphrase of the encrypted root. Empty: a key file in the initramfs
    /// unlocks it at each start (`--autounlock`).
    pub passphrase: String,
    /// A security key unlocks the encrypted root. The install prints a recovery key.
    pub security_key: bool,
    /// This user also logs in with the security key. Empty: no.
    pub login_user: String,
    /// Next to Windows: the user agreed that Windows gets smaller.
    pub shrink_ok: bool,
}

/// Next to Windows, a new partition: the free space now (`fresh`) must still hold the size.
/// Else Windows gets smaller: only with the consent, and not by more than the page (`seen`) showed.
/// Without `after_windows_mib` that cannot be checked: stop.
fn shrink_unconfirmed(c: &Choice, seen: &Dual, fresh: Option<&Dual>) -> bool {
    let need = u64::from(c.size) * 1024;
    c.replace.is_empty()
        && fresh.is_none_or(|d| need > d.free_mib && (!c.shrink_ok || !d.after_known || d.after_mib < seen.after_mib))
}

/// What the wizard does on a drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The copy, or on a live ISO the install. All data on the drive is lost.
    Copy,
    /// An install next to Windows. Windows and its files stay.
    Dual(Dual),
}

/// The space for an install next to Windows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dual {
    /// GiB for Armbian: the smallest and the largest size.
    pub min: u32,
    pub max: u32,
    /// MiB free now. A larger size makes Windows smaller.
    pub free_mib: u64,
    /// MiB free right after Windows: a shrink adds to it. Windows gets smaller by the
    /// size minus this. An older armbian-install does not tell: then `free_mib`.
    pub after_mib: u64,
    /// armbian-install told `after_mib`. Else a shrink cannot be checked: the install stops.
    pub after_known: bool,
    /// Why Windows cannot get smaller. Empty: it can.
    pub blocker: String,
    /// Linux installs on the drive that Armbian can replace. Windows does not change then.
    pub replace: Vec<Old>,
}

/// A Linux install that Armbian can replace: adjacent partitions, as `/boot` and root.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Old {
    /// "/dev/nvme0n1p5", "/dev/nvme0n1p6"
    pub parts: Vec<String>,
    /// Bytes of all its partitions.
    pub size: u64,
    /// "ext4", "btrfs": the file systems on them.
    pub fs: Vec<String>,
}

impl Old {
    /// For the page: "/dev/nvme0n1p5, /dev/nvme0n1p6 · 64.0 GB · ext4, encrypted".
    pub fn label(&self) -> String {
        let mut l = format!("{} · {}", self.parts.join(", "), size_text(self.size));
        if !self.fs.is_empty() {
            // blkid names: crypto_LUKS is an encrypted partition.
            let fs: Vec<String> = self.fs.iter().map(|f| if f == "crypto_LUKS" { crate::i18n::tr("encrypted") } else { f.clone() }).collect();
            l += &format!(" · {}", fs.join(", "));
        }
        l
    }

    /// Whole GiB, as the size of the install.
    pub fn gib(&self) -> u32 {
        u32::try_from(self.size / (1 << 30)).unwrap_or(u32::MAX)
    }
}

impl Dual {
    /// The first size that the page shows.
    pub fn start(&self) -> u32 {
        32.clamp(self.min, self.max.max(self.min))
    }
}

/// The install next to Windows from `armbian-install --api options --target X`.
/// None: no Windows, or not enough space and no reason to tell.
/// BitLocker: no install, only the reason.
pub fn parse_dual(json: &str) -> Option<Dual> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if !v["error"].as_str().unwrap_or("").is_empty() {
        return None;
    }
    if !v["modes"].as_array()?.iter().any(|m| m["id"] == "uefi-dualboot") {
        if v["bitlocker"] != true {
            return None;
        }
        let blocker = crate::i18n::tr("Windows uses BitLocker. Armbian cannot make it smaller. In Windows, run manage-bde -off C:, wait until it is decrypted, then start again.");
        return Some(Dual { min: 1, max: 0, blocker, ..Dual::default() });
    }
    let d = &v["dualboot"];
    let min = u32::try_from(d["min_new_mib"].as_u64()?.div_ceil(1024)).ok()?;
    let max = u32::try_from(d["max_new_mib"].as_u64()? / 1024).ok()?;
    let blocker = d["blocker"].as_str().unwrap_or("").trim().to_string();
    let strings = |v: &serde_json::Value| -> Vec<String> {
        v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
    };
    let replace: Vec<Old> = d["replace"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| Some(Old { parts: strings(&g["parts"]), size: g["size"].as_u64()?, fs: strings(&g["fs"]) }))
                .filter(|o| !o.parts.is_empty())
                .collect()
        })
        .unwrap_or_default();
    // Too little space for Armbian, no Linux to replace, and nothing that the user can change.
    if max < min && blocker.is_empty() && replace.is_empty() {
        return None;
    }
    let free_mib = d["free_mib"].as_u64().unwrap_or(0);
    let after = d["after_windows_mib"].as_u64();
    let (after_mib, after_known) = (after.unwrap_or(free_mib), after.is_some());
    Some(Dual { min, max, free_mib, after_mib, after_known, blocker, replace })
}

/// The maker from a drive model: "SAMSUNG MZVLQ128HBHQ-00000" gives "Samsung",
/// "Samsung SSD 980" gives "Samsung". The model number tells people nothing. None: the
/// model has no maker word ("CT1000P3SSD8", "-"); the page shows the kind of drive.
fn brand(model: &str) -> Option<String> {
    let first = model.split([' ', '_']).next()?.trim();
    if first.len() < 2 || !first.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    // "SAMSUNG", "KINGSTON": capital first letter only. Short names stay: "WDC", "HP".
    if first.len() > 3 && first.chars().all(|c| c.is_ascii_uppercase()) {
        let lower = first.to_ascii_lowercase();
        return Some(lower[..1].to_ascii_uppercase() + &lower[1..]);
    }
    Some(first.to_string())
}

/// A size for people: GB with one decimal under 100.
pub fn size_text(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb < 100.0 {
        format!("{:.1} GB", gb)
    } else {
        format!("{:.0} GB", gb)
    }
}

/// The choices from `armbian-install --api detect` (TSV: name role size sector bus rota
/// model). A copy needs a drive with `need` bytes; 0: no copy. `options` gives the answer
/// of `--api options` for a drive; with Windows on it, the install next to Windows comes
/// first. USB drives count too: a board can boot from one USB drive and install to another.
/// armbian-install leaves out the boot media. `clone_boot` gives `--api clone-boot` for a
/// drive: "no" drops the copy (the board does not start from it), "spi" needs the SPI
/// write. No answer (an older armbian-install): the copy as before.
pub fn parse_targets(
    detect: &str,
    need: u64,
    options: impl Fn(&str) -> Option<String>,
    clone_boot: impl Fn(&str) -> Option<String>,
) -> Vec<Target> {
    let mut out = Vec::new();
    for l in detect.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 7 {
            continue;
        }
        let Ok(size) = f[2].parse::<u64>() else { continue };
        let dev = format!("/dev/{}", f[0]);
        let model = f[6].trim();
        let kind = match f[1] {
            "nvme" => "NVMe",
            "mmc" => "eMMC",
            "sata" => "SATA",
            "ufs" => "UFS",
            "usb" => "USB",
            _ => "disk",
        };
        let name = brand(model).unwrap_or_else(|| kind.to_string());
        let label = format!("{name} · {} · {dev}", size_text(size));
        let model = format!("{model} {size}");
        let json = options(&dev);
        if let Some(d) = json.as_deref().and_then(parse_dual) {
            let adv = json.as_deref().and_then(|j| parse_advanced(j, "uefi-dualboot"));
            out.push(Target { dev: dev.clone(), label: label.clone(), model: model.clone(), kind: Kind::Dual(d), adv, spi: false });
        }
        if need > 0 && size >= need {
            // The Advanced choices of an install (UEFI only). On an installed system the
            // copy stays the default; a file system or encryption makes it an install.
            let adv = json.as_deref().and_then(|j| parse_advanced(j, "uefi"));
            let boot = clone_boot(&dev);
            let spi = match boot.as_deref().map(str::trim) {
                Some("no") => continue,
                Some("spi") => true,
                _ => false,
            };
            out.push(Target { dev, label, model, kind: Kind::Copy, adv, spi });
        }
    }
    out
}

/// The longest wait for an armbian-install question. A command that hangs, such as a
/// download without a timeout, must not stop the wizard.
const QUERY_LIMIT: Duration = Duration::from_secs(120);

/// An armbian-install question ran past QUERY_LIMIT.
#[derive(Debug, PartialEq)]
struct TimedOut;

/// The answer of armbian-install. None: an error or a timeout.
fn output(args: &[&str]) -> Option<String> {
    query(args).ok().flatten()
}

/// The answer of armbian-install. Ok(None): an error, for example an older armbian-install
/// without this question.
fn query(args: &[&str]) -> Result<Option<String>, TimedOut> {
    limited(Command::new(INSTALL).args(args), QUERY_LIMIT)
}

/// The output of `cmd` if it ends with success. Both the output and the exit must come
/// before `limit`. Else kill its process group: a child that holds the output pipe also
/// stops.
fn limited(cmd: &mut Command, limit: Duration) -> Result<Option<String>, TimedOut> {
    let deadline = Instant::now() + limit;
    let Ok(mut child) = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0).spawn() else {
        return Ok(None);
    };
    let Some(mut out) = child.stdout.take() else { return Ok(None) };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = out.read_to_end(&mut text);
        let _ = tx.send(text);
    });
    let stop = |child: &mut std::process::Child| {
        unsafe { nix::libc::kill(-(child.id() as i32), nix::libc::SIGKILL) };
        let _ = child.wait();
        Err(TimedOut)
    };
    let Ok(text) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) else {
        return stop(&mut child);
    };
    // The command can close its output and still run.
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.success().then(|| String::from_utf8_lossy(&text).into_owned())),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => return stop(&mut child),
            Err(_) => return Ok(None),
        }
    }
}

fn scan() -> Vec<Target> {
    if !Path::new(DEFER_FLAG).exists() {
        return vec![];
    }
    let need = if live() {
        live_size()
    } else if clone_supported() {
        // An armbian-install without the clone mode answers with an error: no copy.
        output(&["--api", "clone-size"]).and_then(|s| s.trim().parse::<u64>().ok())
    } else {
        None
    };
    // Windows needs UEFI. An armbian-install without --api options answers with an error:
    // no install next to Windows.
    let dual = efi();
    if need.is_none() && !dual {
        return vec![];
    }
    let options = |dev: &str| if dual { output(&["--api", "options", "--target", dev]) } else { None };
    // A live ISO installs: no clone to check.
    let live = live();
    // No answer in time: drop the copy, the board may not start from it.
    let clone_boot = |dev: &str| {
        if live {
            None
        } else {
            query(&["--api", "clone-boot", "--target", dev]).unwrap_or_else(|TimedOut| Some("no".to_string()))
        }
    };
    output(&["--api", "detect"]).map(|d| parse_targets(&d, need.unwrap_or(0), options, clone_boot)).unwrap_or_default()
}

fn efi() -> bool {
    Path::new("/sys/firmware/efi").exists()
}

/// The build sets INSTALL_CLONE_SUPPORTED per family in /etc/armbian-release.
/// The first-login preset overrides it. Older images do not have it: there the
/// copy is offered on UEFI.
fn clone_supported() -> bool {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    supported(&read(crate::wizard::PRESET), &read("/etc/armbian-release"), efi())
}

fn supported(preset: &str, release: &str, efi: bool) -> bool {
    const KEY: &str = "INSTALL_CLONE_SUPPORTED";
    match release_value(preset, KEY).or_else(|| release_value(release, KEY)) {
        Some(v) => v == "yes",
        None => efi,
    }
}

/// The value of KEY in a KEY=value file, without quotes.
fn release_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))
        .last()
        .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\''))
}

/// A live ISO: `/` is an overlay over the squashfs of the boot media.
pub fn live() -> bool {
    static LIVE: OnceLock<bool> = OnceLock::new();
    *LIVE.get_or_init(|| {
        let fs = Command::new("findmnt").args(["-no", "FSTYPE", "/"]).output().ok();
        let fs = fs.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        fs == "overlay" && Path::new("/run/live/medium").exists()
    })
}

/// The smallest install target on a live ISO: the files, a quarter more, and 2 GB for
/// the boot partitions. `du -x /` counts 0 there: the files of the overlay have the
/// device of the root image below it. So count the root image, which live-boot mounts
/// under /run/live/rootfs, and the files of the live session in the writable overlay.
fn live_size() -> Option<u64> {
    let mut dirs: Vec<_> = std::fs::read_dir(LIVE_ROOTFS).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    if dirs.is_empty() {
        return None;
    }
    if Path::new(LIVE_OVERLAY).is_dir() {
        dirs.push(LIVE_OVERLAY.into());
    }
    let o = Command::new("du").arg("-sxbc").args(&dirs).stderr(Stdio::null()).output().ok()?;
    install_size(&String::from_utf8_lossy(&o.stdout))
}

const LIVE_ROOTFS: &str = "/run/live/rootfs";
const LIVE_OVERLAY: &str = "/run/live/overlay";

/// The size from `du` output: the last line, the total of `du -c`.
fn install_size(du: &str) -> Option<u64> {
    let used: u64 = du.lines().last()?.split_whitespace().next()?.parse().ok()?;
    (used > 0).then(|| used + used / 4 + 2_000_000_000)
}

/// The drive list. The scan can take minutes on a slow or busy board, so it has its own
/// lock: get() never waits for it.
struct Drives {
    scan: Mutex<()>,
    list: Mutex<Option<&'static [Target]>>,
}

impl Drives {
    const fn new() -> Self {
        Drives { scan: Mutex::new(()), list: Mutex::new(None) }
    }

    fn get(&self) -> Option<&'static [Target]> {
        *self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set(&self, list: Vec<Target>) -> &'static [Target] {
        let list: &'static [Target] = Vec::leak(list);
        *self.list.lock().unwrap_or_else(|e| e.into_inner()) = Some(list);
        list
    }

    /// The list. The first caller scans, the others wait for its answer.
    fn wait(&self, scan: impl FnOnce() -> Vec<Target>) -> &'static [Target] {
        let _one = self.scan.lock().unwrap_or_else(|e| e.into_inner());
        self.get().unwrap_or_else(|| self.set(scan()))
    }
}

/// retry() scans again: an install changes the drives.
static TARGETS: Drives = Drives::new();

/// Find the drives in the background, at the start: the answer is ready at the end.
pub fn probe() {
    std::thread::spawn(wait_targets);
}

/// targets(), after the scan. It can wait for minutes: never on the thread that draws. The
/// setup calls it first, so targets() has the answer after the setup.
pub fn wait_targets() -> &'static [Target] {
    TARGETS.wait(scan)
}

/// The drives that the wizard offers. Empty: no copy, the wizard ends as before. Also empty
/// before the end of the scan: it never waits.
pub fn targets() -> &'static [Target] {
    TARGETS.get().unwrap_or(&[])
}

/// The copies only, for the text wizard: it has no page for an install next to Windows.
/// A copy with the SPI write asks a second confirmation there, as in the GUI.
pub fn copies() -> Vec<&'static Target> {
    targets().iter().filter(|t| t.kind == Kind::Copy).collect()
}

/// The disk of the running system, for people: "/dev/sda · 16.0 GB".
pub fn source_label() -> String {
    let out = |cmd: &str, args: &[&str]| {
        Command::new(cmd).args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
    };
    let part = out("findmnt", &["-no", "SOURCE", "--nofsroot", "/"]);
    // The first disk up the tree: also through LUKS and LVM, as armbian-install does.
    let tree = out("lsblk", &["-nrso", "NAME,TYPE", &part]);
    let disk = disk_of(&tree);
    if disk.is_empty() {
        return String::new();
    }
    let size = out("lsblk", &["-bndo", "SIZE", &format!("/dev/{disk}")]).parse::<u64>().map(size_text).unwrap_or_default();
    if size.is_empty() {
        format!("/dev/{disk}")
    } else {
        format!("/dev/{disk} · {size}")
    }
}

/// The disk in `lsblk -nrso NAME,TYPE` output: the device and its parents.
fn disk_of(tree: &str) -> String {
    tree.lines().find_map(|l| l.strip_suffix(" disk")).unwrap_or("").to_string()
}

/// Copy or install to `t` with the choices `c`. `progress`: 0 to 1.
/// Ok: the seconds of the copy. Err: the end of the output of armbian-install.
pub fn run(t: &Target, c: &Choice, mut progress: impl FnMut(f32)) -> Result<u64, String> {
    COPYING.store(true, Ordering::SeqCst);
    let start = std::time::Instant::now();
    let r = copy(t, c, &mut progress);
    COPYING.store(false, Ordering::SeqCst);
    r.map(|()| start.elapsed().as_secs())
}

/// The drive at `dev` must still be the listed one: a USB drive can change
/// after the scan. The same device, full model and size.
fn still_listed(dev: &str, listed: &[Target], fresh: &[Target]) -> bool {
    let Some(t) = listed.iter().find(|t| t.dev == dev) else { return false };
    fresh.iter().any(|f| f.dev == dev && f.model == t.model)
}

/// The file system of an install from a live ISO without a choice: the first one that
/// armbian-install offers for the drive, its default. ext4 when it did not tell.
pub fn default_fs(t: &Target) -> &str {
    t.adv.as_ref().and_then(|a| a.fs.first()).map(String::as_str).unwrap_or("ext4")
}

/// The arguments of armbian-install.
/// The run makes new partitions and copies the files. False: the raw copy (clone).
/// On an installed system the copy is the default; an offered file system or encryption
/// in Advanced makes an install.
pub fn installs(t: &Target, c: &Choice, live: bool) -> bool {
    match &t.kind {
        Kind::Dual(_) => true,
        Kind::Copy => live || t.adv.as_ref().is_some_and(|a| a.fs.contains(&c.fs) || (c.encrypt && a.crypt)),
    }
}

/// The arguments of armbian-install. The passphrase goes in the environment, not here.
fn install_args(t: &Target, c: &Choice, live: bool, efi: bool) -> Vec<String> {
    let dev = t.dev.as_str();
    let size = c.size.to_string();
    // Only a file system that armbian-install offered for this drive.
    let chosen = match &t.adv {
        Some(a) if a.fs.contains(&c.fs) => Some(c.fs.as_str()),
        _ => None,
    };
    let fs = chosen.unwrap_or("ext4");
    let boot = if efi { "uefi" } else { "bios" };
    let mut a: Vec<&str> = match &t.kind {
        Kind::Dual(_) if !c.replace.is_empty() => vec!["--target", dev, "--boot", "uefi-dualboot", "--fs", fs, "--replace", &c.replace, "--progress"],
        Kind::Dual(_) => vec!["--target", dev, "--boot", "uefi-dualboot", "--fs", fs, "--size", &size, "--progress"],
        // A live ISO: armbian-install picks the file system. btrfs clones the ISO image.
        Kind::Copy if live => match chosen {
            Some(fs) => vec!["--target", dev, "--boot", boot, "--fs", fs, "--progress"],
            None => vec!["--target", dev, "--boot", boot, "--progress"],
        },
        Kind::Copy if installs(t, c, live) => vec!["--target", dev, "--boot", "uefi", "--fs", fs, "--progress"],
        Kind::Copy => {
            let mut a = vec!["clone", "--target", dev, "--progress"];
            if t.spi {
                a.push("--spi");
            }
            a.push("--yes");
            return a.into_iter().map(String::from).collect();
        }
    };
    if c.encrypt && t.adv.as_ref().is_some_and(|a| a.crypt) {
        a.push("--encrypt");
        if c.passphrase.is_empty() {
            a.push("--autounlock");
        }
        if c.security_key && t.adv.as_ref().is_some_and(|a| a.key) {
            a.extend(["--security-key", "--recovery-key-file", RECOVERY]);
        }
    }
    a.push("--yes");
    a.into_iter().map(String::from).collect()
}

/// A user whose login key a failed attempt left: no install until the key is gone.
static LEFT_KEY: Mutex<Option<String>> = Mutex::new(None);

fn copy(t: &Target, c: &Choice, progress: &mut impl FnMut(f32)) -> Result<(), String> {
    let dev = t.dev.as_str();
    // The copy takes the login keys to the installed system: a key left by a failed
    // attempt must go first.
    let left = LEFT_KEY.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(user) = left {
        remove_login(&user).map_err(|e| format!("The security key still logs {user} in: {e}. Remove it with armbian-security-key remove-login {user}, then start again."))?;
    }
    // Scan again just before the change of the drive.
    if !still_listed(dev, targets(), &scan()) {
        return Err(format!("{dev} is not the listed drive any more. Check the drives, then start the copy again."));
    }
    if let Kind::Dual(seen) = &t.kind {
        let fresh = output(&["--api", "options", "--target", dev]).as_deref().and_then(parse_dual);
        if shrink_unconfirmed(c, seen, fresh.as_ref()) {
            return Err(format!("The free space on {dev} changed: Windows would get smaller. Check the size, then start again."));
        }
    }
    // An install copies the files: the installed system must not keep the resize deferred.
    // A failure gives it back: the wizard offers the drives only with it.
    // The login key first: the copy takes it to the installed system.
    if !c.login_user.is_empty() {
        TOUCH.store(TOUCH_LOGIN, Ordering::SeqCst);
        progress(-1.0);
        let r = enroll_login(&c.login_user);
        TOUCH.store(TOUCH_NONE, Ordering::SeqCst);
        progress(-1.0);
        if let Err(e) = r {
            // The helper can fail after it saved the key: the PAM setup comes last. The user is
            // new and had no key before, so all its keys go.
            let undo = remove_login(&c.login_user);
            let e = format!("The security key was not registered for {}: {e}", c.login_user);
            return Err(match undo {
                Ok(()) => e,
                Err(u) => format!("{e}\nThe key may still log in: {u}"),
            });
        }
    }
    let removed = installs(t, c, live()) && std::fs::remove_file(DEFER_FLAG).is_ok();
    let r = start(t, c, progress);
    if r.is_err() && removed {
        let _ = std::fs::File::create(DEFER_FLAG);
    }
    // A failed install: the login key goes too. A retry without it must not copy it.
    if r.is_err() && !c.login_user.is_empty() {
        let _ = remove_login(&c.login_user);
    }
    r
}

/// Remove all login keys of `user`. A failure blocks the next install.
fn remove_login(user: &str) -> Result<(), String> {
    let r = Command::new("armbian-security-key")
        .args(["remove-login", user])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())
        .and_then(|o| if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) });
    *LEFT_KEY.lock().unwrap_or_else(|e| e.into_inner()) = r.is_err().then(|| user.to_string());
    r
}

/// Run armbian-install for `t` and report its percentages.
fn start(t: &Target, c: &Choice, progress: &mut impl FnMut(f32)) -> Result<(), String> {
    let _ = std::fs::remove_file(RECOVERY);
    let mut cmd = Command::new(INSTALL);
    cmd.args(install_args(t, c, live(), efi()));
    // armbian-install reads the passphrase from CRYPTROOT_PASSPHRASE: no file, no command line.
    if c.encrypt && !c.passphrase.is_empty() {
        cmd.env("CRYPTROOT_PASSPHRASE", &c.passphrase);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // A stop of the wizard service signals all its processes. The copy ignores SIGTERM
    // and SIGHUP: the wizard waits for its end. A half-written drive does not start.
    // SAFETY: signal() is async-signal-safe.
    unsafe {
        cmd.pre_exec(|| {
            nix::libc::signal(nix::libc::SIGTERM, nix::libc::SIG_IGN);
            nix::libc::signal(nix::libc::SIGHUP, nix::libc::SIG_IGN);
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|e| format!("{INSTALL}: {e}"))?;
    let mut err = child.stderr.take();
    let errors = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    if let Some(out) = child.stdout.take() {
        // The last percentage: a touch line shows again with it.
        let mut last = -1.0;
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Ok(p) = line.trim().parse::<f32>() {
                last = (p / 100.0).clamp(0.0, 1.0);
                progress(last);
            } else if let Some(t) = parse_touch(&line) {
                TOUCH.store(t, Ordering::SeqCst);
                progress(last);
            }
        }
    }
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    TOUCH.store(TOUCH_NONE, Ordering::SeqCst);
    let text = errors.join().unwrap_or_default();
    if ok {
        Ok(())
    } else {
        let tail: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        Err(tail[tail.len().saturating_sub(6)..].join("\n"))
    }
}

/// Install again after an install without its recovery key: the drive scan needs the flag
/// that the install removed. The list shows the drives as they are now. It scans: not on the
/// thread that draws.
pub fn retry() {
    let _ = std::fs::File::create(DEFER_FLAG);
    TARGETS.set(scan());
}

/// Keep running from this media: the deferred resize runs now. A live ISO has no resize.
pub fn keep() {
    if live() {
        return;
    }
    let _ = std::fs::remove_file(DEFER_FLAG);
    let _ = Command::new("systemctl").args(["--no-block", "restart", "armbian-resize-filesystem"]).status();
}

/// Written by armbian-nvidia-autodetect (build/extensions/nvidia.sh): remove the
/// NVIDIA driver at shutdown. The copy removes it at its own first shutdown.
const NVIDIA_MARK: &str = "/var/lib/armbian/nvidia-remove";

/// Written by armbian-firstlogin: the desktop units that start when the wizard ends.
const START_LATER: &str = "/run/armbian-firstrun-gui.start-later";

/// After a copy only. This media skips the NVIDIA removal: the copy does it.
/// No desktop starts: the system powers off. False: systemctl failed.
pub fn poweroff() -> bool {
    let _ = std::fs::remove_file(NVIDIA_MARK);
    let _ = std::fs::remove_file(START_LATER);
    Command::new("systemctl").arg("poweroff").stdin(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_answers() {
        let sec = Duration::from_secs(5);
        assert_eq!(limited(Command::new("sh").args(["-c", "echo 42"]), sec), Ok(Some("42\n".to_string())));
        assert_eq!(limited(Command::new("sh").args(["-c", "echo 42; exit 1"]), sec), Ok(None));
        assert_eq!(limited(&mut Command::new("/nonexistent/armbian-install"), sec), Ok(None));
    }

    #[test]
    fn limited_stops_a_hang() {
        // The child of the shell holds the output pipe, as wget under armbian-config.
        let start = Instant::now();
        let r = limited(Command::new("sh").args(["-c", "echo 1; sleep 30; echo 2"]), Duration::from_millis(500));
        assert_eq!(r, Err(TimedOut));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn limited_stops_a_hang_after_the_output() {
        // The output closes, the command still runs.
        let start = Instant::now();
        let r = limited(Command::new("sh").args(["-c", "printf 42; exec 1>&-; sleep 30"]), Duration::from_millis(500));
        assert_eq!(r, Err(TimedOut));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_slow_scan_blocks_only_wait() {
        static DRIVES: Drives = Drives::new();
        let drive = || vec![Target { dev: "/dev/sda".into(), label: String::new(), model: String::new(), kind: Kind::Copy, adv: None, spi: false }];
        let (started, scanning) = mpsc::channel();
        let (finish, end) = mpsc::channel::<()>();
        let scan = std::thread::spawn(move || {
            DRIVES.wait(move || {
                started.send(()).unwrap();
                end.recv().unwrap();
                drive()
            })
        });
        scanning.recv().unwrap();
        // The scan runs: get() answers at once. In a thread: a wait would hang the test.
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || tx.send(DRIVES.get().is_none()));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));
        // A second wait() gets the answer of the first scan.
        let second = std::thread::spawn(|| DRIVES.wait(|| panic!("a second scan")));
        finish.send(()).unwrap();
        assert_eq!(scan.join().unwrap().len(), 1);
        assert_eq!(second.join().unwrap().len(), 1);
        assert_eq!(DRIVES.get().unwrap()[0].dev, "/dev/sda");
        // retry(): the new list replaces the old one.
        DRIVES.set(vec![]);
        assert!(DRIVES.wait(drive).is_empty());
    }

    #[test]
    fn touch_from_install() {
        let dir = std::env::temp_dir().join("frg-touch-test");
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("armbian-install");
        std::fs::write(&fake, "#!/bin/sh\necho 5\necho touch create\nsleep 0.3\necho touch confirm\nsleep 0.3\necho touch done\necho 100\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var("PATH", format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default()));
        let t = Target { dev: "/dev/null".into(), label: String::new(), model: String::new(), kind: Kind::Copy, adv: None, spi: false };
        let mut seen = Vec::new();
        let r = start(&t, &Choice::default(), &mut |_p| seen.push(TOUCH.load(Ordering::SeqCst)));
        eprintln!("seen {seen:?} r {r:?}");
        assert_eq!(seen, vec![TOUCH_NONE, TOUCH_CREATE, TOUCH_CONFIRM, TOUCH_NONE, TOUCH_NONE]);
    }

    #[test]
    fn touch_lines() {
        assert_eq!(parse_touch("touch create"), Some(TOUCH_CREATE));
        assert_eq!(parse_touch("touch confirm\n"), Some(TOUCH_CONFIRM));
        assert_eq!(parse_touch("touch done"), Some(TOUCH_NONE));
        assert_eq!(parse_touch("touch later"), None);
        assert_eq!(parse_touch("45"), None);
    }

    const DETECT: &str = "nvme0n1\tnvme\t500107862016\t512\tnvme\tfalse\tSamsung SSD 980\n\
sda\tusb\t64000000000\t512\tusb\tfalse\tSanDisk\n\
mmcblk0\tmmc\t31268536320\t512\t-\tfalse\t-\n\
sdb\tsata\t1000000000\t512\tsata\ttrue\tSmall\n";

    fn none(_: &str) -> Option<String> {
        None
    }

    /// `armbian-install --api options` on a disk with Windows, as in the VM test.
    const OPTIONS: &str = r#"{"target":"/dev/vdb","role":"disk","size":68719476736,"error":"",
        "modes":[{"id":"uefi-dualboot","desc":"Dual-boot","crypt":true},{"id":"uefi","desc":"UEFI","crypt":true}],
        "fs":["ext4","btrfs","f2fs"],"bitlocker":false,
        "dualboot":{"windows":"/dev/vdb3","free_mib":0,"min_new_mib":2572,"max_new_mib":55718,"blocker":"","replace":[]}}"#;
    const VDB: &str = "vdb\tdisk\t68719476736\t512\tvirtio\tfalse\t-\n";

    #[test]
    fn windows_gives_an_install_next_to_it() {
        let d = parse_dual(OPTIONS).unwrap();
        assert_eq!(d, Dual { min: 3, max: 54, free_mib: 0, after_mib: 0, after_known: false, blocker: String::new(), replace: vec![] });
        // The free space after Windows, when armbian-install tells it.
        let j = OPTIONS.replace(r#""free_mib":0"#, r#""free_mib":7900,"after_windows_mib":0"#);
        assert_eq!((parse_dual(&j).unwrap().free_mib, parse_dual(&j).unwrap().after_mib), (7900, 0));
        assert!(parse_dual(&j).unwrap().after_known);
        assert_eq!(d.start(), 32);
        // The install next to Windows comes first, then the copy that erases the drive.
        let t = parse_targets(VDB, 1, |_| Some(OPTIONS.into()), none);
        assert_eq!(t.len(), 2);
        assert!(matches!(t[0].kind, Kind::Dual(_)));
        assert_eq!(t[1].kind, Kind::Copy);
        assert_eq!(t[0].label, t[1].label);
        // No copy: only the install next to Windows.
        assert_eq!(parse_targets(VDB, 0, |_| Some(OPTIONS.into()), none).len(), 1);
    }

    #[test]
    fn no_windows_no_install_next_to_it() {
        // No dual-boot mode, an error, or no JSON (an older armbian-install).
        assert!(parse_dual(&OPTIONS.replace("uefi-dualboot", "sd")).is_none());
        // BitLocker: no install, only the reason.
        let b = parse_dual(&OPTIONS.replace("uefi-dualboot", "sd").replace(r#""bitlocker":false"#, r#""bitlocker":true"#)).unwrap();
        assert!(b.max < b.min && b.blocker.contains("BitLocker") && b.replace.is_empty());
        assert!(parse_dual(&OPTIONS.replace(r#""error":"""#, r#""error":"in use""#)).is_none());
        assert!(parse_dual("usage: armbian-install --api {detect|plan}").is_none());
        // Too little space and no reason: no offer.
        assert!(parse_dual(&OPTIONS.replace("55718", "1024")).is_none());
    }

    #[test]
    fn recovery_file_and_sticks() {
        assert_eq!(parse_recovery("11111-22222\nabcd-ef\n"), Some(("11111-22222".into(), "abcd-ef".into())));
        assert_eq!(parse_recovery("11111-22222\n"), Some(("11111-22222".into(), String::new())));
        assert_eq!(parse_recovery("\n"), None);
        let s = parse_sticks("/dev/sda1\tKEYS\t8000000000\n/dev/sdb1\t\t1000000000\nbad\n");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].1, "/dev/sda1");
        assert!(s[0].0.starts_with("KEYS · "));
        assert!(s[1].0.starts_with("USB · "));
    }

    #[test]
    fn advanced_choices() {
        let a = parse_advanced(OPTIONS, "uefi-dualboot").unwrap();
        assert_eq!(a.fs, ["ext4", "btrfs", "f2fs"]);
        assert!(a.crypt);
        // An older armbian-install: no security key.
        assert!(!a.key);
        let k = OPTIONS.replace(r#""error":"","#, r#""error":"","security_key":true,"#);
        assert!(parse_advanced(&k, "uefi").unwrap().key);
        assert!(!parse_advanced(&k.replace(r#""desc":"UEFI","crypt":true"#, r#""desc":"UEFI","crypt":false"#), "uefi").unwrap().key);
        // A mode without encryption, and a mode that the drive does not have.
        assert!(!parse_advanced(&OPTIONS.replace(r#""desc":"UEFI","crypt":true"#, r#""desc":"UEFI","crypt":false"#), "uefi").unwrap().crypt);
        assert!(parse_advanced(OPTIONS, "sd").is_none());
        // Both rows have them: the copy can become an install.
        let t = parse_targets(VDB, 1, |_| Some(OPTIONS.into()), none);
        assert!(t[0].adv.is_some());
        assert!(t[1].adv.is_some());
        // Without --api options (a board): no Advanced, the copy only.
        assert!(parse_targets(VDB, 1, none, none)[0].adv.is_none());
    }

    #[test]
    fn an_old_linux_can_be_replaced() {
        let j = OPTIONS.replace(r#""replace":[]"#, r#""replace":[{"parts":["/dev/vdb5","/dev/vdb6"],"size":21474836480,"fs":["ext4","btrfs"]}]"#);
        let d = parse_dual(&j).unwrap();
        assert_eq!(d.replace.len(), 1);
        assert_eq!(d.replace[0].label(), "/dev/vdb5, /dev/vdb6 · 21.5 GB · ext4, btrfs");
        assert_eq!(d.replace[0].gib(), 20);
        let luks = Old { parts: vec!["/dev/sda5".into()], size: 2_000_000_000, fs: vec!["ext4".into(), "crypto_LUKS".into()] };
        assert_eq!(luks.label(), "/dev/sda5 · 2.0 GB · ext4, encrypted");
        // No space for a new partition, but an old Linux: the offer stays.
        let full = j.replace("55718", "1024");
        assert_eq!(parse_dual(&full).unwrap().replace.len(), 1);
        // The arguments: --replace instead of --size.
        let t = Target { dev: "/dev/vdb".into(), label: String::new(), model: String::new(), kind: Kind::Dual(d), adv: parse_advanced(&j, "uefi-dualboot"), spi: false };
        let c = Choice { size: 16, replace: "/dev/vdb5,/dev/vdb6".into(), ..Choice::default() };
        assert_eq!(install_args(&t, &c, false, true).join(" "), "--target /dev/vdb --boot uefi-dualboot --fs ext4 --replace /dev/vdb5,/dev/vdb6 --progress --yes");
    }

    #[test]
    fn a_blocker_is_told() {
        let j = OPTIONS.replace("55718", "1024").replace(r#""blocker":"""#, r#""blocker":"Turn off Fast Startup in Windows.""#);
        let d = parse_dual(&j).unwrap();
        assert_eq!((d.min, d.max), (3, 1));
        assert_eq!(d.blocker, "Turn off Fast Startup in Windows.");
        // No size fits: the page starts at the smallest.
        assert_eq!(d.start(), 3);
    }

    #[test]
    fn install_arguments() {
        let adv = parse_advanced(OPTIONS, "uefi-dualboot");
        let dual = Target { dev: "/dev/vdb".into(), label: String::new(), model: String::new(), kind: Kind::Dual(Dual::default()), adv, spi: false };
        let c16 = Choice { size: 16, ..Choice::default() };
        assert_eq!(install_args(&dual, &c16, false, true).join(" "), "--target /dev/vdb --boot uefi-dualboot --fs ext4 --size 16 --progress --yes");
        // Advanced: btrfs with encryption. The passphrase is not an argument.
        let enc = Choice { size: 16, fs: "btrfs".into(), encrypt: true, passphrase: "secret".into(), ..Choice::default() };
        let args = install_args(&dual, &enc, false, true).join(" ");
        assert_eq!(args, "--target /dev/vdb --boot uefi-dualboot --fs btrfs --size 16 --progress --encrypt --yes");
        assert!(!args.contains("secret"));
        // No passphrase: a key file unlocks the root.
        let auto = Choice { passphrase: String::new(), ..enc.clone() };
        assert!(install_args(&dual, &auto, false, true).join(" ").ends_with("--encrypt --autounlock --yes"));
        // A security key: the recovery key goes to a file, not to the output.
        let key = Choice { security_key: true, ..auto.clone() };
        assert!(!install_args(&dual, &key, false, true).join(" ").contains("--security-key"));
        let kdual = Target { adv: Some(Advanced { key: true, ..dual.adv.clone().unwrap() }), ..dual.clone() };
        assert!(install_args(&kdual, &key, false, true).join(" ").ends_with(&format!("--encrypt --autounlock --security-key --recovery-key-file {RECOVERY} --yes")));
        assert!(!install_args(&kdual, &Choice { encrypt: false, ..key.clone() }, false, true).join(" ").contains("--security-key"));
        // A drive whose mode cannot encrypt: no encryption.
        let plain = Target { adv: Some(Advanced { crypt: false, ..dual.adv.clone().unwrap() }), ..dual.clone() };
        assert!(!install_args(&plain, &enc, false, true).join(" ").contains("--encrypt"));
        // A file system that armbian-install did not offer: ext4.
        let xfs = Choice { fs: "xfs".into(), ..c16.clone() };
        assert!(install_args(&dual, &xfs, false, true).join(" ").contains("--fs ext4"));
        // A copy without Advanced choices (a board) stays a copy.
        let copy = Target { kind: Kind::Copy, adv: None, ..dual.clone() };
        assert_eq!(install_args(&copy, &enc, false, true).join(" "), "clone --target /dev/vdb --progress --yes");
        // With them: "as is" is the copy; a file system or encryption is an install.
        let copy_adv = Target { kind: Kind::Copy, ..dual.clone() };
        let as_is = Choice { fs: "as is".into(), ..Choice::default() };
        assert!(!installs(&copy_adv, &as_is, false));
        assert_eq!(install_args(&copy_adv, &as_is, false, true).join(" "), "clone --target /dev/vdb --progress --yes");
        assert_eq!(install_args(&copy_adv, &enc, false, true).join(" "), "--target /dev/vdb --boot uefi --fs btrfs --progress --encrypt --yes");
        let enc_as_is = Choice { fs: "as is".into(), ..enc.clone() };
        assert_eq!(install_args(&copy_adv, &enc_as_is, false, true).join(" "), "--target /dev/vdb --boot uefi --fs ext4 --progress --encrypt --yes");
        let none = Choice::default();
        assert_eq!(install_args(&copy, &none, true, true).join(" "), "--target /dev/vdb --boot uefi --progress --yes");
        assert_eq!(install_args(&copy, &none, true, false).join(" "), "--target /dev/vdb --boot bios --progress --yes");
        let btrfs = Choice { fs: "btrfs".into(), ..Choice::default() };
        assert_eq!(install_args(&copy_adv, &btrfs, true, true).join(" "), "--target /dev/vdb --boot uefi --fs btrfs --progress --yes");
    }

    #[test]
    fn targets_hold_the_copy() {
        let t = parse_targets(DETECT, 2_000_000_000, none, none);
        let devs: Vec<&str> = t.iter().map(|t| t.dev.as_str()).collect();
        assert_eq!(devs, ["/dev/nvme0n1", "/dev/sda", "/dev/mmcblk0"]);
        assert_eq!(t[0].label, "Samsung · 500 GB · /dev/nvme0n1");
        assert_eq!(t[1].label, "SanDisk · 64.0 GB · /dev/sda");
        // No model: the kind of drive.
        assert_eq!(t[2].label, "eMMC · 31.3 GB · /dev/mmcblk0");
        assert_eq!(parse_targets("sdc\tusb\t64000000000\t512\tusb\ttrue\t-\n", 1, none, none)[0].label, "USB · 64.0 GB · /dev/sdc");
    }

    #[test]
    fn a_changed_drive_is_not_the_listed_one() {
        let listed = parse_targets(DETECT, 2_000_000_000, none, none);
        assert!(still_listed("/dev/sda", &listed, &listed));
        // Another drive on the same device: other model and size.
        let other = parse_targets("sda\tusb\t32000000000\t512\tusb\ttrue\tKingston\n", 1, none, none);
        assert!(!still_listed("/dev/sda", &listed, &other));
        // The drive is gone.
        assert!(!still_listed("/dev/sda", &listed, &[]));
        // Not in the list.
        assert!(!still_listed("/dev/sdz", &listed, &listed));
    }

    #[test]
    fn release_value_reads_the_key() {
        let r = "# PLEASE DO NOT EDIT THIS FILE\nBOARD=uefi-x86\nINSTALL_CLONE_SUPPORTED=yes\nVENDOR=\"Armbian\"\n";
        assert_eq!(release_value(r, "INSTALL_CLONE_SUPPORTED"), Some("yes"));
        assert_eq!(release_value(r, "VENDOR"), Some("Armbian"));
        assert_eq!(release_value(r, "BOARD_NAME"), None);
        // A longer key with the same start is not the key.
        assert_eq!(release_value("INSTALL_CLONE_SUPPORTED_X=yes\n", "INSTALL_CLONE_SUPPORTED"), None);
    }

    #[test]
    fn the_preset_overrides_the_release() {
        let yes = "INSTALL_CLONE_SUPPORTED=yes\n";
        let no = "INSTALL_CLONE_SUPPORTED=no\n";
        assert!(supported("", yes, false));
        assert!(!supported("", no, true));
        assert!(!supported(no, yes, true));
        assert!(supported("INSTALL_CLONE_SUPPORTED='yes'\n", no, false));
        // No key anywhere: an older image, UEFI decides.
        assert!(supported("PRESET_USER_NAME=x\n", "BOARD=x\n", true));
        assert!(!supported("", "", false));
    }

    #[test]
    fn no_size_no_targets() {
        assert!(parse_targets(DETECT, 0, none, none).is_empty());
        assert!(parse_targets("", 1, none, none).is_empty());
        assert!(parse_targets("short\tline", 1, none, none).is_empty());
    }

    #[test]
    fn disk_through_luks() {
        assert_eq!(disk_of("armbian-root crypt\nvda3 part\nvda disk\n"), "vda");
        assert_eq!(disk_of("nvme0n1p2 part\nnvme0n1 disk\n"), "nvme0n1");
        assert_eq!(disk_of(""), "");
    }

    #[test]
    fn live_install_size() {
        assert_eq!(install_size("8000000000\t/\n"), Some(12_000_000_000));
        assert_eq!(install_size(""), None);
        assert_eq!(install_size("0\t/\n"), None);
        // du -c: the last line is the total.
        assert_eq!(install_size("4000000000\t/a\n4000000000\t/b\n8000000000\ttotal\n"), Some(12_000_000_000));
    }

    #[test]
    fn same_maker_and_size_is_another_drive() {
        // Two drives of one maker and size: the same label, another model.
        let a = parse_targets("sda\tusb\t64000000000\t512\tusb\ttrue\tSanDisk Ultra\n", 1, none, none);
        let b = parse_targets("sda\tusb\t64000000000\t512\tusb\ttrue\tSanDisk Extreme\n", 1, none, none);
        assert_eq!(a[0].label, b[0].label);
        assert!(!still_listed("/dev/sda", &a, &b));
        assert!(still_listed("/dev/sda", &a, &a));
    }

    #[test]
    fn a_shrink_needs_the_consent() {
        let d = Dual { free_mib: 8 * 1024, after_mib: 8 * 1024, after_known: true, ..Dual::default() };
        let c = Choice { size: 6, ..Choice::default() };
        // Fits in the free space: no consent needed.
        assert!(!shrink_unconfirmed(&c, &d, Some(&d)));
        // The free space shrank since the page: stop.
        let less = Dual { free_mib: 4 * 1024, after_mib: 4 * 1024, after_known: true, ..Dual::default() };
        assert!(shrink_unconfirmed(&c, &d, Some(&less)));
        // Unknown now: stop, also with the consent.
        assert!(shrink_unconfirmed(&c, &d, None));
        let ok = Choice { shrink_ok: true, ..c.clone() };
        assert!(shrink_unconfirmed(&ok, &d, None));
        // The consent covers the shrink that the page showed, not a larger one.
        assert!(!shrink_unconfirmed(&ok, &less, Some(&less)));
        assert!(shrink_unconfirmed(&ok, &d, Some(&less)));
        // No after_windows_mib: the shrink cannot be checked. Stop, unless the size fits.
        let unknown = Dual { after_known: false, ..less.clone() };
        assert!(shrink_unconfirmed(&ok, &less, Some(&unknown)));
        assert!(!shrink_unconfirmed(&c, &d, Some(&Dual { after_known: false, ..d.clone() })));
        // A replace does not shrink Windows.
        assert!(!shrink_unconfirmed(&Choice { replace: "/dev/sda5".into(), ..c }, &d, Some(&less)));
    }

    #[test]
    fn the_copy_follows_clone_boot() {
        let yes = |_: &str| Some("yes\n".to_string());
        let no = |_: &str| Some("no\n".to_string());
        let spi = |_: &str| Some("spi\n".to_string());
        // The board starts from the drive: the copy, no SPI write.
        let t = parse_targets(VDB, 1, none, yes);
        assert_eq!(t.len(), 1);
        assert!(!t[0].spi);
        // It does not: no copy.
        assert!(parse_targets(VDB, 1, none, no).is_empty());
        // Only with u-boot in SPI: the copy writes it.
        let t = parse_targets(VDB, 1, none, spi);
        assert!(t[0].spi);
        assert_eq!(install_args(&t[0], &Choice::default(), false, false).join(" "), "clone --target /dev/vdb --progress --spi --yes");
        // An older armbian-install: the copy as before.
        assert!(!parse_targets(VDB, 1, none, none)[0].spi);
    }

    #[test]
    fn drive_maker() {
        assert_eq!(brand("SAMSUNG MZVLQ128HBHQ-00000").as_deref(), Some("Samsung"));
        assert_eq!(brand("Samsung SSD 980").as_deref(), Some("Samsung"));
        assert_eq!(brand("KINGSTON SA400S37240G").as_deref(), Some("Kingston"));
        assert_eq!(brand("Micron_2450_MTFDKCD512TFK").as_deref(), Some("Micron"));
        assert_eq!(brand("WDC WD10EZEX-08WN4A0").as_deref(), Some("WDC"));
        assert_eq!(brand("SanDisk").as_deref(), Some("SanDisk"));
        // A model number only, or no model: no maker.
        assert_eq!(brand("CT1000P3SSD8"), None);
        assert_eq!(brand("-"), None);
        assert_eq!(brand(""), None);
    }

    #[test]
    fn sizes() {
        assert_eq!(size_text(16_000_000_000), "16.0 GB");
        assert_eq!(size_text(500_107_862_016), "500 GB");
    }
}
