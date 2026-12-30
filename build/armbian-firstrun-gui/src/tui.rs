//! The wizard in a terminal: the Linux console, a serial line or a terminal emulator.
//! Same rules as the window (wizard module). One question per screen, in the middle of
//! the screen. No boxes and no background: text only, a dim header and footer, one
//! accent color. Colors follow the terminal (truecolor, 256 or 16), symbols the font.

use crate::clone;
use crate::git;
use crate::github;
use crate::i18n::{fill, n_, tr, trn};
use crate::wizard::{self, Msg, SignIn, Wizard, PAGE_ACCOUNT, PAGE_APPLY, PAGE_CHECK, PAGE_WIFI};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::{cursor, execute, terminal};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use unicode_width::UnicodeWidthStr;

/// The colors of one role each. The background is always the one of the terminal.
#[derive(Clone, Copy)]
struct Palette {
    text: Color,
    bright: Color,
    dim: Color,
    accent: Color,
    ok: Color,
    err: Color,
    /// The logo: Armbian orange.
    logo: Color,
    /// The header and the footer: quieter than dim.
    faint: Color,
    /// The QR code: dark modules on a light background, also on a dark terminal. Phones
    /// read black on white best.
    qr_dark: Color,
    qr_light: Color,
}

/// The Linux console has 16 colors: the wizard sets them to the colors of the design
/// while it runs (escape sequence ESC ] P), and the console palette comes back at the end.
/// The setup line while ssh-keygen waits for a touch of the security key (wizard::setup_step).
const TOUCH_GITHUB: &str = "Touch the security key: it makes the GitHub push key.";

const CONSOLE_PALETTE: [(char, &str); 8] =
    [('1', "ff8f6b"), ('2', "8fd18f"), ('3', "f28a2e"), ('5', "f26522"), ('6', "6c6c6c"), ('7', "e4e4e4"), ('8', "a8a8a8"), ('F', "ffffff")];

/// The best colors that the terminal shows: truecolor, 256 colors, else the 16 colors.
/// `light`: the terminal has a light background, so the text is dark.
fn palette(linux_console: bool, light: bool) -> Palette {
    let term = std::env::var("TERM").unwrap_or_default();
    let colorterm = std::env::var("COLORTERM").unwrap_or_default();
    if !linux_console && (colorterm == "truecolor" || colorterm == "24bit") {
        let rgb = |c: u32| Color::Rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
        if light {
            return Palette { text: rgb(0x3a3a3a), bright: rgb(0x000000), dim: rgb(0x6c6c6c), accent: rgb(0xc05a00), ok: rgb(0x2e7d32), err: rgb(0xc62828), logo: rgb(0xf26522), faint: rgb(0x8a8a8a), qr_dark: rgb(0x000000), qr_light: rgb(0xffffff) };
        }
        return Palette { text: rgb(0xe4e4e4), bright: rgb(0xffffff), dim: rgb(0xa8a8a8), accent: rgb(0xf28a2e), ok: rgb(0x8fd18f), err: rgb(0xff8f6b), logo: rgb(0xf26522), faint: rgb(0x6c6c6c), qr_dark: rgb(0x000000), qr_light: rgb(0xffffff) };
    }
    if !linux_console && term.contains("256color") {
        let i = Color::Indexed;
        if light {
            return Palette { text: i(237), bright: i(16), dim: i(242), accent: i(166), ok: i(28), err: i(160), logo: i(202), faint: i(245), qr_dark: i(16), qr_light: i(231) };
        }
        return Palette { text: i(254), bright: i(231), dim: i(248), accent: i(208), ok: i(114), err: i(209), logo: i(202), faint: i(242), qr_dark: i(16), qr_light: i(231) };
    }
    if !linux_console && light {
        // The default foreground is dark on a light background.
        return Palette { text: Color::Reset, bright: Color::Black, dim: Color::DarkGray, accent: Color::Yellow, ok: Color::Green, err: Color::Red, logo: Color::Magenta, faint: Color::Cyan, qr_dark: Color::Black, qr_light: Color::White };
    }
    if linux_console {
        for (n, rgb) in CONSOLE_PALETTE {
            print!("\x1b]P{n}{rgb}");
        }
        let _ = std::io::Write::flush(&mut std::io::stdout());
    }
    Palette { text: Color::Gray, bright: Color::White, dim: Color::DarkGray, accent: Color::Yellow, ok: Color::Green, err: Color::Red, logo: Color::Magenta, faint: Color::Cyan, qr_dark: Color::Black, qr_light: Color::White }
}

/// The terminal has a light background. COLORFGBG ("fg;bg") tells it, else the
/// terminal answers OSC 11 with its background color. The Linux console is dark.
fn light_background(linux_console: bool) -> bool {
    if linux_console {
        return false;
    }
    if let Some(bg) = std::env::var("COLORFGBG").ok().and_then(|v| v.rsplit(';').next().and_then(|b| b.parse::<u8>().ok())) {
        return bg == 7 || bg == 15;
    }
    query_background().is_some_and(is_light)
}

/// The DA1 answer did not come in time: the rest of the answers can still come and reach
/// the key events. LateReply drops it. The value is a Tail: where the read stopped.
static REPLY_PENDING: AtomicU8 = AtomicU8::new(Tail::None as u8);

/// Ask the terminal for its background color. DA1 follows the question: every terminal
/// answers DA1, so the wait ends at that answer, also when the terminal ignores OSC 11.
/// No answer comes in later and lands in the input.
fn query_background() -> Option<String> {
    use std::io::Read;
    terminal::enable_raw_mode().ok()?;
    let mut out = std::io::stdout();
    let _ = out.write_all(b"\x1b]11;?\x1b\\\x1b[c");
    let _ = out.flush();
    let mut got = Vec::new();
    let start = Instant::now();
    let mut end = start + Duration::from_millis(1000);
    let mut stdin = std::io::stdin();
    while Instant::now() < end && !da1_answered(&got) {
        // The answer comes slowly: a slow serial line. Wait for its end. Typed keys do not
        // extend the wait.
        if got.contains(&0x1b) {
            end = start + Duration::from_millis(3000);
        }
        let left = end.saturating_duration_since(Instant::now()).as_millis() as i32;
        if wait_input(left.max(1)) != Input::Ready {
            break;
        }
        let mut buf = [0u8; 64];
        match stdin.read(&mut buf) {
            Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
            _ => break,
        }
    }
    let _ = terminal::disable_raw_mode();
    if !da1_answered(&got) {
        REPLY_PENDING.store(tail_of(&got) as u8, Ordering::SeqCst);
    }
    let text = String::from_utf8_lossy(&got).into_owned();
    let start = text.find("]11;")? + 4;
    let rest = &text[start..];
    let stop = rest.find(['\x07', '\x1b']).unwrap_or(rest.len());
    Some(rest[..stop].to_string())
}

/// Where the read of the answers stopped.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
enum Tail {
    /// All answers came.
    None,
    /// Between the answers: both can still come, whole or in parts.
    Idle,
    /// Inside the OSC 11 answer.
    Osc,
    /// Inside the OSC 11 answer, after the ESC of its end (ESC \).
    OscEsc,
    /// Inside the DA1 answer.
    Da1,
}

/// The state after the bytes that the query read.
fn tail_of(got: &[u8]) -> Tail {
    let osc = got.windows(2).rposition(|w| w == b"\x1b]");
    let da1 = got.windows(2).rposition(|w| w == b"\x1b[");
    match (osc, da1) {
        (_, Some(d)) if osc.is_none_or(|o| d > o) => {
            if got[d..].contains(&b'c') { Tail::Idle } else { Tail::Da1 }
        }
        (Some(o), _) => {
            let rest = &got[o + 2..];
            if rest.contains(&0x07) || rest.windows(2).any(|w| w == b"\x1b\\") {
                Tail::Idle
            } else if rest.last() == Some(&0x1b) {
                Tail::OscEsc
            } else {
                Tail::Osc
            }
        }
        _ => Tail::Idle,
    }
}

/// Drops late answers from the key events, for 5 s at most. Crossterm reads ESC ] as
/// Alt+], the color as characters, and the end as BEL (Ctrl+G) or ESC \ (Alt+\). A whole
/// DA1 answer never reaches the key events. A split read gives a lone Esc: LateReply
/// holds it briefly, to see if ] or [ follows. Typed keys outside the answers stay.
struct LateReply {
    until: Option<Instant>,
    tail: Tail,
    held: Option<(KeyEvent, Instant)>,
}

const ESC_HOLD: Duration = Duration::from_millis(100);

impl LateReply {
    fn new(tail: Tail) -> Self {
        let until = (tail != Tail::None).then(|| Instant::now() + Duration::from_secs(5));
        LateReply { until, tail, held: None }
    }

    fn expired(&mut self) -> bool {
        if self.until.is_some_and(|u| Instant::now() > u) {
            self.until = None;
            self.tail = Tail::None;
        }
        self.until.is_none()
    }

    /// The keys to handle in place of `k`: none, `k`, or a held Esc and then `k`.
    fn filter(&mut self, k: KeyEvent) -> Vec<KeyEvent> {
        let mut out: Vec<KeyEvent> = Vec::new();
        if self.expired() {
            out.extend(self.held.take().map(|h| h.0));
            out.push(k);
            return out;
        }
        let plain = k.modifiers.difference(KeyModifiers::SHIFT).is_empty();
        let alt = k.modifiers.contains(KeyModifiers::ALT);
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if let Some((esc, _)) = self.held.take() {
            match k.code {
                KeyCode::Char(']') if plain => self.tail = Tail::Osc,
                KeyCode::Char('[') if plain => self.tail = Tail::Da1,
                _ => {
                    out.push(esc);
                    out.extend(self.filter(k));
                }
            }
            return out;
        }
        match self.tail {
            Tail::None | Tail::Idle => match k.code {
                KeyCode::Char(']') if alt => self.tail = Tail::Osc,
                KeyCode::Char('[') if alt => self.tail = Tail::Da1,
                KeyCode::Esc if k.modifiers.is_empty() => self.held = Some((k, Instant::now())),
                _ => out.push(k),
            },
            Tail::Osc => match k.code {
                KeyCode::Char('g') if ctrl => self.tail = Tail::Idle,
                KeyCode::Char('\\') if alt => self.tail = Tail::Idle,
                KeyCode::Esc => self.tail = Tail::OscEsc,
                _ => {}
            },
            Tail::OscEsc => {
                self.tail = if k.code == KeyCode::Char('\\') { Tail::Idle } else { Tail::Osc };
            }
            Tail::Da1 => match k.code {
                KeyCode::Char('c') => self.tail = Tail::Idle,
                KeyCode::Char(c) if c == '?' || c == ';' || c.is_ascii_digit() => {}
                _ => {
                    self.tail = Tail::Idle;
                    out.push(k);
                }
            },
        }
        out
    }

    /// A held Esc after its hold time, or at the end: the user pressed it.
    fn flush(&mut self) -> Option<KeyEvent> {
        let ready = self.held.is_some_and(|(_, t)| t.elapsed() >= ESC_HOLD) || self.expired();
        if ready { self.held.take().map(|h| h.0) } else { None }
    }
}

/// The DA1 answer: ESC [ ? ... c.
fn da1_answered(got: &[u8]) -> bool {
    got.windows(3).position(|w| w == b"\x1b[?").is_some_and(|i| got[i..].contains(&b'c'))
}

/// "rgb:RRRR/GGGG/BBBB" (1 to 4 hex digits each) with a luminance above one half.
fn is_light(color: String) -> bool {
    let Some(parts) = color.strip_prefix("rgb:") else { return false };
    let v: Vec<f64> = parts
        .split('/')
        .filter_map(|h| u32::from_str_radix(h, 16).ok().map(|n| n as f64 / ((1u64 << (4 * h.len())) - 1) as f64))
        .collect();
    v.len() == 3 && 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2] > 0.5
}

/// Symbols, in one place. The Terminus console fonts have all of them but the check mark.
struct Glyphs {
    prompt: &'static str,
    bullet: &'static str,
    check: &'static str,
    dot: &'static str,
    dash: &'static str,
    more: &'static str,
    updown: &'static str,
    leftright: &'static str,
    line: &'static str,
    logo: &'static [&'static str],
    /// The font has the half blocks ▀ ▄ █: the QR code of the GitHub sign-in shows.
    half_blocks: bool,
}

/// ARMBIAN in large letters. The console fonts have no half blocks: the wizard adds them
/// to its copy of the font (font_with_half_blocks).
const LOGO: [&str; 5] = [
    "    ███      ███████▄   ███▄   ▄███  ███████▄   ██      ███      ███▄   ██",
    "   ██▀██     ██     ██  ██▀██▄██▀██  ██    ▄█▀  ██     ██▀██     ██▀██  ██",
    "  ██▀ ▀██    ███████▀   ██  ▀█▀  ██  ███████▄   ██    ██▀ ▀██    ██  ██ ██",
    " ██▀▄▄▄▀██   ██   ▀█▄   ██       ██  ██     ██  ██   ██▀▄▄▄▀██   ██   ▀███",
    "██▀  ▀  ▀██  ██     ██  ██       ██  ███████▀   ██  ██▀  ▀  ▀██  ██     ██",
];
const LOGO_ASCII: [&str; 5] = [
    "    _    ____  __  __ ____ ___    _    _   _ ",
    "   / \\  |  _ \\|  \\/  | __ )_ _|  / \\  | \\ | |",
    "  / _ \\ | |_) | |\\/| |  _ \\| |  / _ \\ |  \\| |",
    " / ___ \\|  _ <| |  | | |_) | | / ___ \\| |\\  |",
    "/_/   \\_\\_| \\_\\_|  |_|____/___/_/   \\_\\_| \\_|",
];

const UNICODE: Glyphs = Glyphs { prompt: "›", bullet: "●", check: "✓", dot: "·", dash: "–", more: "…", updown: "↑↓", leftright: "←→", line: "─", logo: &LOGO, half_blocks: true };
const CONSOLE: Glyphs = Glyphs { check: "+", ..UNICODE };
const ASCII: Glyphs = Glyphs { prompt: ">", bullet: "*", check: "+", dot: "|", dash: "-", more: "...", updown: "up/down", leftright: "left/right", line: "-", logo: &LOGO_ASCII, half_blocks: false };

fn glyphs() -> &'static Glyphs {
    let term = std::env::var("TERM").unwrap_or_default();
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default().to_lowercase();
    let utf8 = locale.contains("utf-8") || locale.contains("utf8");
    if term == "linux" {
        // The console runs in UTF-8 mode with a Terminus font (console-setup).
        &CONSOLE
    } else if utf8 && !term.starts_with("vt") && term != "dumb" {
        &UNICODE
    } else {
        &ASCII
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Check,
    WifiList,
    WifiPass,
    User,
    Pass,
    Confirm,
    /// Another kernel branch: Enter keeps the installed kernel, Left and Right change it.
    Kernel,
    /// GitHub sign-in: the code to enter on another device.
    SignIn,
    Customize,
    Edit(EditField),
    Pick,
    Apply,
    Done,
    /// Copy this system to another drive, or keep running from this media.
    Install,
}

/// The steps of Install.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Inst {
    Choose,
    /// Type "yes": the whole drive is erased.
    Confirm,
    /// The board starts from the drive only with u-boot in the SPI flash: the copy
    /// writes it after this second confirmation (clone --spi).
    Spi,
    /// A live install: no encryption, a passphrase or a security key (Left and Right).
    Crypt,
    CryptPass,
    CryptPass2,
    /// With a security key: the key logs the user in too (Left and Right).
    CryptLogin,
    Copying,
    Copied,
}

enum CloneMsg {
    Progress(f32),
    End(Result<u64, String>),
    /// clone::retry() has the new drive list.
    Scanned,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EditField {
    RealName,
    Username,
}

/// The rows of Customize.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Setting {
    Shell,
    Language,
    TimeZone,
    Keyboard,
    RealName,
    Username,
    Keys,
    Dotfiles,
    RootSsh,
    GhPush,
    Desktop,
    Tier,
}

enum Apply {
    Running,
    Done,
    Failed,
}

enum ApplyMsg {
    Line(f32, String),
    /// The GitHub setup was skipped: the reason. Done shows it before the wizard ends.
    Skipped(String),
    /// A note on the GitHub setup that went on. Done shows it.
    Note(String),
    End(Result<bool, String>),
}

/// The lock of armbian-firstlogin. The text wizard holds it for its whole session: one
/// console asks at a time. The file names the tty, as armbian-firstlogin writes it.
const LOCK: &str = "/run/armbian-firstlogin.lock";
/// "pid tty state" of the session, state "asking" or "applying". Another console can take
/// over an asking session (SIGTERM), never an applying one.
const SESSION: &str = "/run/armbian-firstrun-gui.text-pid";
/// The tty of a console that takes the setup over, until its wizard holds the lock.
const TAKEOVER: &str = "/run/armbian-firstrun-gui.takeover";
/// Exit codes: another console holds the setup, or took it over.
pub const BUSY: i32 = 3;
pub const TAKEN: i32 = 4;

struct Session {
    _lock: std::fs::File,
    tty: String,
}

/// Return None only when another console holds the lock.
fn try_session_lock(path: &Path, tty: &str) -> io::Result<Option<std::fs::File>> {
    let mut lock = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
    // SAFETY: flock on an open file descriptor.
    if unsafe { nix::libc::flock(lock.as_raw_fd(), nix::libc::LOCK_EX | nix::libc::LOCK_NB) } != 0 {
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::WouldBlock {
            return Ok(None);
        }
        return Err(err);
    }
    lock.set_len(0)?;
    writeln!(lock, "{tty}")?;
    Ok(Some(lock))
}

impl Session {
    fn take(tty: &str) -> io::Result<Option<Session>> {
        let Some(lock) = try_session_lock(Path::new(LOCK), tty)? else { return Ok(None) };
        // A takeover reserved this session (armbian-firstlogin): it holds now.
        let _ = std::fs::remove_file(TAKEOVER);
        let s = Session { _lock: lock, tty: tty.to_string() };
        s.state("asking");
        Ok(Some(s))
    }

    fn state(&self, state: &str) {
        let _ = std::fs::write(SESSION, format!("{} {} {state}\n", std::process::id(), self.tty));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(SESSION);
    }
}

/// Input on the terminal (standard input).
#[derive(Debug, PartialEq, Eq)]
enum Input {
    Ready,
    /// No input in the time, or a signal: the loop checks QUIT.
    None,
    /// The terminal hung up or failed.
    Gone,
}

/// Wait for input, at most `ms` milliseconds.
fn wait_input(ms: i32) -> Input {
    use nix::libc::{poll, pollfd, POLLERR, POLLHUP, POLLIN, POLLNVAL};
    let mut p = pollfd { fd: 0, events: POLLIN, revents: 0 };
    // SAFETY: one pollfd that lives during the call.
    let n = unsafe { poll(&mut p, 1, ms) };
    if n <= 0 {
        return Input::None;
    }
    if p.revents & (POLLHUP | POLLERR | POLLNVAL) != 0 {
        return Input::Gone;
    }
    if p.revents & POLLIN != 0 {
        Input::Ready
    } else {
        Input::None
    }
}

/// SIGTERM or SIGHUP: the wizard ends, and the terminal comes back as it was.
static QUIT: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: nix::libc::c_int) {
    QUIT.store(true, Ordering::SeqCst);
}

/// armbian-firstlogin reserves the next session for another tty for 30 seconds.
fn takeover_tty(path: &Path, tty: &str) -> Option<String> {
    use std::io::Read;
    let mut reservation = std::fs::File::open(path).ok()?;
    if reservation.metadata().ok()?.modified().ok()?.elapsed().unwrap_or_default() >= Duration::from_secs(30) {
        return None;
    }
    let mut holder = String::new();
    reservation.read_to_string(&mut holder).ok()?;
    let holder = holder.trim();
    (holder.starts_with("/dev/") && holder != tty).then(|| holder.to_owned())
}

struct App {
    w: Wizard,
    late: LateReply,
    screen: Screen,
    /// The screen that Customize, an edit or a list returns to.
    back: Screen,
    /// The step that the header shows on Customize and its lists.
    from: Screen,
    /// The red hint of the screen. Empty: the normal hint.
    error: String,
    hostname: String,
    pal: Palette,
    g: &'static Glyphs,
    // "@user": the account that Enter looks up, and the lookup that runs.
    lookup: Option<git::Account>,
    inflight: Option<git::Account>,
    // Customize.
    setting: usize,
    edit_before: String,
    // A list (time zone, language, keyboard).
    pick: usize,
    pick_sel: usize,
    search: String,
    // Wi-Fi.
    wifi_sel: usize,
    wifi_password: String,
    wifi_busy: bool,
    wifi_status: String,
    // Setup.
    apply: Apply,
    progress: f32,
    /// The step of the setup that runs (wizard::setup_step), not translated.
    step_text: &'static str,
    log: Vec<String>,
    apply_rx: Option<Receiver<ApplyMsg>>,
    /// Why the GitHub setup was skipped. The account setup goes on.
    skipped: Option<String>,
    /// A note on the GitHub setup that went on: the push key is not on the security key.
    gh_note: Option<String>,
    /// The kernel changed: Done offers a restart.
    restart_offer: bool,
    preset_path: String,
    firstlogin: String,
    /// The Linux console: font, keymap and palette follow the wizard.
    console: bool,
    /// English instead of the language of the locale (F2).
    english: bool,
    /// The console font that the wizard loaded, and the columns it gives.
    font_file: Option<(String, u16)>,
    start: Instant,
    /// Draw the whole screen again (Ctrl-L, a new screen, armbian-config).
    redraw: bool,
    /// Choose the language again (F2).
    relanguage: bool,
    /// --demo: the screens with fake data, one after the other. No setup.
    demo: Option<usize>,
    /// Run armbian-config, then come back (Done, key c).
    run_config: bool,
    /// A notice in place of the screen: another console took the setup over.
    notice: String,
    // Install: row 0 keeps running from this media, the others are clone::copies().
    inst: Inst,
    inst_sel: usize,
    inst_rows: Vec<String>,
    /// The device of each row: "" for row 0.
    inst_devs: Vec<String>,
    inst_typed: String,
    inst_error: String,
    inst_rx: Option<Receiver<CloneMsg>>,
    // The seconds of the copy, for the last page.
    inst_secs: u64,
    /// Encryption of a live install: 0 none, 1 passphrase, 2 security key.
    crypt: usize,
    crypt_pass: String,
    crypt_pass2: String,
    crypt_login: bool,
    /// The install runs with a security key: it asks for touches.
    crypt_key: bool,
    /// The copy registers the security key for login: one touch more.
    touch_login: bool,
    /// The recovery key and LUKS UUID of a security key install.
    recovery: Option<(String, String)>,
    /// A security key install without its recovery key: no power off.
    recovery_missing: bool,
    /// USB sticks for the recovery key file, and when they were listed.
    sticks: Vec<(String, String)>,
    sticks_at: Option<Instant>,
    /// The result of the write to a stick. stick_done: the stick has the file.
    stick_msg: String,
    stick_done: bool,
    exit: Option<i32>,
}

/// Run the wizard in the terminal. Returns the exit code: 0 the setup is complete,
/// 1 the text prompts of armbian-firstlogin ask instead.
pub fn run(preset: &BTreeMap<String, String>, preset_path: &str, firstlogin: &str, _title: Option<String>, dry_run: bool, demo: bool) -> i32 {
    if !std::io::IsTerminal::is_terminal(&std::io::stdin()) || !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
        eprintln!("armbian-firstrun-gui --text needs a terminal");
        return 1;
    }
    let console = std::fs::read_link("/proc/self/fd/0").is_ok_and(|p| {
        p.to_string_lossy().strip_prefix("/dev/tty").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    });
    let linux = console && std::env::var("TERM").is_ok_and(|t| t == "linux");
    // One console at a time asks. The session ends with this function.
    let tty = std::fs::read_link("/proc/self/fd/0").map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    // `_session` is dropped last, after `_restore`: the lock covers the console restore.
    let _session = if dry_run || demo {
        None
    } else {
        match Session::take(&tty) {
            Ok(Some(s)) => Some(s),
            Ok(None) => return BUSY,
            Err(err) => {
                eprintln!("cannot acquire first-run lock {LOCK}: {err}");
                return 1;
            }
        }
    };
    let font = if console { bigger_font() } else { None };
    size_serial_line();
    let (tx, rx): (Sender<Msg>, Receiver<Msg>) = channel();
    let mut w = Wizard::new(preset, &BTreeMap::new(), tx, dry_run || demo);
    // The GitHub sign-in needs an armbian-firstlogin that installs PRESET_GIT_HOME.
    w.git_home_ok = dry_run || demo || std::fs::read_to_string(firstlogin).is_ok_and(|t| t.contains("PRESET_GIT_HOME"));
    let mut app = App {
        w,
        screen: Screen::Check,
        back: Screen::User,
        from: Screen::User,
        error: String::new(),
        hostname: std::fs::read_to_string("/etc/hostname").map(|h| h.trim().to_string()).unwrap_or_default(),
        pal: palette(linux, light_background(linux)),
        late: LateReply::new(match REPLY_PENDING.load(Ordering::SeqCst) {
            x if x == Tail::Osc as u8 => Tail::Osc,
            x if x == Tail::OscEsc as u8 => Tail::OscEsc,
            x if x == Tail::Da1 as u8 => Tail::Da1,
            x if x == Tail::Idle as u8 => Tail::Idle,
            _ => Tail::None,
        }),
        g: glyphs(),
        lookup: None,
        inflight: None,
        setting: 0,
        edit_before: String::new(),
        pick: 0,
        pick_sel: 0,
        search: String::new(),
        wifi_sel: 0,
        wifi_password: String::new(),
        wifi_busy: false,
        wifi_status: String::new(),
        apply: Apply::Running,
        progress: 0.0,
        step_text: "",
        log: vec![],
        apply_rx: None,
        skipped: None,
        gh_note: None,
        restart_offer: false,
        preset_path: preset_path.into(),
        firstlogin: firstlogin.into(),
        console,
        english: false,
        font_file: None,
        start: Instant::now(),
        redraw: false,
        relanguage: false,
        demo: demo.then_some(0),
        run_config: false,
        notice: String::new(),
        inst: Inst::Choose,
        inst_sel: 0,
        inst_rows: vec![],
        inst_devs: vec![],
        inst_typed: String::new(),
        inst_error: String::new(),
        inst_rx: None,
        inst_secs: 0,
        crypt: 0,
        crypt_pass: String::new(),
        crypt_pass2: String::new(),
        crypt_login: true,
        crypt_key: false,
        touch_login: false,
        recovery: None,
        recovery_missing: false,
        sticks: vec![],
        sticks_at: None,
        stick_msg: String::new(),
        stick_done: false,
        exit: None,
    };
    // Kernel messages on the console would scroll the screen: only emergencies show.
    let _restore = Restore { printk: std::fs::read_to_string("/proc/sys/kernel/printk").ok(), palette: linux, font: console };
    if !demo {
        let _ = std::fs::write("/proc/sys/kernel/printk", "1");
        app.w.start_check(false);
        if !app.w.desk_now.is_empty() {
            wizard::spawn_desktops(&app.w.tx);
        }
        wizard::spawn_kernels(&app.w.tx);
    } else {
        app.demo_state(0);
    }
    // SAFETY: the handler only stores into an atomic.
    unsafe {
        nix::libc::signal(nix::libc::SIGTERM, on_signal as nix::libc::sighandler_t);
        nix::libc::signal(nix::libc::SIGHUP, on_signal as nix::libc::sighandler_t);
    }
    let Ok(mut term) = ratatui::try_init() else {
        // Raw mode can be on already: the fallback needs a normal terminal.
        ratatui::restore();
        return 1;
    };
    let mut screen = app.screen;
    let mut locale = String::new();
    let mut last_ip = Instant::now();
    let mut last_check = Instant::now();
    // A stop signal came during a copy: the wizard ends after the copy.
    let mut stop_after_copy = false;
    let code = loop {
        if QUIT.load(Ordering::SeqCst) && app.inst_rx.is_some() {
            // The copy continues, and the screen shows its progress.
            stop_after_copy = true;
        } else if QUIT.load(Ordering::SeqCst) {
            if stop_after_copy {
                break 0;
            }
            // A running setup ends first. Otherwise, check who requested the stop.
            if app.apply_rx.is_some() {
                break app.wait_for_setup();
            }
            if let Some(holder) = takeover_tty(Path::new(TAKEOVER), &tty) {
                app.notice = fill(&tr("The setup continues on {}."), &[&holder]);
                let _ = term.clear();
                let _ = term.draw(|f| app.draw(f));
                std::thread::sleep(Duration::from_secs(3));
                break TAKEN;
            }
            break 1;
        }
        // The language follows the locale. On the Linux console, the font follows the language.
        if app.w.locale.value != locale || app.relanguage {
            locale = app.w.locale.value.clone();
            app.relanguage = false;
            app.language(font);
        }
        if app.run_config {
            app.run_config = false;
            ratatui::restore();
            let _ = Command::new("armbian-config").status();
            match ratatui::try_init() {
                Ok(t) => term = t,
                Err(_) => break 0,
            }
            app.redraw = true;
        }
        // A new screen draws the whole screen.
        if app.screen != screen || app.redraw {
            screen = app.screen;
            app.redraw = false;
            let _ = term.clear();
        }
        if term.draw(|f| app.draw(f)).is_err() {
            break app.wait_for_setup();
        }
        // Wait here, not in crossterm: on a terminal that hung up, crossterm reads end of
        // file again and again and never returns. Then no signal ends the wizard.
        match wait_input(120) {
            Input::Gone => {
                // The restore at the end writes errors to stderr, the dead terminal: a
                // failed write panics.
                if let Ok(null) = std::fs::OpenOptions::new().write(true).open("/dev/null") {
                    use std::os::fd::AsRawFd;
                    // SAFETY: dup2 of an open descriptor onto stderr.
                    unsafe { nix::libc::dup2(null.as_raw_fd(), 2) };
                }
                break app.wait_for_setup();
            }
            Input::None => {}
            // All events: crossterm keeps the rest of a read (a paste) for the next calls.
            // A hangup between the calls must not reach crossterm.
            Input::Ready => {
                // An Enter queued behind a step change acts on a step that the user did not
                // see, e.g. it skips the passphrase prompt: drop it. Typed text stays.
                let step = (app.screen, app.inst);
                loop {
                    match event::poll(Duration::ZERO) {
                        Ok(true) => match event::read() {
                            Ok(Event::Key(k)) => {
                                for k in app.late.filter(k) {
                                    if k.code == KeyCode::Enter && (app.screen, app.inst) != step {
                                        continue;
                                    }
                                    if k.kind != KeyEventKind::Release {
                                        app.key(k);
                                    }
                                }
                            }
                            // SIGWINCH: everything draws again.
                            Ok(Event::Resize(..)) => app.redraw = true,
                            Ok(_) => {}
                            Err(_) => break,
                        },
                        _ => break,
                    }
                    if wait_input(0) == Input::Gone {
                        break;
                    }
                }
            }
        }
        if let Some(k) = app.late.flush() {
            app.key(k);
        }
        if app.demo.is_none() {
            while let Ok(msg) = rx.try_recv() {
                app.handle(msg);
            }
            app.apply_messages();
            app.install_messages();
            app.poll_sticks();
            if last_ip.elapsed() >= Duration::from_secs(3) {
                last_ip = Instant::now();
                // A "@user" lookup needs the network.
                if app.w.set_ip(wizard::ip_addresses()) {
                    app.lookup = app.w.git_changed();
                }
            }
            if last_check.elapsed() >= Duration::from_secs(5) {
                last_check = Instant::now();
                if matches!(app.screen, Screen::WifiList | Screen::WifiPass) && !app.wifi_busy {
                    app.w.start_check(true);
                }
            }
        }
        // fbcon loads its default font again when it takes the screen back from Plymouth,
        // also after the wizard set its font: the console then has more columns. Set it again.
        if let Some((file, cols)) = app.font_file.clone() {
            if terminal::size().is_ok_and(|(c, _)| c > cols + 2) && setfont(&[&file]) {
                app.redraw = true;
            }
        }
        if let Some(code) = app.exit {
            break code;
        }
    };
    ratatui::restore();
    // The Linux console keeps the screen from before the wizard (boot messages), and
    // getty does not clear it (--noclear): the next login prompt starts on a clean screen.
    if console {
        print!("\x1b[H\x1b[2J");
        let _ = std::io::Write::flush(&mut std::io::stdout());
    }
    code
}

/// The console settings that the wizard changes, put back at its end: also after an
/// error, a panic or a signal.
struct Restore {
    printk: Option<String>,
    palette: bool,
    font: bool,
}

impl Drop for Restore {
    fn drop(&mut self) {
        if self.palette {
            // The palette of the Linux console as before.
            print!("\x1b]R");
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }
        if self.font {
            restore_font();
        }
        if let Some(level) = self.printk.as_deref().and_then(|p| p.split_whitespace().next()) {
            let _ = std::fs::write("/proc/sys/kernel/printk", level);
        }
    }
}

/// The console font before the wizard. The wizard puts it back at the end.
const SAVED_FONT: &str = "/run/armbian-firstrun-gui.font";

fn setfont(args: &[&str]) -> bool {
    Command::new("setfont").args(args).stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// The pixels of the Linux console. With more than one screen the framebuffer is as large
/// as the largest one ("virtual_size"), but the console uses only what all of them show:
/// 800x1080 with an 800x1280 panel, a 1920x1080 and a 2560x1440 monitor.
fn console_size() -> Option<(u32, u32)> {
    let read = |name: &str| std::fs::read_to_string(format!("/sys/class/graphics/fb0/{name}")).unwrap_or_default();
    let (w, h) = read("virtual_size").trim().split_once(',').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))?;
    Some(shown_mode(&read("modes")).map_or((w, h), |(sw, sh)| (w.min(sw), h.min(sh))))
}

/// The first line of the "modes" of a framebuffer: "U:800x1080p-0" is 800x1080.
fn shown_mode(modes: &str) -> Option<(u32, u32)> {
    let (w, rest) = modes.lines().next()?.split_once(':')?.1.split_once('x')?;
    let h = rest.split(|c: char| !c.is_ascii_digit()).next()?;
    Some((w.parse().ok()?, h.parse().ok()?)).filter(|&(w, h)| w > 0 && h > 0)
}

/// A Linux console on a large screen: a larger font, for about 110 to 130 columns.
/// Fonts of console-setup (Terminus). Returns the font without its character set, for
/// example "TerminusBold24x12". None: no larger font for this screen.
fn bigger_font() -> Option<&'static str> {
    let (w, h) = console_size()?;
    const FONTS: [(u32, u32, &str); 5] =
        [(16, 32, "TerminusBold32x16"), (14, 28, "TerminusBold28x14"), (12, 24, "TerminusBold24x12"), (11, 22, "TerminusBold22x11"), (10, 20, "TerminusBold20x10")];
    let Some(&(_, _, name)) = FONTS.iter().find(|(fw, fh, _)| w / fw >= 110 && h / fh >= 30) else { return None };
    // Lat15 has 256 characters: the console keeps its 16 colors. Uni2 has 512: 8 colors.
    let file = ["Lat15", "Uni2"].iter().map(|set| format!("/usr/share/consolefonts/{set}-{name}.psf.gz")).find(|f| std::path::Path::new(f).exists());
    // Save the font for the end. Some consoles cannot read it back (KDFONTOP: ENOSYS):
    // the end then loads the font of console-setup.
    let file = file?;
    let file = font_with_half_blocks(&file).unwrap_or(file);
    let _ = std::fs::remove_file(SAVED_FONT);
    setfont(&["-O", SAVED_FONT]);
    // With deferred takeover, fbcon owns the console only after the first text: the font
    // may fail now. The main loop loads it again until the console has its columns.
    setfont(&[&file]);
    Some(name)
}

/// A copy of a PSF2 console font in /run with the half blocks ▀ and ▄ of the logo, in
/// place of two box-drawing glyphs that the wizard does not use. None: the font as it is.
fn font_with_half_blocks(file: &str) -> Option<String> {
    let mut d = Command::new("gzip").args(["-dc", file]).output().ok()?.stdout;
    if d.len() < 32 || d[..4] != [0x72, 0xb5, 0x4a, 0x86] {
        return None;
    }
    let u = |d: &[u8], i: usize| u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as usize;
    let (hs, flags, n, cs, h, w) = (u(&d, 8), u(&d, 12), u(&d, 16), u(&d, 20), u(&d, 24), u(&d, 28));
    if flags & 1 == 0 || d.len() < hs + n * cs {
        return None;
    }
    // The unicode table: per glyph, its characters (UTF-8), then 0xFE and sequences, then 0xFF.
    let table = d.split_off(hs + n * cs);
    let mut entries: Vec<Vec<u8>> = table.split(|&b| b == 0xFF).map(|e| e.to_vec()).collect();
    entries.truncate(n);
    if entries.len() < n {
        return None;
    }
    let chars = |e: &[u8]| -> Vec<char> { String::from_utf8_lossy(e.split(|&b| b == 0xFE).next().unwrap_or(&[])).chars().collect() };
    // One glyph often stands for many box-drawing characters (┼ and ╬ share one): two
    // different glyphs.
    let mut free: Vec<usize> = ['╬', '╩', '╦', '╪', '╫', '╧', '╨', '╤', '╥'].iter().filter_map(|c| entries.iter().position(|e| chars(e).contains(c))).collect();
    free.dedup();
    free.sort_unstable();
    free.dedup();
    let (top, bottom) = (*free.first()?, *free.get(1)?);
    let row = w.div_ceil(8);
    let full: Vec<u8> = (0..row).map(|i| if (i + 1) * 8 <= w { 0xFF } else { 0xFFu8 << (8 - (w - i * 8)) }).collect();
    let empty = vec![0; row];
    for (glyph, upper) in [(top, true), (bottom, false)] {
        let g = &mut d[hs + glyph * cs..hs + (glyph + 1) * cs];
        for y in 0..h {
            let on = if upper { y < h / 2 } else { y >= h / 2 };
            g[y * row..(y + 1) * row].copy_from_slice(if on { &full } else { &empty });
        }
    }
    entries[top] = "▀".as_bytes().to_vec();
    entries[bottom] = "▄".as_bytes().to_vec();
    for e in entries {
        d.extend_from_slice(&e);
        d.push(0xFF);
    }
    let name = std::path::Path::new(file).file_name()?.to_string_lossy().trim_end_matches(".gz").to_string();
    let out = format!("/run/armbian-firstrun-gui-{name}");
    std::fs::write(&out, d).ok()?;
    Some(out)
}

/// The console character set for a language. Lat15 keeps 16 colors (256 characters).
/// None: the console has no font for the language (Chinese, Japanese, Korean).
fn charset(lang: &str) -> Option<&'static str> {
    match lang.split('_').next().unwrap_or("") {
        "pl" | "cs" | "sk" | "sl" | "hr" | "hu" | "ro" => Some("Lat2"),
        "ru" | "uk" => Some("CyrSlav"),
        "zh" | "ja" | "ko" => None,
        _ => Some("Lat15"),
    }
}

/// The console font from before the wizard, else the one of console-setup.
fn restore_font() {
    let saved = std::fs::metadata(SAVED_FONT).is_ok_and(|m| m.len() > 0) && setfont(&[SAVED_FONT]);
    if !saved {
        let _ = Command::new("setupcon").args(["-f", "--force"]).stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let _ = std::fs::remove_file(SAVED_FONT);
}

/// A serial line has no size: ask the terminal, else use 80x24.
fn size_serial_line() {
    if terminal::size().is_ok_and(|(c, r)| c > 0 && r > 0) {
        return;
    }
    let _ = terminal::enable_raw_mode();
    let mut out = std::io::stdout();
    let _ = execute!(out, cursor::SavePosition, cursor::MoveTo(998, 998));
    let pos = cursor::position();
    let _ = execute!(out, cursor::RestorePosition);
    let _ = terminal::disable_raw_mode();
    let (cols, rows) = match pos {
        Ok((x, y)) if x >= 39 && y >= 9 => (x + 1, y + 1),
        _ => (80, 24),
    };
    let _ = Command::new("stty").args(["rows", &rows.to_string(), "cols", &cols.to_string()]).stdin(Stdio::inherit()).status();
}

/// Lines of at most `w` columns, broken at spaces (or hard in a long word).
fn wrap(text: &str, w: usize) -> Vec<String> {
    let w = w.max(8);
    let mut out = vec![];
    let mut cur = String::new();
    for word in text.split(' ') {
        let add = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if add.width() <= w {
            cur = add;
            continue;
        }
        if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        // A word longer than the line.
        let mut rest = word.to_string();
        while rest.width() > w {
            let mut used = 0;
            let cut = rest.char_indices().find(|(_, c)| {
                used += unicode_width::UnicodeWidthChar::width(*c).unwrap_or(0);
                used > w
            });
            let i = cut.map_or(rest.len(), |(i, _)| i);
            out.push(rest[..i].to_string());
            rest = rest[i..].to_string();
        }
        cur = rest;
    }
    out.push(cur);
    out
}

fn width(spans: &[Span]) -> usize {
    spans.iter().map(|s| s.content.width()).sum()
}

impl App {
    fn st(&self, c: Color) -> Style {
        Style::default().fg(c)
    }

    /// Use the language of the locale. The Linux console shows English when it has no
    /// font for the language, and loads the character set of the language else.
    fn language(&mut self, font: Option<&str>) {
        let lang = crate::i18n::language_of(&self.w.locale.value).unwrap_or("");
        let set = charset(lang);
        // The console shows the language only with a font of its character set: without
        // one (no font for the script, or the file is missing), English.
        let size = font.unwrap_or("Fixed16");
        let font_file = set.map(|set| format!("/usr/share/consolefonts/{set}-{size}.psf.gz"));
        let no_font = self.console && !font_file.as_deref().is_some_and(|f| std::path::Path::new(f).exists());
        if self.english || no_font {
            crate::i18n::set("");
        } else {
            crate::i18n::set(&self.w.locale.value);
        }
        // The keyboard list sorts by the new names: the highlighted layout stays highlighted.
        let picking = self.screen == Screen::Pick && self.pick == 2;
        let highlighted = if picking { self.w.kb.shown.get(self.pick_sel).map(|&i| self.w.kb.all[i].value.clone()) } else { None };
        self.w.relabel_keyboards();
        if picking {
            self.pick_sel = highlighted
                .and_then(|id| self.w.kb.shown.iter().position(|&i| self.w.kb.all[i].value == id))
                .unwrap_or_else(|| usize::try_from(self.w.kb.current()).unwrap_or(0));
        }
        // The console font must show the language: without a larger font, the 8x16 font of
        // its character set.
        let font = Some(size);
        if let (true, Some(font), Some(file)) = (self.console, font, font_file) {
            if std::path::Path::new(&file).exists() {
                let file = font_with_half_blocks(&file).unwrap_or(file);
                // It can fail before fbcon owns the console: the main loop tries again.
                setfont(&[&file]);
                // "TerminusBold24x12": 12 pixels wide.
                let fw: u16 = font.rsplit('x').next().and_then(|n| n.parse().ok()).unwrap_or(8);
                let w = console_size().and_then(|(w, _)| u16::try_from(w).ok()).unwrap_or(0);
                self.font_file = Some((file, w / fw.max(1)));
            }
        }
        self.redraw = true;
    }

    /// The language that F2 selects, in that language. None: no switch.
    fn switch_label(&self) -> Option<String> {
        let detected = crate::i18n::language_of(&self.w.locale.value).unwrap_or("");
        // The console cannot show this language: English only.
        if detected.is_empty() || (self.console && charset(detected).is_none()) {
            return None;
        }
        Some(if self.english { crate::i18n::native_name(detected) } else { "English" }.to_lowercase())
    }

    fn settings(&self) -> Vec<Setting> {
        let mut v = vec![Setting::Shell, Setting::Language, Setting::TimeZone, Setting::Keyboard];
        // An image with a desktop: switch to another one at setup. Not on a live ISO.
        if self.w.desk.all.len() > 1 && !crate::clone::live() {
            v.extend([Setting::Desktop, Setting::Tier]);
        }
        // A git account filled the name and the username: they can change here.
        if self.w.git_result.is_some() {
            v.extend([Setting::RealName, Setting::Username]);
            if self.w.git.keys > 0 {
                v.push(Setting::Keys);
            }
            if !self.w.git.dotfiles_url.is_empty() {
                v.push(Setting::Dotfiles);
            }
        }
        v.push(Setting::RootSsh);
        // With the GitHub sign-in on offer: push from this device, or only sign commits.
        if self.w.signin_offered() {
            v.push(Setting::GhPush);
        }
        v
    }

    fn net(&self) -> Option<&crate::wifi::Net> {
        self.w.wifi_nets.get(self.wifi_sel)
    }

    fn goto(&mut self, screen: Screen) {
        self.screen = screen;
        self.error.clear();
        // The detected keyboard is used at once: the passwords are typed with it.
        if matches!(screen, Screen::User | Screen::WifiList) {
            self.keyboard_now();
        }
        if screen == Screen::WifiList && self.w.wifi_nets.is_empty() {
            self.scan();
        }
    }

    fn scan(&mut self) {
        let Some(iface) = self.w.wifi_iface.clone() else { return };
        self.wifi_busy = true;
        self.wifi_status = tr("Searching for networks").replace('…', self.g.more);
        wizard::spawn_scan(&self.w.tx, iface);
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Checked { id, online, loc, quiet } => {
                let page = match self.screen {
                    Screen::Check => PAGE_CHECK,
                    Screen::WifiList | Screen::WifiPass => PAGE_WIFI,
                    Screen::Apply | Screen::Done | Screen::Install => PAGE_APPLY,
                    _ => PAGE_ACCOUNT,
                };
                match self.w.checked(page, id, online, loc, quiet) {
                    Some(PAGE_WIFI) if page != PAGE_WIFI => self.goto(Screen::WifiList),
                    // Not during Connect: its result decides the next screen.
                    Some(PAGE_ACCOUNT) if page == PAGE_WIFI && self.wifi_busy => {}
                    Some(PAGE_ACCOUNT) if page != PAGE_ACCOUNT => self.goto(Screen::User),
                    // The location came late on the account screens: the screen stays.
                    Some(_) => {
                        self.keyboard_now();
                    }
                    None => {}
                }
            }
            Msg::Scanned(r) => {
                self.wifi_busy = false;
                match r {
                    Ok(nets) => {
                        self.wifi_status = if nets.is_empty() { tr("No networks found.") } else { String::new() };
                        // The selected network stays, with its password. Another one: no password.
                        let ssid = self.net().map(|n| n.ssid.clone());
                        let same = ssid.and_then(|s| nets.iter().position(|n| n.ssid == s));
                        self.w.wifi_nets = nets;
                        self.wifi_sel = same.unwrap_or(0);
                        if same.is_none() {
                            self.wifi_password.clear();
                        }
                    }
                    Err(e) => {
                        self.wifi_status.clear();
                        self.error = e;
                    }
                }
            }
            Msg::Connected(Ok(())) => {
                self.wifi_busy = false;
                self.wifi_status.clear();
                if matches!(self.screen, Screen::WifiList | Screen::WifiPass) {
                    self.goto(Screen::User);
                }
                if !self.w.dry_run {
                    // The location comes later and fills the values that the user did not change.
                    self.w.set_ip(wizard::ip_addresses());
                    self.w.start_check(false);
                    self.lookup = self.w.git_changed();
                }
            }
            Msg::Connected(Err(e)) => {
                self.wifi_busy = false;
                self.wifi_status.clear();
                self.error = e;
            }
            Msg::Git { acc, result } => {
                if self.inflight.as_ref() == Some(&acc) {
                    self.inflight = None;
                }
                self.w.git_answer(acc, result);
            }
            Msg::Device { id, result } => self.w.signin_code(id, result),
            Msg::Desktops(found) => self.w.set_desktops(found),
            Msg::Kernels(found) => self.w.set_kernels(found),
            Msg::SignedIn { id, result } => {
                self.w.signin_done(id, result);
                // Signed in: back to the username, which shows the account.
                if self.screen == Screen::SignIn && self.w.signed_in().is_some() {
                    self.goto(Screen::User);
                }
            }
        }
    }

    /// The terminal failed, or a signal came. A running setup must end first: its result
    /// is the exit code. Before the setup: 1, the text prompts.
    fn wait_for_setup(&mut self) -> i32 {
        // The terminal failed during a copy: the copy ends first. The setup is complete then.
        if let Some(rx) = self.inst_rx.take() {
            while rx.recv().is_ok() {}
            return 0;
        }
        let Some(rx) = self.apply_rx.take() else { return 1 };
        while let Ok(m) = rx.recv() {
            if let ApplyMsg::End(r) = m {
                return if r == Ok(true) { 0 } else { 1 };
            }
        }
        1
    }

    fn apply_messages(&mut self) {
        let Some(rx) = &self.apply_rx else { return };
        let mut end = None;
        while let Ok(m) = rx.try_recv() {
            match m {
                // The touch is over: its line goes.
                ApplyMsg::Line(_, l) if l.is_empty() => {
                    if self.step_text == TOUCH_GITHUB {
                        self.step_text = "";
                    }
                }
                ApplyMsg::Line(p, l) => {
                    self.progress = p;
                    if let Some(step) = wizard::setup_step(&l) {
                        self.step_text = step;
                    }
                    self.log.push(l);
                }
                ApplyMsg::Skipped(s) => self.skipped = Some(s),
                ApplyMsg::Note(s) => self.gh_note = Some(s),
                ApplyMsg::End(r) => end = Some(r),
            }
        }
        // The new kernel starts after a restart: Done offers it.
        if matches!(end, Some(Ok(true))) && !self.w.dry_run {
            self.restart_offer = self.w.kernel_choice().is_some_and(|b| wizard::kernel_installed(&b));
        }
        match end {
            // The account is ready, GitHub is not, or the kernel changed: Done shows why and
            // waits for Enter.
            Some(Ok(true)) if self.skipped.is_some() || self.gh_note.is_some() || self.restart_offer => {
                self.progress = 1.0;
                self.apply = Apply::Done;
                self.goto(Screen::Done);
            }
            Some(Ok(true)) => {
                // The setup is complete: the wizard ends, and tty1 shows the login prompt.
                // With another drive for a copy, the user chooses first.
                self.progress = 1.0;
                self.apply = Apply::Done;
                if clone::copies().is_empty() {
                    self.exit = Some(0);
                } else {
                    self.install_start();
                }
            }
            Some(Ok(false)) => self.apply = Apply::Failed,
            Some(Err(e)) => {
                self.log.push(e);
                self.apply = Apply::Failed;
            }
            None => return,
        }
        self.apply_rx = None;
    }

    /// Install: copy this system to another drive, or keep running from this media.
    fn install_start(&mut self) {
        // A live ISO keeps nothing: row 0 says so.
        let keep = if clone::live() { tr("Changes are lost at power-off.") } else { clone::source_label() };
        self.inst_rows = std::iter::once(keep).chain(clone::copies().iter().map(|t| t.label.clone())).collect();
        self.inst_devs = std::iter::once(String::new()).chain(clone::copies().iter().map(|t| t.dev.clone())).collect();
        self.inst = Inst::Choose;
        self.inst_sel = 0;
        self.inst_typed.clear();
        self.inst_error.clear();
        self.progress = 0.0;
        self.goto(Screen::Install);
    }

    fn install_messages(&mut self) {
        let Some(rx) = &self.inst_rx else { return };
        let mut end = None;
        while let Ok(m) = rx.try_recv() {
            match m {
                CloneMsg::Progress(p) => self.progress = p,
                CloneMsg::End(r) => end = Some(r),
                CloneMsg::Scanned => {
                    self.inst_rx = None;
                    self.install_start();
                    return;
                }
            }
        }
        match end {
            Some(Ok(secs)) => {
                self.progress = 1.0;
                self.inst_secs = secs;
                self.recovery = clone::take_recovery();
                self.recovery_missing = self.crypt_key && self.recovery.is_none();
                self.inst = Inst::Copied;
            }
            Some(Err(e)) => {
                // A failed install: its recovery key does not stay in /run.
                let _ = clone::take_recovery();
                self.inst_error = fill(&tr("The copy failed: {}"), &[&e]);
                self.inst = Inst::Choose;
            }
            None => return,
        }
        self.inst_rx = None;
    }

    /// After a security key install: the USB sticks for the recovery key file, every 2 s.
    fn poll_sticks(&mut self) {
        if self.inst != Inst::Copied || self.recovery.is_none() || self.stick_done {
            return;
        }
        if self.sticks_at.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.sticks_at = Some(Instant::now());
        self.sticks = clone::recovery_sticks();
    }

    /// The encryption choices of a live install: a security key only while one is plugged in.
    fn crypt_opts(&self) -> Vec<String> {
        let mut o = vec![tr("no encryption"), tr("passphrase")];
        let key = clone::copies().into_iter().find(|t| t.dev == self.inst_dev()).is_some_and(|t| t.adv.as_ref().is_some_and(|a| a.key));
        if key && clone::key_present() {
            o.push(tr("FIDO security key (YubiKey)"));
        }
        o
    }

    /// Start the copy or install of the chosen row with `c`.
    fn start_copy(&mut self, c: clone::Choice) {
        let dev = self.inst_dev();
        let Some(t) = clone::copies().into_iter().find(|t| t.dev == dev).cloned() else { return };
        self.error.clear();
        self.inst_error.clear();
        // A live ISO: the copy takes the kernel request to the installed system.
        let mut kern = None;
        if clone::live() && !self.w.dry_run {
            kern = self.w.kernel_choice();
            if let Err(e) = wizard::kernel_request(kern.as_deref()) {
                // The Confirm screen shows self.error.
                self.error = fill(&tr("The kernel choice cannot be saved: {}"), &[&e.to_string()]);
                self.inst = Inst::Confirm;
                return;
            }
        }
        self.crypt_key = c.security_key;
        self.touch_login = !c.login_user.is_empty();
        // The passphrases do not stay in memory longer than needed.
        self.crypt_pass.clear();
        self.crypt_pass2.clear();
        self.recovery = None;
        self.recovery_missing = false;
        self.sticks.clear();
        self.sticks_at = None;
        self.stick_msg.clear();
        self.stick_done = false;
        self.inst = Inst::Copying;
        // No percentage yet: "preparing the copy" until the first one.
        self.progress = -1.0;
        let (tx, rx) = channel();
        self.inst_rx = Some(rx);
        std::thread::spawn(move || {
            if let Some(b) = kern {
                wizard::kernel_download(&b);
            }
            let p = tx.clone();
            let r = clone::run(&t, &c, move |x| {
                let _ = p.send(CloneMsg::Progress(x));
            });
            let _ = tx.send(CloneMsg::End(r));
        });
    }

    /// The encrypted install: the choice of the Crypt steps.
    fn start_crypt(&mut self) {
        let key = self.crypt == 2;
        let user = if key && self.crypt_login && !self.w.dry_run { self.w.form.username.clone() } else { String::new() };
        let c = clone::Choice { encrypt: true, passphrase: if key { String::new() } else { self.crypt_pass.clone() }, security_key: key, login_user: user, ..clone::Choice::default() };
        self.start_copy(c);
    }

    fn key_install(&mut self, k: KeyEvent) {
        match self.inst {
            Inst::Choose => match k.code {
                KeyCode::Up => self.inst_sel = self.inst_sel.saturating_sub(1),
                KeyCode::Down => self.inst_sel = (self.inst_sel + 1).min(self.inst_rows.len().saturating_sub(1)),
                KeyCode::Enter if self.inst_sel == 0 => {
                    clone::keep();
                    self.exit = Some(0);
                }
                KeyCode::Enter => {
                    self.inst_typed.clear();
                    self.error.clear();
                    self.inst = Inst::Confirm;
                }
                _ => {}
            },
            Inst::Confirm => match k.code {
                KeyCode::Esc => {
                    self.error.clear();
                    self.inst = Inst::Choose;
                }
                KeyCode::Enter if self.inst_typed.trim() == "yes" => {
                    let dev = self.inst_dev();
                    let Some(t) = clone::copies().into_iter().find(|t| t.dev == dev).cloned() else { return };
                    self.error.clear();
                    // A copy that needs u-boot in SPI: the second confirmation.
                    if t.spi {
                        self.inst = Inst::Spi;
                    // A live install that armbian-install can encrypt: the encryption step.
                    } else if clone::live() && t.adv.as_ref().is_some_and(|a| a.crypt) {
                        self.crypt = 0;
                        self.crypt_login = true;
                        self.inst = Inst::Crypt;
                    } else {
                        self.start_copy(clone::Choice::default());
                    }
                }
                KeyCode::Enter => self.error = tr("Type yes to erase the drive."),
                _ => {
                    if Self::type_into(&mut self.inst_typed, &k) {
                        self.error.clear();
                    }
                }
            },
            Inst::Spi => match k.code {
                KeyCode::Esc => self.inst = Inst::Confirm,
                // The copy arguments add --spi for this drive.
                KeyCode::Enter => self.start_copy(clone::Choice::default()),
                _ => {}
            },
            Inst::Crypt => {
                let n = self.crypt_opts().len();
                match k.code {
                    KeyCode::Left => self.crypt = (self.crypt + n - 1) % n,
                    KeyCode::Right => self.crypt = (self.crypt + 1) % n,
                    KeyCode::Esc => self.inst = Inst::Confirm,
                    KeyCode::Enter => match {
                        // The key went away: the shown choice is the one that counts.
                        self.crypt = self.crypt.min(n - 1);
                        self.crypt
                    } {
                        0 => self.start_copy(clone::Choice::default()),
                        1 => {
                            self.crypt_pass.clear();
                            self.crypt_pass2.clear();
                            self.error.clear();
                            self.inst = Inst::CryptPass;
                        }
                        _ => self.inst = Inst::CryptLogin,
                    },
                    _ => {}
                }
            }
            Inst::CryptPass => match k.code {
                KeyCode::Esc => {
                    self.error.clear();
                    self.inst = Inst::Crypt;
                }
                // Empty: a key file unlocks the root, as in the GUI.
                KeyCode::Enter if self.crypt_pass.is_empty() => {
                    self.error.clear();
                    self.start_crypt();
                }
                KeyCode::Enter => {
                    self.error.clear();
                    self.inst = Inst::CryptPass2;
                }
                _ => {
                    if Self::type_into(&mut self.crypt_pass, &k) {
                        self.error.clear();
                    }
                }
            },
            Inst::CryptPass2 => match k.code {
                KeyCode::Esc => {
                    self.crypt_pass2.clear();
                    self.error.clear();
                    self.inst = Inst::CryptPass;
                }
                KeyCode::Enter if self.crypt_pass2 == self.crypt_pass => self.start_crypt(),
                KeyCode::Enter => {
                    self.crypt_pass2.clear();
                    self.error = tr("The passphrases are not the same.");
                }
                _ => {
                    if Self::type_into(&mut self.crypt_pass2, &k) {
                        self.error.clear();
                    }
                }
            },
            Inst::CryptLogin => match k.code {
                KeyCode::Left | KeyCode::Right => self.crypt_login = !self.crypt_login,
                KeyCode::Esc => self.inst = Inst::Crypt,
                KeyCode::Enter => self.start_crypt(),
                _ => {}
            },
            Inst::Copying => {}
            Inst::Copied => match k.code {
                KeyCode::Char('w') if self.recovery.is_some() && !self.stick_done && !self.sticks.is_empty() => {
                    let (key, uuid) = self.recovery.clone().unwrap_or_default();
                    let (label, dev) = self.sticks[0].clone();
                    match clone::write_recovery_stick(&key, &uuid, &dev) {
                        Ok(_) => {
                            self.stick_done = true;
                            self.stick_msg = fill(&tr("{} has the recovery key file. With the stick plugged in, Armbian starts without the security key. Keep the stick away from this device."), &[&label]);
                        }
                        Err(e) => self.stick_msg = fill(&tr("The recovery key file was not written: {}"), &[&e]),
                    }
                }
                // A recovery key on the screen: p powers off, not Enter. A YubiKey types its OTP
                // and Enter at a stray touch. Its OTP has the modhex letters only: no p, no w.
                KeyCode::Char('p') if off_key(self.recovery.is_some(), self.recovery_missing) == Some(KeyCode::Char('p')) => {
                    let _ = clone::poweroff();
                }
                // No recovery key: install again.
                KeyCode::Enter if self.recovery_missing => {
                    self.recovery_missing = false;
                    self.crypt_key = false;
                    // The scan takes time: "preparing the install" until the new list.
                    self.inst = Inst::Copying;
                    self.progress = -1.0;
                    let (tx, rx) = channel();
                    self.inst_rx = Some(rx);
                    std::thread::spawn(move || {
                        clone::retry();
                        let _ = tx.send(CloneMsg::Scanned);
                    });
                }
                KeyCode::Enter if off_key(self.recovery.is_some(), self.recovery_missing) == Some(KeyCode::Enter) => {
                    let _ = clone::poweroff();
                }
                _ => {}
            },
        }
    }

    /// The device of the chosen row, "/dev/nvme0n1".
    fn inst_dev(&self) -> String {
        self.inst_devs.get(self.inst_sel).cloned().unwrap_or_default()
    }

    // Input.

    fn key(&mut self, k: KeyEvent) {
        if k.code == KeyCode::F(2) && self.switch_label().is_some() {
            self.english = !self.english;
            // A message in the old language would stay: the hint shows again.
            self.error.clear();
            self.relanguage = true;
            return;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && k.code == KeyCode::Char('l') {
            self.redraw = true;
            return;
        }
        if ctrl && matches!(k.code, KeyCode::Char('c') | KeyCode::Char('d')) {
            // The setup runs: it must finish.
            if self.screen == Screen::Install {
                // The setup is complete: Ctrl-C keeps this media, but never stops a copy.
                // The demo changes nothing on the system.
                if self.inst != Inst::Copying {
                    if self.demo.is_none() {
                        clone::keep();
                    }
                    self.exit = Some(0);
                }
            } else if self.screen != Screen::Apply || !matches!(self.apply, Apply::Running) {
                self.exit = Some(1);
            }
            return;
        }
        if let Some(i) = self.demo {
            match k.code {
                KeyCode::Right | KeyCode::Char('n') | KeyCode::Char(' ') | KeyCode::Enter => self.demo_state(i + 1),
                KeyCode::Left | KeyCode::Char('p') | KeyCode::Backspace => self.demo_state(i.saturating_sub(1)),
                KeyCode::Char('q') | KeyCode::Esc => self.exit = Some(0),
                _ => {}
            }
            return;
        }
        match self.screen {
            Screen::User => self.key_user(k),
            Screen::Pass => self.key_pass(k),
            Screen::Confirm => self.key_confirm(k),
            Screen::Kernel => self.key_kernel(k),
            Screen::SignIn => self.key_signin(k),
            Screen::Customize => self.key_customize(k),
            Screen::Edit(f) => self.key_edit(f, k),
            Screen::Pick => self.key_pick(k),
            Screen::WifiList => self.key_wifi(k),
            Screen::WifiPass => self.key_wifi_pass(k),
            Screen::Apply => {
                // A failed dry run: 2, apart from 1 that asks for the text setup.
                if k.code == KeyCode::Enter && matches!(self.apply, Apply::Failed) {
                    self.exit = Some(if self.w.dry_run { 2 } else { 1 });
                }
            }
            Screen::Install => self.key_install(k),
            Screen::Done if self.restart_offer => match k.code {
                KeyCode::Enter => {
                    wizard::reboot();
                    self.exit = Some(0);
                }
                // Later: the wizard ends as without the offer.
                KeyCode::Esc => {
                    self.restart_offer = false;
                    if clone::copies().is_empty() {
                        self.exit = Some(0);
                    } else {
                        self.install_start();
                    }
                }
                _ => {}
            },
            Screen::Done => match k.code {
                // The GitHub warning is read: the copy is offered next, if any.
                KeyCode::Enter if !self.w.dry_run && !clone::copies().is_empty() => self.install_start(),
                KeyCode::Enter => self.exit = Some(0),
                KeyCode::Char('c') if !self.w.dry_run => self.run_config = true,
                _ => {}
            },
            Screen::Check => {}
        }
    }

    /// Typing into a text: characters, Backspace, Ctrl-U. True: the text changed.
    fn type_into(t: &mut String, k: &KeyEvent) -> bool {
        match k.code {
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                t.clear();
                true
            }
            // Serial terminals send Delete or Ctrl-H for the erase key. The text ends at
            // the cursor: both delete the last character, as Backspace does.
            KeyCode::Char('h') if k.modifiers.contains(KeyModifiers::CONTROL) => t.pop().is_some(),
            KeyCode::Delete => t.pop().is_some(),
            KeyCode::Char(c) if !k.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => {
                t.push(c);
                true
            }
            KeyCode::Backspace => t.pop().is_some(),
            _ => false,
        }
    }

    fn customize(&mut self) {
        self.back = self.screen;
        self.from = self.screen;
        self.setting = 0;
        self.goto(Screen::Customize);
    }

    fn key_user(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => self.user_enter(),
            KeyCode::Tab => self.customize(),
            KeyCode::F(3) if self.w.signin_offered() => self.signin(),
            _ => {
                let mut t = self.w.form.account.clone();
                if Self::type_into(&mut t, &k) {
                    self.error.clear();
                    // "@user" is looked up on Enter: the account waits here.
                    self.lookup = self.w.account_edited(&t);
                    self.inflight = None;
                }
            }
        }
    }

    /// Enter on the username: "@user" is looked up first, then the next Enter goes on.
    fn user_enter(&mut self) {
        self.error.clear();
        if self.w.is_git() && self.w.git_result.is_none() {
            if self.inflight.is_none() {
                if let Some(acc) = self.lookup.clone() {
                    self.inflight = Some(acc.clone());
                    wizard::spawn_lookup(&self.w.tx, acc);
                }
            }
            return;
        }
        match self.w.check_account() {
            Ok(()) => self.goto(Screen::Pass),
            Err(e) => self.error = e,
        }
    }

    /// Start the GitHub sign-in: a code to enter on another device.
    fn signin(&mut self) {
        if let Some((id, cancel)) = self.w.signin_start() {
            wizard::spawn_signin(&self.w.tx, id, cancel, self.w.form.gh_push);
            self.goto(Screen::SignIn);
        }
    }

    fn key_signin(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter if matches!(self.w.signin, SignIn::Failed(_)) => self.signin(),
            KeyCode::Esc => {
                self.w.signin_stop();
                self.goto(Screen::User);
            }
            _ => {}
        }
    }

    fn key_pass(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => {
                if self.w.form.password.is_empty() {
                    self.error = tr("Enter a password.");
                } else {
                    self.w.form.password2.clear();
                    self.goto(Screen::Confirm);
                }
            }
            KeyCode::Esc => self.goto(Screen::User),
            KeyCode::Tab => self.customize(),
            _ => {
                if Self::type_into(&mut self.w.form.password, &k) {
                    self.error.clear();
                }
            }
        }
    }

    fn key_confirm(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => {
                if self.w.form.password2 != self.w.form.password {
                    self.w.form.password2.clear();
                    self.error = tr("the passwords do not match");
                } else if self.kernel_step() {
                    self.goto(Screen::Kernel);
                } else {
                    self.apply();
                }
            }
            KeyCode::Esc => self.goto(Screen::Pass),
            KeyCode::Tab => self.customize(),
            _ => {
                if Self::type_into(&mut self.w.form.password2, &k) {
                    self.error.clear();
                }
            }
        }
    }

    /// The kernel step: another branch exists. On a live ISO, the installed system gets it.
    fn kernel_step(&self) -> bool {
        self.w.kernel_offer()
    }

    fn key_kernel(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Left => self.w.step_kernel(-1),
            KeyCode::Right => self.w.step_kernel(1),
            KeyCode::Enter => self.apply(),
            KeyCode::Esc => self.goto(Screen::Confirm),
            KeyCode::Tab => self.customize(),
            _ => {}
        }
    }

    fn key_customize(&mut self, k: KeyEvent) {
        let rows = self.settings();
        match k.code {
            KeyCode::Up => self.setting = self.setting.saturating_sub(1),
            KeyCode::Down => self.setting = (self.setting + 1).min(rows.len() - 1),
            // Back to the screen that opened Customize (a list on the way sets `back`).
            KeyCode::Esc | KeyCode::Tab => self.goto(self.from),
            KeyCode::Enter => match rows[self.setting.min(rows.len() - 1)] {
                Setting::Shell => {
                    if self.w.has_zsh {
                        self.w.form.shell = if self.w.form.shell == "zsh" { "bash".into() } else { "zsh".into() };
                    }
                }
                Setting::TimeZone => self.open_pick(0, Screen::Customize),
                Setting::Language => self.open_pick(1, Screen::Customize),
                Setting::Keyboard => self.open_pick(2, Screen::Customize),
                Setting::Desktop => self.open_pick(3, Screen::Customize),
                Setting::Tier => self.w.next_tier(),
                Setting::RealName => {
                    self.edit_before = self.w.form.realname.clone();
                    self.goto(Screen::Edit(EditField::RealName));
                }
                Setting::Username => {
                    self.edit_before = self.w.form.username.clone();
                    self.goto(Screen::Edit(EditField::Username));
                }
                Setting::Keys => self.w.form.import_keys = !self.w.form.import_keys,
                Setting::Dotfiles => self.w.form.import_dotfiles = !self.w.form.import_dotfiles,
                Setting::RootSsh => self.w.form.root_ssh_key_only = !self.w.form.root_ssh_key_only,
                Setting::GhPush => {
                    // A new sign-in: its code shows at once.
                    if let Some((id, cancel)) = self.w.set_gh_push(!self.w.form.gh_push) {
                        wizard::spawn_signin(&self.w.tx, id, cancel, self.w.form.gh_push);
                        self.goto(Screen::SignIn);
                    }
                }
            },
            _ => {}
        }
    }

    fn key_edit(&mut self, f: EditField, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => {
                if f == EditField::Username {
                    if let Some(e) = wizard::username_error(&self.w.form.username) {
                        self.error = tr(e);
                        return;
                    }
                }
                self.goto(Screen::Customize);
            }
            KeyCode::Esc => {
                let before = std::mem::take(&mut self.edit_before);
                match f {
                    EditField::RealName => self.w.form.realname = before,
                    EditField::Username => self.w.form.username = before,
                }
                self.goto(Screen::Customize);
            }
            _ => {
                let mut t = match f {
                    EditField::RealName => self.w.form.realname.clone(),
                    EditField::Username => self.w.form.username.clone(),
                };
                if Self::type_into(&mut t, &k) {
                    self.error.clear();
                    match f {
                        EditField::RealName => self.w.realname_edited(&t),
                        EditField::Username => self.w.username_edited(&t),
                    }
                }
            }
        }
    }

    fn open_pick(&mut self, n: usize, back: Screen) {
        self.w.region_open();
        self.pick = n;
        self.back = back;
        self.search.clear();
        self.w.list(n).filter("");
        self.pick_sel = usize::try_from(self.w.list(n).current()).unwrap_or(0);
        self.goto(Screen::Pick);
    }

    fn key_pick(&mut self, k: KeyEvent) {
        let n = self.w.list(self.pick).shown.len();
        match k.code {
            KeyCode::Up => self.pick_sel = self.pick_sel.saturating_sub(1),
            KeyCode::Down => self.pick_sel = (self.pick_sel + 1).min(n.saturating_sub(1)),
            KeyCode::PageUp => self.pick_sel = self.pick_sel.saturating_sub(10),
            KeyCode::PageDown => self.pick_sel = (self.pick_sel + 10).min(n.saturating_sub(1)),
            KeyCode::Esc => {
                self.w.region_cancel();
                self.goto(self.back);
            }
            KeyCode::Enter => {
                let (pick, sel) = (self.pick, self.pick_sel as i32);
                if n > 0 {
                    self.w.pick(pick, sel);
                }
                self.w.region_done(self.back == Screen::WifiList);
                self.w.region_closed();
                // A keyboard that the console cannot load: the list stays open, with the
                // error. The selection is the active layout again; Esc keeps it.
                if pick == 2 && !self.keyboard_now() {
                    self.w.region_open();
                    self.pick_sel = usize::try_from(self.w.list(2).current()).unwrap_or(0);
                    return;
                }
                let back = self.back;
                self.goto(back);
            }
            _ => {
                if Self::type_into(&mut self.search, &k) {
                    let text = self.search.clone();
                    self.w.list(self.pick).filter(&text);
                    self.pick_sel = usize::try_from(self.w.list(self.pick).current()).unwrap_or(0);
                }
            }
        }
    }

    fn key_wifi(&mut self, k: KeyEvent) {
        let n = self.w.wifi_nets.len();
        match k.code {
            KeyCode::Up if self.wifi_sel > 0 && !self.wifi_busy => {
                self.wifi_sel -= 1;
                self.wifi_password.clear();
            }
            KeyCode::Down if self.wifi_sel + 1 < n && !self.wifi_busy => {
                self.wifi_sel += 1;
                self.wifi_password.clear();
            }
            KeyCode::Enter if !self.wifi_busy => {
                if self.net().is_some_and(|n| n.secure()) {
                    self.goto(Screen::WifiPass);
                } else {
                    self.connect();
                }
            }
            KeyCode::Char('r') if !self.wifi_busy => self.scan(),
            // The Wi-Fi password is typed with this keyboard. Not during Connect: its
            // result decides the next screen.
            KeyCode::Char('k') if !self.wifi_busy => self.open_pick(2, Screen::WifiList),
            KeyCode::Esc if !self.wifi_busy => self.goto(Screen::User),
            _ => {}
        }
    }

    fn key_wifi_pass(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Enter => self.connect(),
            KeyCode::Esc if !self.wifi_busy => self.goto(Screen::WifiList),
            _ => {
                if !self.wifi_busy && Self::type_into(&mut self.wifi_password, &k) {
                    self.error.clear();
                }
            }
        }
    }

    fn connect(&mut self) {
        if self.wifi_busy {
            return;
        }
        let (Some(iface), Some(net)) = (self.w.wifi_iface.clone(), self.net().cloned()) else { return };
        if net.secure() && self.wifi_password.is_empty() {
            self.error = tr("Enter the password of the network.");
            return;
        }
        self.error.clear();
        self.wifi_busy = true;
        self.wifi_status = fill(&tr("Connecting to {}"), &[&net.ssid]).replace('…', self.g.more);
        wizard::spawn_connect(&self.w.tx, iface, net, self.wifi_password.clone(), self.w.dry_run);
    }

    /// The keyboard of the Linux console follows the choice now: the passwords use it.
    /// armbian-firstlogin writes the same file again. A serial line uses the keyboard
    /// of the other side.
    /// False: the console cannot load the layout; the selection is the active one again.
    fn keyboard_now(&mut self) -> bool {
        if !self.console || self.w.dry_run || !self.w.layout_changed() {
            return true;
        }
        let (layout, variant) = self.w.kb_parts();
        let path = "/etc/default/keyboard";
        let old = std::fs::read_to_string(path).unwrap_or_else(|_| "XKBMODEL=\"pc105\"\nXKBOPTIONS=\"\"\nBACKSPACE=\"guess\"\n".into());
        let mut out: String = old.lines().filter(|l| !l.starts_with("XKBLAYOUT=") && !l.starts_with("XKBVARIANT=")).map(|l| format!("{l}\n")).collect();
        out.push_str(&format!("XKBLAYOUT=\"{layout}\"\nXKBVARIANT=\"{variant}\"\n"));
        if std::fs::write(path, out).is_ok() {
            let ok = Command::new("setupcon").args(["-k", "--force"]).stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::null()).status();
            if ok.is_ok_and(|s| s.success()) {
                self.w.active_kb = self.w.kb.value.clone();
                return true;
            }
            // The file as before: a later setupcon must not load the layout that failed.
            let _ = std::fs::write(path, &old);
        }
        self.error = fill(&tr("Cannot load the keyboard layout {}. The keyboard stays as it is."), &[&self.w.kb.label()]);
        // The selection as the keyboard is.
        self.w.kb.value = self.w.active_kb.clone();
        false
    }

    fn apply(&mut self) {
        if let Err(e) = self.w.check() {
            self.error = e;
            return;
        }
        self.error.clear();
        // A sign-in that did not end is not used.
        let signed = self.w.signed_in().cloned();
        if signed.is_none() {
            self.w.signin_stop();
        }
        if !self.w.dry_run {
            self.w.write_keys();
        }
        let mut vars = self.w.preset_vars();
        self.goto(Screen::Apply);
        self.log.clear();
        if self.w.dry_run {
            let out = wizard::DRY_RUN_OUT;
            if signed.is_some() {
                vars.push(("PRESET_GIT_HOME", github::BUNDLE.into()));
            }
            match wizard::write_preset(out, &vars) {
                Ok(()) => {
                    self.log.push(fill(&tr("Dry run. Written to {}:"), &[out]));
                    self.log.extend(wizard::dry_run_lines(&vars));
                    if let Some(g) = &signed {
                        self.log.push(fill(&tr("Not done in a dry run: add an SSH key of this device to the GitHub account {}."), &[&g.login]));
                    }
                }
                Err(e) => {
                    self.log.push(fill(&tr("Cannot write {}: {}"), &[out, &e.to_string()]));
                    self.apply = Apply::Failed;
                    return;
                }
            }
            self.progress = 1.0;
            self.apply = Apply::Done;
            self.goto(Screen::Done);
            return;
        }
        self.apply = Apply::Running;
        self.progress = 0.05;
        // Another console must not take over now.
        if let Ok(s) = std::fs::read_to_string(SESSION) {
            let _ = std::fs::write(SESSION, s.replace(" asking", " applying"));
        }
        let (tx, rx) = channel();
        self.apply_rx = Some(rx);
        let firstlogin = self.firstlogin.clone();
        let (preset, user, push) = (self.preset_path.clone(), self.w.form.username.clone(), self.w.form.gh_push);
        std::thread::spawn(move || {
            // A copy to another drive needs the small system: the wizard resizes later. The
            // drive scan can still run: wait here, not on the thread that draws.
            clone::wait_targets();
            if !clone::copies().is_empty() {
                vars.push((clone::DEFER_VAR, "1".into()));
            }
            if let Err(e) = wizard::write_preset(&preset, &vars) {
                let _ = tx.send(ApplyMsg::End(Err(fill(&tr("Cannot write {}: {}"), &[&preset, &e.to_string()]))));
                return;
            }
            // GitHub first: the SSH key of the device goes to the account, the files go to
            // PRESET_GIT_HOME for armbian-firstlogin. A failure does not stop the setup.
            if let Some(g) = signed {
                let t = tx.clone();
                let touch = move |on: bool| {
                    let text = if on { TOUCH_GITHUB } else { "" };
                    let _ = t.send(ApplyMsg::Line(0.05, text.to_string()));
                };
                let done = github::prepare(&g, &user, push, touch).and_then(|n| {
                    vars.push(("PRESET_GIT_HOME", github::BUNDLE.into()));
                    wizard::write_preset(&preset, &vars).map(|()| n).map_err(|e| e.to_string())
                });
                let done = match done {
                    Ok(Some(n)) => {
                        let _ = tx.send(ApplyMsg::Note(n));
                        Ok(())
                    }
                    Ok(None) => Ok(()),
                    Err(e) => Err(e),
                };
                if let Err(e) = done {
                    let text = fill(&tr("GitHub setup skipped: {}"), &[&e]);
                    let _ = tx.send(ApplyMsg::Line(0.05, text.clone()));
                    let _ = tx.send(ApplyMsg::Skipped(text));
                }
            }
            let r = wizard::run_firstlogin(&firstlogin, true, |p, l| {
                let _ = tx.send(ApplyMsg::Line(p, l.to_string()));
            });
            let _ = tx.send(ApplyMsg::End(r));
        });
    }

    // --demo: every screen and state with fake data. No setup, no network.

    fn demo_state(&mut self, i: usize) {
        const LAST: usize = 21;
        let i = i.min(LAST);
        self.demo = Some(i);
        self.error.clear();
        self.inflight = None;
        self.wifi_busy = false;
        self.wifi_status.clear();
        self.w.ip = "192.168.1.42".into();
        if self.hostname.is_empty() {
            self.hostname = "armbian".into();
        }
        let set_account = |app: &mut App, text: &str| {
            app.w.form.account.clear();
            app.lookup = app.w.account_edited(text);
        };
        let github = |app: &mut App, found: bool| {
            // The wizard keeps lookup results per account: the failure uses another one.
            set_account(app, if found { "@igorpecovnik" } else { "@nobody-here" });
            if let Some(acc) = app.lookup.clone() {
                let r = if found { git::Lookup::Found(git::Found { name: Some("Igor Pečovnik".into()), keys: 2, dotfiles: true, avatar: None, ..Default::default() }) } else { git::Lookup::NotFound };
                app.w.git_answer(acc, r);
            }
        };
        self.w.form.password.clear();
        self.w.form.password2.clear();
        self.w.signin_stop();
        self.skipped = None;
        self.gh_note = None;
        match i {
            0 => {
                self.start = Instant::now() - Duration::from_secs(5);
                self.screen = Screen::Check;
            }
            1 => {
                set_account(self, "");
                self.screen = Screen::User;
            }
            2 => {
                set_account(self, "Igor!");
                self.screen = Screen::User;
            }
            3 => {
                set_account(self, "@igorpecovnik");
                self.inflight = self.lookup.clone();
                self.screen = Screen::User;
            }
            4 => {
                github(self, true);
                self.screen = Screen::User;
            }
            5 | 6 => {
                github(self, true);
                let dev = github::DeviceCode { device_code: "demo".into(), user_code: "8F2C-41D7".into(), uri: "https://github.com/login/device".into(), interval: 5, expires_in: 900 };
                if let Some((id, _)) = self.w.signin_start() {
                    self.w.signin_code(id, Ok(dev));
                    if i == 6 {
                        let s = github::SignedIn { token: String::new(), login: "igorpecovnik".into(), name: Some("Igor Pečovnik".into()), email: String::new() };
                        self.w.signin_done(id, Ok(s));
                    }
                }
                self.screen = if i == 5 { Screen::SignIn } else { Screen::User };
            }
            7 => {
                github(self, false);
                self.screen = Screen::User;
            }
            8 => {
                github(self, true);
                self.w.form.password = "secret12".into();
                self.screen = Screen::Pass;
            }
            9 => {
                github(self, true);
                self.w.form.password = "secret12".into();
                self.error = tr("the passwords do not match");
                self.screen = Screen::Confirm;
            }
            10 => {
                github(self, true);
                self.from = Screen::User;
                self.back = Screen::User;
                self.setting = 1;
                self.screen = Screen::Customize;
            }
            11 => {
                self.pick = 0;
                self.search = "lju".into();
                self.w.list(0).filter("lju");
                self.pick_sel = 0;
                self.back = Screen::Customize;
                self.screen = Screen::Pick;
            }
            12 => {
                self.w.list(0).filter("");
                self.w.wifi_nets = vec![
                    crate::wifi::Net { ssid: "Armbian-Test".into(), signal: 82, auth: crate::wifi::Auth::Psk },
                    crate::wifi::Net { ssid: "Cafe".into(), signal: 54, auth: crate::wifi::Auth::Open },
                    crate::wifi::Net { ssid: "Neighbour 5G".into(), signal: 31, auth: crate::wifi::Auth::Sae },
                ];
                self.wifi_sel = 0;
                self.screen = Screen::WifiList;
            }
            13 => {
                self.wifi_password = "armbian1".into();
                self.wifi_busy = true;
                self.wifi_status = fill(&tr("Connecting to {}"), &["Armbian-Test"]).replace('…', self.g.more);
                self.screen = Screen::WifiPass;
            }
            14 => {
                github(self, true);
                self.apply = Apply::Running;
                self.progress = 0.6;
                self.step_text = n_("Setting the language");
                self.screen = Screen::Apply;
            }
            16 => {
                github(self, true);
                self.apply = Apply::Done;
                self.skipped = Some(fill(&tr("GitHub setup skipped: {}"), &["GitHub did not add the SSH key (HTTP 422): key is already in use"]));
                self.screen = Screen::Done;
            }
            // Install: choose, confirm, SPI write, copying, copied.
            17..=21 => {
                self.apply = Apply::Done;
                self.inst_rows = vec!["/dev/sda · 16.0 GB".into(), "Samsung SSD 980 · 500 GB · /dev/nvme0n1".into(), "eMMC · 31.3 GB · /dev/mmcblk0".into()];
                self.inst_devs = vec![String::new(), "/dev/nvme0n1".into(), "/dev/mmcblk0".into()];
                self.inst_sel = 1;
                self.inst_error.clear();
                self.inst_typed = if i == 18 { "ye".into() } else { String::new() };
                self.inst = [Inst::Choose, Inst::Confirm, Inst::Spi, Inst::Copying, Inst::Copied][i - 17];
                self.progress = if i == 20 { 0.45 } else { 1.0 };
                self.screen = Screen::Install;
            }
            _ => {
                github(self, true);
                self.apply = Apply::Done;
                self.screen = Screen::Done;
            }
        }
        self.redraw = true;
    }

    // Drawing.

    /// The step in the header. Customize and its lists show the step they came from.
    fn step(&self) -> Option<String> {
        let screen = match self.screen {
            Screen::Customize | Screen::Edit(_) | Screen::Pick => self.from,
            s => s,
        };
        match screen {
            _ if self.kernel_step() => match screen {
                Screen::User | Screen::SignIn => Some("1/4".into()),
                Screen::Pass => Some("2/4".into()),
                Screen::Confirm => Some("3/4".into()),
                Screen::Kernel | Screen::Apply => Some("4/4".into()),
                _ => None,
            },
            Screen::User | Screen::SignIn => Some("1/3".into()),
            Screen::Pass => Some("2/3".into()),
            Screen::Confirm | Screen::Apply => Some("3/3".into()),
            _ => None,
        }
    }

    /// The defaults line: zsh · sl_SI.UTF-8 · Europe/Ljubljana · si.
    fn defaults(&self) -> String {
        let shell = if self.w.has_zsh && self.w.form.shell == "zsh" { "zsh" } else { "bash" };
        // The first layout only: /etc/default/keyboard can list more ("si,us").
        let kb = self.w.kb.value.split(',').next().unwrap_or("").split(':').next().unwrap_or("");
        [shell, &self.w.locale.value, &self.w.tz.value, kb].join(&format!(" {} ", self.g.dot))
    }

    /// Key hints: the key in normal text, the action dim, 3 spaces between the pairs.
    fn hints(&self) -> Vec<Span<'static>> {
        let pairs: Vec<(String, String)> = match self.screen {
            _ if !self.notice.is_empty() => vec![],
            _ if self.demo.is_some() => vec![("n".into(), tr("next")), ("p".into(), tr("back")), ("q".into(), tr("quit"))],
            Screen::User => {
                let mut v = vec![("enter".into(), tr("next")), ("tab".into(), tr("customize"))];
                if self.w.signin_offered() && self.w.signed_in().is_none() {
                    v.push(("f3".into(), tr("sign in to GitHub")));
                }
                if let Some(l) = self.switch_label() {
                    v.push(("f2".into(), l));
                }
                v
            }
            Screen::SignIn if matches!(self.w.signin, SignIn::Failed(_)) => vec![("enter".into(), tr("try again")), ("esc".into(), tr("back"))],
            Screen::SignIn => vec![("esc".into(), tr("cancel"))],
            Screen::Pass => vec![("enter".into(), tr("next")), ("esc".into(), tr("back"))],
            Screen::Confirm if self.kernel_step() => vec![("enter".into(), tr("next")), ("esc".into(), tr("back"))],
            Screen::Confirm => vec![("enter".into(), tr("finish")), ("esc".into(), tr("back"))],
            Screen::Kernel => vec![(self.g.leftright.into(), tr("change")), ("enter".into(), tr("finish")), ("esc".into(), tr("back"))],
            Screen::Customize => vec![(self.g.updown.into(), tr("choose")), ("enter".into(), tr("change")), ("esc".into(), tr("back"))],
            Screen::Pick => vec![(self.g.updown.into(), tr("choose")), ("enter".into(), tr("select")), ("esc".into(), tr("back"))],
            Screen::Edit(_) => vec![("enter".into(), tr("save")), ("esc".into(), tr("back"))],
            Screen::WifiList => vec![
                (self.g.updown.into(), tr("choose")),
                ("enter".into(), tr("connect")),
                ("r".into(), tr("scan")),
                ("k".into(), tr("keyboard")),
                ("esc".into(), tr("skip")),
            ],
            Screen::WifiPass => vec![("enter".into(), tr("connect")), ("esc".into(), tr("back"))],
            Screen::Apply if matches!(self.apply, Apply::Failed) => vec![("enter".into(), tr("text setup"))],
            Screen::Done if self.restart_offer => vec![("enter".into(), tr("restart now")), ("esc".into(), tr("later"))],
            Screen::Done if !self.w.dry_run => vec![("enter".into(), tr("login")), ("c".into(), "armbian-config".into())],
            Screen::Done => vec![("enter".into(), tr("finish"))],
            Screen::Install => match self.inst {
                Inst::Choose => vec![(self.g.updown.into(), tr("choose")), ("enter".into(), tr("select"))],
                Inst::Confirm => {
                    // A live install that can be encrypted: the encryption step comes first.
                    let t = clone::copies().into_iter().find(|t| t.dev == self.inst_dev());
                    let crypt = clone::live() && t.is_some_and(|t| t.adv.as_ref().is_some_and(|a| a.crypt));
                    // A copy with the SPI write: its confirmation comes next.
                    let spi = t.is_some_and(|t| t.spi);
                    let enter = if crypt || spi { tr("next") } else if clone::live() { tr("erase and install") } else { tr("erase and copy") };
                    vec![("enter".into(), enter), ("esc".into(), tr("back"))]
                }
                Inst::Spi => vec![("enter".into(), tr("erase and copy")), ("esc".into(), tr("back"))],
                Inst::Crypt => vec![(self.g.leftright.into(), tr("change")), ("enter".into(), tr("next")), ("esc".into(), tr("back"))],
                // Empty passphrase: Enter starts the install.
                Inst::CryptPass if self.crypt_pass.is_empty() => vec![("enter".into(), tr("erase and install")), ("esc".into(), tr("back"))],
                Inst::CryptPass | Inst::CryptPass2 => vec![("enter".into(), tr("next")), ("esc".into(), tr("back"))],
                Inst::CryptLogin => vec![(self.g.leftright.into(), tr("change")), ("enter".into(), tr("erase and install")), ("esc".into(), tr("back"))],
                Inst::Copying => vec![],
                Inst::Copied if self.recovery.is_some() => {
                    let mut h = vec![];
                    if !self.stick_done && !self.sticks.is_empty() {
                        h.push(("w".into(), tr("write the key file to the USB stick")));
                    }
                    h.push(("p".into(), tr("I wrote it down, power off")));
                    h
                }
                Inst::Copied if self.recovery_missing => vec![("enter".into(), tr("install again"))],
                Inst::Copied => vec![("enter".into(), tr("power off"))],
            },
            _ => vec![],
        };
        let mut out = vec![];
        for (i, (key, action)) in pairs.into_iter().enumerate() {
            if i > 0 {
                out.push(Span::raw("   "));
            }
            out.push(Span::styled(key, self.st(self.pal.dim)));
            out.push(Span::styled(format!(" {action}"), self.st(self.pal.faint)));
        }
        out
    }

    /// The input line: an accent prompt, the value and a block cursor in the accent color.
    fn input(&self, value: &str, masked: bool, max: usize) -> Vec<Span<'static>> {
        let shown = if masked { vec![self.g.bullet; value.chars().count()].join(" ") } else { value.to_string() };
        // A long value shows its end.
        let room = max.saturating_sub(4);
        let mut shown_tail = shown.clone();
        while shown_tail.width() > room {
            shown_tail.remove(0);
        }
        let mut v = vec![Span::styled(format!("{} ", self.g.prompt), self.st(self.pal.accent)), Span::styled(shown_tail, self.st(self.pal.bright))];
        if !shown.is_empty() && masked {
            v.push(Span::raw(" "));
        }
        v.push(Span::styled(" ", Style::default().fg(self.pal.accent).add_modifier(Modifier::REVERSED)));
        v
    }

    /// Centered lines of one style, wrapped to `max` columns.
    fn para(&self, text: &str, color: Color, max: usize) -> Vec<Vec<Span<'static>>> {
        wrap(text, max).into_iter().map(|l| vec![Span::styled(l, self.st(color))]).collect()
    }

    /// The hint under the input: red with an error, green after success, else dim.
    fn hint_line(&self, text: &str, color: Color, max: usize, block: &mut Vec<Option<Vec<Span<'static>>>>) {
        block.push(None);
        for l in self.para(text, color, max) {
            block.push(Some(l));
        }
    }

    /// The lines of the middle of the screen. None: an empty line.
    /// `room`: the rows of the middle. Lists and the first screen fit into it.
    fn block(&self, max: usize, room: usize) -> Vec<Option<Vec<Span<'static>>>> {
        let p = self.pal;
        let mut b: Vec<Option<Vec<Span<'static>>>> = vec![];
        let more = self.g.more;
        if !self.notice.is_empty() {
            return self.para(&self.notice, p.text, max).into_iter().map(Some).collect();
        }
        match self.screen {
            Screen::Check => {
                // A short check shows nothing: the screen would only flash.
                if self.start.elapsed() >= Duration::from_millis(1500) {
                    b.extend(self.para(&tr("Checking the network").replace('…', more), p.dim, max).into_iter().map(Some));
                }
            }
            Screen::User => {
                // The logo where it fits, else the welcome line.
                let logo_w = self.g.logo.iter().map(|l| l.width()).max().unwrap_or(0);
                if logo_w <= max {
                    for l in self.g.logo {
                        b.push(Some(vec![Span::styled(format!("{l:<logo_w$}"), self.st(p.logo))]));
                    }
                    b.push(None);
                } else {
                    b.extend(self.para(&tr("Welcome to Armbian."), p.bright, max).into_iter().map(Some));
                }
                b.push(None);
                // The direction: dim, with "@name" in normal text.
                let token = tr("@name");
                for l in wrap(&tr("Create a new account – or type @name and I look up your GitHub.").replace('–', self.g.dash), max) {
                    let mut spans = vec![];
                    let mut rest = l.as_str();
                    while let Some(i) = rest.find(&token) {
                        spans.push(Span::styled(rest[..i].to_string(), self.st(p.dim)));
                        spans.push(Span::styled(token.clone(), self.st(p.text)));
                        rest = &rest[i + token.len()..];
                    }
                    spans.push(Span::styled(rest.to_string(), self.st(p.dim)));
                    b.push(Some(spans));
                }
                b.push(None);
                b.push(None);
                b.push(Some(vec![Span::styled(tr("username"), self.st(p.dim))]));
                b.push(None);
                b.push(Some(self.input(&self.w.form.account, false, max)));
                let (text, color) = self.user_hint();
                self.hint_line(&text, color, max, &mut b);
            }
            Screen::SignIn => self.signin_block(max, room, &mut b),
            Screen::Pass => {
                b.push(Some(vec![Span::styled(fill(&tr("password for {}"), &[&self.w.form.username]), self.st(p.dim))]));
                b.push(None);
                b.push(Some(self.input(&self.w.form.password, true, max)));
                let (text, color) = if self.error.is_empty() { (tr("also for root"), p.dim) } else { (self.error.clone(), p.err) };
                self.hint_line(&text, color, max, &mut b);
            }
            Screen::Confirm => {
                b.push(Some(vec![Span::styled(tr("repeat the password"), self.st(p.dim))]));
                b.push(None);
                b.push(Some(self.input(&self.w.form.password2, true, max)));
                if !self.error.is_empty() {
                    self.hint_line(&self.error, p.err, max, &mut b);
                }
            }
            Screen::Kernel => {
                b.push(Some(vec![Span::styled(tr("kernel"), self.st(p.dim))]));
                b.push(None);
                let note = if self.w.kernel == self.w.kernel_now.branch { format!(" ({})", tr("installed")) } else { String::new() };
                b.push(Some(vec![Span::styled(format!("< {}{note} >", self.w.kernel_label()), self.st(p.bright))]));
                let detail = wizard::kernel_detail(&self.w.kernel);
                let text = if detail.is_empty() { String::new() } else { tr(detail) };
                self.hint_line(&text, p.dim, max, &mut b);
                if self.w.kernel != self.w.kernel_now.branch {
                    let text = if clone::live() { tr("Another kernel installs at the first start of the installed system.") } else { tr("Another kernel installs at setup and starts at the next restart.") };
                    self.hint_line(&text, p.dim, max, &mut b);
                }
            }
            Screen::Customize => {
                let rows = self.settings();
                let labels: Vec<String> = rows.iter().map(|s| self.setting_label(*s)).collect();
                let values: Vec<String> = rows.iter().map(|s| self.setting_value(*s)).collect();
                let lw = labels.iter().map(|l| l.width()).max().unwrap_or(0);
                let vw = values.iter().map(|v| v.width()).max().unwrap_or(0).min(max.saturating_sub(lw + 6));
                // A short screen: no empty rows, then a window around the selection.
                let n = rows.len();
                let gaps = 2 * n - 1 <= room;
                let win = if gaps { n } else { n.min(room.max(1)) };
                let at = self.setting.min(n - 1);
                let first = at.saturating_sub(win / 2).min(n - win);
                for (i, (l, v)) in labels.iter().zip(&values).enumerate().skip(first).take(win) {
                    let sel = i == at;
                    let mark = if sel { format!("{} ", self.g.prompt) } else { "  ".into() };
                    let mut val: String = v.clone();
                    while val.width() > vw {
                        val.pop();
                    }
                    b.push(Some(vec![
                        Span::styled(mark, self.st(p.accent)),
                        Span::styled(format!("{l:<lw$}   "), self.st(p.dim)),
                        Span::styled(format!("{val:<vw$}"), self.st(if sel { p.bright } else { p.text })),
                    ]));
                    if gaps && i + 1 < n {
                        b.push(None);
                    }
                }
            }
            Screen::Edit(f) => {
                let (label, value) = match f {
                    EditField::RealName => (tr("name"), &self.w.form.realname),
                    EditField::Username => (tr("local username"), &self.w.form.username),
                };
                b.push(Some(vec![Span::styled(label, self.st(p.dim))]));
                b.push(None);
                b.push(Some(self.input(value, false, max)));
                if !self.error.is_empty() {
                    self.hint_line(&self.error, p.err, max, &mut b);
                }
            }
            Screen::Pick => {
                let label = [tr("time zone"), tr("language"), tr("keyboard"), tr("desktop")][self.pick.min(3)].clone();
                b.push(Some(vec![Span::styled(label, self.st(p.dim))]));
                b.push(None);
                b.push(Some(self.input(&self.search, false, max)));
                b.push(None);
                let list = match self.pick {
                    0 => &self.w.tz,
                    1 => &self.w.locale,
                    3 => &self.w.desk,
                    _ => &self.w.kb,
                };
                let labels = list.rows();
                if labels.is_empty() {
                    b.push(Some(vec![Span::styled(tr("Nothing found."), self.st(p.dim))]));
                }
                // Seven rows around the selection.
                // Up to seven rows around the selection, in the rows left under the input.
                let win = room.saturating_sub(4).clamp(1, 7);
                let first = self.pick_sel.saturating_sub(win / 2).min(labels.len().saturating_sub(win));
                let lw = labels.iter().skip(first).take(win).map(|l| l.width()).max().unwrap_or(0).min(max.saturating_sub(2));
                for (i, l) in labels.iter().enumerate().skip(first).take(win) {
                    let sel = i == self.pick_sel;
                    let mut text = l.to_string();
                    while text.width() > lw {
                        text.pop();
                    }
                    b.push(Some(vec![
                        Span::styled(if sel { format!("{} ", self.g.prompt) } else { "  ".into() }, self.st(p.accent)),
                        Span::styled(format!("{text:<lw$}"), self.st(if sel { p.bright } else { p.text })),
                    ]));
                }
                if !self.error.is_empty() {
                    self.hint_line(&self.error, p.err, max, &mut b);
                }
            }
            Screen::WifiList => {
                b.push(Some(vec![Span::styled(tr("Wi-Fi network"), self.st(p.dim))]));
                b.push(None);
                let nets = &self.w.wifi_nets;
                let win = room.saturating_sub(4).clamp(1, 7);
                let first = self.wifi_sel.saturating_sub(win / 2).min(nets.len().saturating_sub(win));
                let sw = nets.iter().map(|n| n.ssid.width()).max().unwrap_or(0).min(max.saturating_sub(16));
                for (i, n) in nets.iter().enumerate().skip(first).take(win) {
                    let sel = i == self.wifi_sel;
                    let mut ssid = n.ssid.clone();
                    while ssid.width() > sw {
                        ssid.pop();
                    }
                    // All rows have one width: centered, they stay in line.
                    let open_w = format!(" {} {}", self.g.dot, tr("open")).width();
                    let open = if n.secure() { " ".repeat(open_w) } else { format!(" {} {}", self.g.dot, tr("open")) };
                    b.push(Some(vec![
                        Span::styled(if sel { format!("{} ", self.g.prompt) } else { "  ".into() }, self.st(p.accent)),
                        Span::styled(format!("{ssid:<sw$}"), self.st(if sel { p.bright } else { p.text })),
                        Span::styled(format!("  {:>3}%{open}", n.signal), self.st(p.dim)),
                    ]));
                }
                let (text, color) = if !self.error.is_empty() { (self.error.clone(), p.err) } else { (self.wifi_status.clone(), p.dim) };
                if !text.is_empty() {
                    self.hint_line(&text, color, max, &mut b);
                }
            }
            Screen::WifiPass => {
                let ssid = self.net().map(|n| n.ssid.clone()).unwrap_or_default();
                b.push(Some(vec![Span::styled(fill(&tr("password for {}"), &[&ssid]), self.st(p.dim))]));
                b.push(None);
                b.push(Some(self.input(&self.wifi_password, true, max)));
                let (text, color) = if !self.error.is_empty() { (self.error.clone(), p.err) } else { (self.wifi_status.clone(), p.dim) };
                if !text.is_empty() {
                    self.hint_line(&text, color, max, &mut b);
                }
            }
            Screen::Apply => match self.apply {
                Apply::Failed => {
                    b.push(Some(vec![Span::styled(tr("Setup failed"), self.st(p.err))]));
                    b.push(None);
                    for l in self.log.iter().rev().take(6).collect::<Vec<_>>().into_iter().rev() {
                        b.extend(self.para(l, p.dim, max).into_iter().map(Some));
                    }
                }
                _ => {
                    b.push(Some(vec![Span::styled(tr("setting up").replace('…', more), self.st(p.dim))]));
                    b.push(None);
                    let bw = (max / 2).clamp(10, 48);
                    let done = ((self.progress.clamp(0.0, 1.0)) * bw as f32) as usize;
                    b.push(Some(vec![
                        Span::styled(self.g.line.repeat(done), self.st(p.accent)),
                        Span::styled(self.g.line.repeat(bw - done), Style::default().fg(p.dim).add_modifier(Modifier::DIM)),
                    ]));
                    if !self.step_text.is_empty() {
                        b.push(None);
                        b.push(Some(vec![Span::styled(tr(self.step_text), self.st(p.dim))]));
                    }
                }
            },
            Screen::Done => {
                let user = &self.w.form.username;
                b.push(Some(vec![Span::styled(tr("ready"), self.st(p.dim))]));
                b.push(None);
                b.push(Some(vec![
                    Span::styled(user.clone(), Style::default().fg(p.bright).add_modifier(Modifier::BOLD)),
                    Span::styled("@", Style::default().fg(p.accent).add_modifier(Modifier::BOLD)),
                    Span::styled(self.hostname.clone(), Style::default().fg(p.bright).add_modifier(Modifier::BOLD)),
                ]));
                if let Some(ip) = self.w.ip.split(", ").next().filter(|i| !i.is_empty()) {
                    b.push(None);
                    b.push(Some(vec![Span::styled(format!("ssh {user}@{ip}"), self.st(p.dim))]));
                }
                if self.w.dry_run && self.demo.is_none() {
                    b.push(None);
                    b.extend(self.para(&tr("Dry run: nothing changed."), p.dim, max).into_iter().map(Some));
                }
                if self.restart_offer {
                    b.push(None);
                    b.extend(self.para(&tr("The new kernel starts after a restart."), p.text, max).into_iter().map(Some));
                }
                if let Some(n) = &self.gh_note {
                    b.push(None);
                    b.extend(self.para(n, p.text, max).into_iter().map(Some));
                }
                if let Some(s) = &self.skipped {
                    b.push(None);
                    b.extend(self.para(s, p.err, max).into_iter().map(Some));
                    b.push(None);
                    for line in github::later_steps().lines() {
                        b.extend(self.para(line, p.dim, max).into_iter().map(Some));
                    }
                }
            }
            Screen::Install => {
                let dev = self.inst_dev();
                match self.inst {
                    Inst::Choose => {
                        b.push(Some(vec![Span::styled(tr("install to another drive?"), self.st(p.dim))]));
                        b.push(None);
                        b.extend(self.para(&tr("Choose where this system runs."), p.text, max).into_iter().map(Some));
                        b.push(None);
                        // One width for all rows: the block centers as one column.
                        let live = clone::live();
                        let whats: Vec<String> = (0..self.inst_rows.len())
                            .map(|i| match (i, live) {
                                (0, true) => tr("try without installing"),
                                (0, false) => tr("keep running from this media"),
                                (_, true) => tr("install to"),
                                (_, false) => tr("copy to"),
                            })
                            .collect();
                        let lw = whats.iter().map(|w| w.width()).max().unwrap_or(0);
                        let rw = self.inst_rows.iter().map(|r| r.width()).max().unwrap_or(0).min(max.saturating_sub(lw + 5));
                        for (i, (row, what)) in self.inst_rows.iter().zip(&whats).enumerate() {
                            let sel = i == self.inst_sel;
                            let mark = if sel { format!("{} ", self.g.prompt) } else { "  ".into() };
                            let mut row = row.clone();
                            while row.width() > rw {
                                row.pop();
                            }
                            b.push(Some(vec![
                                Span::styled(mark, self.st(p.accent)),
                                Span::styled(format!("{what:<lw$}   "), self.st(p.dim)),
                                Span::styled(format!("{row:<rw$}"), self.st(if sel { p.bright } else { p.text })),
                            ]));
                        }
                        if !self.inst_error.is_empty() {
                            b.push(None);
                            for l in self.inst_error.lines() {
                                b.extend(self.para(l, p.err, max).into_iter().map(Some));
                            }
                        }
                    }
                    Inst::Confirm => {
                        b.extend(self.para(&fill(&tr("All partitions and all data on {} are lost."), &[&dev]), p.err, max).into_iter().map(Some));
                        b.push(None);
                        let about = if clone::live() {
                            let t = clone::copies().into_iter().find(|t| t.dev == dev);
                            let fs = t.map(clone::default_fs).unwrap_or("ext4");
                            if t.is_some_and(|t| t.adv.as_ref().is_some_and(|a| a.crypt)) {
                                fill(&tr("The install makes new partitions with a {} file system. The next step offers encryption."), &[fs])
                            } else {
                                fill(&tr("The install makes new partitions with a {} file system. For encryption or another file system, use armbian-install."), &[fs])
                            }
                        } else {
                            tr("The copy is this system as it is. For your own partitions, encryption or file system, keep running from this media and use armbian-install later.")
                        };
                        b.extend(self.para(&about, p.dim, max).into_iter().map(Some));
                        b.push(None);
                        b.push(Some(vec![Span::styled(fill(&tr("type yes to erase {}"), &[&dev]), self.st(p.dim))]));
                        b.push(None);
                        b.push(Some(self.input(&self.inst_typed, false, max)));
                        if !self.error.is_empty() {
                            self.hint_line(&self.error, p.err, max, &mut b);
                        }
                    }
                    Inst::Spi => {
                        b.push(Some(vec![Span::styled(tr("Write u-boot to the SPI flash"), self.st(p.bright))]));
                        b.push(None);
                        b.extend(self.para(&fill(&tr("The board starts from {} only this way. It replaces the bootloader in SPI."), &[&dev]), p.dim, max).into_iter().map(Some));
                    }
                    Inst::Crypt => {
                        b.push(Some(vec![Span::styled(tr("encryption"), self.st(p.dim))]));
                        b.push(None);
                        let opts = self.crypt_opts();
                        let at = self.crypt.min(opts.len() - 1);
                        b.push(Some(vec![Span::styled(format!("< {} >", opts[at]), self.st(p.bright))]));
                        let text = match at {
                            0 => tr("Anyone with the disk can read Armbian."),
                            1 => tr("A passphrase unlocks Armbian at each start."),
                            _ => tr("Touch the key at each start. A recovery key unlocks without it."),
                        };
                        self.hint_line(&text, p.dim, max, &mut b);
                    }
                    Inst::CryptPass | Inst::CryptPass2 => {
                        let (label, value) = if self.inst == Inst::CryptPass { (tr("passphrase"), &self.crypt_pass) } else { (tr("confirm passphrase"), &self.crypt_pass2) };
                        b.push(Some(vec![Span::styled(label, self.st(p.dim))]));
                        b.push(None);
                        b.push(Some(self.input(value, true, max)));
                        if !self.error.is_empty() {
                            self.hint_line(&self.error, p.err, max, &mut b);
                        } else {
                            let hint = if self.inst == Inst::CryptPass && self.crypt_pass.is_empty() { tr("key file, no protection") } else { tr("A passphrase unlocks Armbian at each start.") };
                            self.hint_line(&hint, p.dim, max, &mut b);
                        }
                    }
                    Inst::CryptLogin => {
                        b.push(Some(vec![Span::styled(tr("also log in with a touch?"), self.st(p.dim))]));
                        b.push(None);
                        let v = if self.crypt_login { tr("yes") } else { tr("no") };
                        b.push(Some(vec![Span::styled(format!("< {v} >"), self.st(p.bright))]));
                        self.hint_line(&tr("Login, lock screen and sudo: press Enter on an empty password, then touch the key."), p.dim, max, &mut b);
                    }
                    Inst::Copying | Inst::Copied => {
                        let live = clone::live();
                        let title = match (self.inst == Inst::Copied, self.progress < 0.0, live) {
                            (true, _, true) => tr("install complete"),
                            (true, _, false) => tr("copy complete"),
                            (false, true, true) => tr("preparing the install").replace('…', more),
                            (false, true, false) => tr("preparing the copy").replace('…', more),
                            (false, false, true) => fill(&tr("installing to {}"), &[&dev]).replace('…', more),
                            (false, false, false) => fill(&tr("copying to {}"), &[&dev]).replace('…', more),
                        };
                        b.push(Some(vec![Span::styled(title, self.st(p.dim))]));
                        b.push(None);
                        // The bar shows when the copy starts. An empty line keeps its place before.
                        if self.progress < 0.0 {
                            b.push(Some(vec![]));
                        } else {
                            let bw = (max / 2).clamp(10, 48);
                            let done = ((self.progress.clamp(0.0, 1.0)) * bw as f32) as usize;
                            b.push(Some(vec![
                                Span::styled(self.g.line.repeat(done), self.st(p.accent)),
                                Span::styled(self.g.line.repeat(bw - done), Style::default().fg(p.dim).add_modifier(Modifier::DIM)),
                            ]));
                        }
                        b.push(None);
                        let touch = if self.inst == Inst::Copying { clone::touch_text(self.touch_login) } else { None };
                        let note = if let Some(t) = touch {
                            t
                        } else if self.inst == Inst::Copying && self.progress < 0.0 && self.crypt_key {
                            tr("Touch the security key when it blinks. Do not power off.")
                        } else if self.inst == Inst::Copying && self.progress < 0.0 {
                            tr("Checking the drives and saving open files. Do not power off.")
                        } else if self.inst == Inst::Copying {
                            tr("Do not power off.")
                        } else {
                            let done = if clone::live() { tr("The install took {} s. Power off, remove the install media, then start the computer again.") } else { tr("The copy took {} s. Power off, remove the install media, then start the computer again.") };
                            fill(&done, &[&self.inst_secs.to_string()])
                        };
                        b.extend(self.para(&note, p.dim, max).into_iter().map(Some));
                        // A security key install: the recovery key, or the stick that has it.
                        if self.inst == Inst::Copied && self.recovery_missing {
                            b.push(None);
                            b.extend(self.para(&tr("The recovery key is missing. Without the security key, Armbian does not start. Install again."), p.err, max).into_iter().map(Some));
                        }
                        if self.inst == Inst::Copied {
                            if let Some((key, _)) = &self.recovery {
                                b.push(None);
                                // Also with a stick: a new stick needs the recovery key.
                                b.extend(self.para(&tr("Recovery key. Write it down and keep it safe: it unlocks Armbian without the security key. It is not shown again."), p.err, max).into_iter().map(Some));
                                b.push(None);
                                b.push(Some(vec![Span::styled(key.clone(), self.st(p.bright).add_modifier(Modifier::BOLD))]));
                                b.push(None);
                                let msg = if !self.stick_msg.is_empty() {
                                    self.stick_msg.clone()
                                } else if self.sticks.is_empty() {
                                    tr("Optional: plug in a USB stick with FAT or exFAT. It can keep a recovery key file.")
                                } else {
                                    fill(&tr("Write the recovery key file to {}"), &[&self.sticks[0].0])
                                };
                                let color = if self.stick_msg.is_empty() || self.stick_done { p.dim } else { p.err };
                                b.extend(self.para(&msg, color, max).into_iter().map(Some));
                                // After a failed write: the stick that w writes to now.
                                if !self.stick_msg.is_empty() && !self.stick_done && !self.sticks.is_empty() {
                                    let to = fill(&tr("Write the recovery key file to {}"), &[&self.sticks[0].0]);
                                    b.extend(self.para(&to, p.dim, max).into_iter().map(Some));
                                }
                            }
                        }
                    }
                }
            }
        }
        b
    }

    /// The GitHub sign-in: the page and the code, with a QR code of the page where it fits.
    fn signin_block(&self, max: usize, room: usize, b: &mut Vec<Option<Vec<Span<'static>>>>) {
        let p = self.pal;
        let login = self.w.git_result.as_ref().map(|(a, _)| a.user.clone()).unwrap_or_default();
        b.push(Some(vec![Span::styled(fill(&tr("sign in to GitHub as {}"), &[&login]), self.st(p.dim))]));
        b.push(None);
        let dev = match &self.w.signin {
            SignIn::Code(d) => d,
            SignIn::Failed(e) => {
                b.extend(self.para(e, p.err, max).into_iter().map(Some));
                return;
            }
            _ => {
                b.extend(self.para(&tr("Asking GitHub for a code").replace('…', self.g.more), p.dim, max).into_iter().map(Some));
                return;
            }
        };
        // The page without "https://": shorter to read and to type.
        let page = dev.uri.trim_start_matches("https://").to_string();
        let text: Vec<Vec<Span<'static>>> = vec![
            vec![Span::styled(tr("On a phone or a computer, open"), self.st(p.dim))],
            vec![Span::styled(page, self.st(p.bright))],
            vec![Span::styled(tr("and enter the code"), self.st(p.dim))],
            vec![],
            vec![Span::styled(dev.user_code.clone(), self.st(p.accent).add_modifier(Modifier::BOLD))],
            vec![],
            vec![Span::styled(tr("Waiting for GitHub").replace('…', self.g.more), self.st(p.faint))],
        ];
        let qr = if self.g.half_blocks { self.qr(&dev.uri) } else { vec![] };
        let qw = qr.first().map(|l| width(l)).unwrap_or(0);
        let tw = text.iter().map(|l| width(l)).max().unwrap_or(0);
        let gap = 4;
        // Beside the text where it is wide enough, under it where it is high enough,
        // else no QR code: the page and the code are enough.
        if !qr.is_empty() && qw + gap + tw <= max && qr.len() + 2 <= room {
            let top = qr.len().saturating_sub(text.len()) / 2;
            for (i, row) in qr.into_iter().enumerate() {
                let mut spans = row;
                spans.push(Span::raw(" ".repeat(gap)));
                let t = i.checked_sub(top).and_then(|j| text.get(j)).cloned().unwrap_or_default();
                let pad = tw - width(&t);
                spans.extend(t);
                spans.push(Span::raw(" ".repeat(pad)));
                b.push(Some(spans));
            }
        } else {
            let with_qr = !qr.is_empty() && qw <= max && qr.len() + text.len() + 3 <= room;
            for l in text {
                b.push(if l.is_empty() { None } else { Some(l) });
            }
            if with_qr {
                b.push(None);
                b.extend(qr.into_iter().map(Some));
            }
        }
    }

    /// A QR code in half blocks: two rows of modules on one line, dark on light, with a
    /// quiet zone of two modules. Empty when the text does not fit into a QR code.
    fn qr(&self, text: &str) -> Vec<Vec<Span<'static>>> {
        let Ok(code) = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::L) else { return vec![] };
        let (n, quiet) = (code.width(), 2usize);
        let colors = code.to_colors();
        let side = n + 2 * quiet;
        let dark = |x: usize, y: usize| {
            x >= quiet && y >= quiet && x < n + quiet && y < n + quiet && colors[(y - quiet) * n + (x - quiet)] == qrcode::Color::Dark
        };
        let style = Style::default().fg(self.pal.qr_dark).bg(self.pal.qr_light);
        (0..side.div_ceil(2))
            .map(|row| {
                let line: String = (0..side)
                    .map(|x| match (dark(x, 2 * row), dark(x, 2 * row + 1)) {
                        (true, true) => '█',
                        (true, false) => '▀',
                        (false, true) => '▄',
                        (false, false) => ' ',
                    })
                    .collect();
                vec![Span::styled(line, style)]
            })
            .collect()
    }

    /// The hint of the username: the GitHub result, an error, or the example.
    fn user_hint(&self) -> (String, Color) {
        let p = self.pal;
        let gv = &self.w.git;
        if !self.error.is_empty() {
            return (self.error.clone(), p.err);
        }
        if self.w.is_git() {
            if let Some(s) = self.w.signed_in() {
                let text = fill(&tr("signed in to GitHub as {} · user {}"), &[&s.login, &self.w.form.username]);
                return (format!("{} {}", self.g.check, text.replace('·', self.g.dot)), p.ok);
            }
            if let Some((acc, _)) = &self.w.git_result {
                let service = git::source_name(&acc.host);
                let text = if gv.keys > 0 {
                    fill(&trn("{n} key from {} · user {}", "{n} keys from {} · user {}", gv.keys as u64), &[&service, &self.w.form.username])
                } else {
                    fill(&tr("found on {} · user {}"), &[&service, &self.w.form.username])
                };
                return (format!("{} {}", self.g.check, text.replace('·', self.g.dot)), p.ok);
            }
            if self.inflight.is_some() {
                return (gv.title.replace('…', self.g.more), p.dim);
            }
            if gv.warn {
                return (gv.title.clone(), p.err);
            }
            if let Some(acc) = &self.lookup {
                return (fill(&tr("enter looks up the account on {}"), &[&git::source_name(&acc.host)]), p.dim);
            }
            return (gv.title.clone(), p.dim);
        }
        if !self.w.account_error.is_empty() {
            let text = if wizard::user_exists(&self.w.form.username) { self.w.account_error.clone() } else { tr("only lowercase letters, digits, - and _") };
            return (text, p.err);
        }
        (tr("e.g. linus · @torvalds").replace('·', self.g.dot), p.dim)
    }

    fn setting_label(&self, s: Setting) -> String {
        tr(match s {
            Setting::Shell => n_("shell"),
            Setting::Language => n_("language"),
            Setting::TimeZone => n_("time zone"),
            Setting::Keyboard => n_("keyboard"),
            Setting::RealName => n_("name"),
            Setting::Username => n_("local username"),
            Setting::Keys => n_("SSH keys"),
            Setting::Dotfiles => n_("dotfiles"),
            Setting::RootSsh => n_("disable root SSH password"),
            Setting::GhPush => n_("push from this device"),
            Setting::Desktop => n_("desktop"),
            Setting::Tier => n_("packages"),
        })
    }

    fn setting_value(&self, s: Setting) -> String {
        let f = &self.w.form;
        let yes = |b: bool| if b { tr("yes") } else { tr("no") };
        match s {
            Setting::Shell => if self.w.has_zsh && f.shell == "zsh" { "zsh" } else { "bash" }.into(),
            Setting::Language => self.w.locale.label(),
            Setting::TimeZone => self.w.tz.label(),
            Setting::Keyboard => self.w.kb.label(),
            Setting::RealName => wizard::realname_or_username(&f.realname, &f.username),
            Setting::Username => f.username.clone(),
            Setting::Keys => yes(f.import_keys),
            Setting::Dotfiles => yes(f.import_dotfiles),
            Setting::RootSsh => yes(f.root_ssh_key_only),
            Setting::GhPush => yes(f.gh_push),
            Setting::Desktop => self.w.desk.label(),
            Setting::Tier => wizard::tier_label(&self.w.tier),
        }
    }

    fn draw(&self, f: &mut Frame) {
        let area = f.area();
        let (w, h) = (area.width as usize, area.height as usize);
        let p = self.pal;
        if w < 60 || h < 16 {
            f.render_widget(Paragraph::new(tr("The terminal is too small: 60x16 or more.")), area);
            return;
        }
        let side: u16 = if w >= 160 { 4 } else { 2 };
        let line = |y: u16, x: u16, spans: Vec<Span<'static>>, f: &mut Frame| {
            let width = width(&spans) as u16;
            if x < area.width {
                f.render_widget(Paragraph::new(Line::from(spans)), Rect { x, y, width: width.min(area.width - x), height: 1 });
            }
        };
        // Header: the step (or a green check mark when done).
        let step = if !self.notice.is_empty() {
            None
        } else if matches!(self.screen, Screen::Done | Screen::Install) {
            Some(Span::styled(self.g.check.to_string(), self.st(p.ok)))
        } else {
            self.step().map(|s| Span::styled(s, self.st(p.faint)))
        };
        if let Some(s) = step {
            let sw = s.content.width() as u16;
            line(1, area.width - side - sw, vec![s], f);
        }
        // Footer: the defaults on the left, the keys on the right. Small screens drop the defaults.
        let fy = area.height - 2;
        let keys = self.hints();
        let kw = width(&keys) as u16;
        let show_defaults = self.notice.is_empty() && !matches!(self.screen, Screen::Customize | Screen::Done | Screen::Install | Screen::Check | Screen::Apply | Screen::Edit(_) | Screen::Pick) && w >= 80 && h >= 24;
        if show_defaults {
            let d = self.defaults();
            if d.width() as u16 + kw + 2 * side + 3 <= area.width {
                line(fy, side, vec![Span::styled(d, self.st(p.faint))], f);
            }
        }
        if kw > 0 {
            line(fy, area.width.saturating_sub(side + kw), keys, f);
        }
        // The middle: centered both ways between the header and the footer.
        let max = w.saturating_sub(2 * side as usize);
        let room = h.saturating_sub(6);
        let mut block = self.block(max, room);
        // A short screen: no empty rows, then the input first (the end of the block).
        if block.len() > room {
            block.retain(|l| l.is_some());
        }
        if block.len() > room {
            block.drain(..block.len() - room);
        }
        let shown: Vec<_> = block.into_iter().take(room).collect();
        let top = 3 + (room.saturating_sub(shown.len())) / 2;
        for (i, l) in shown.into_iter().enumerate() {
            if let Some(spans) = l {
                let lw = width(&spans);
                let x = (w.saturating_sub(lw)) / 2;
                line((top + i) as u16, x as u16, spans, f);
            }
        }
    }
}

/// The key that powers off on the done page of an install. A recovery key on the page: p,
/// also after a USB stick took the key file. The stick does not replace the key: a new
/// stick needs it. None: no recovery key after a security key install, install again.
fn off_key(recovery: bool, missing: bool) -> Option<KeyCode> {
    if missing {
        None
    } else if recovery {
        Some(KeyCode::Char('p'))
    } else {
        Some(KeyCode::Enter)
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;

    #[test]
    fn the_console_has_the_size_that_all_screens_show() {
        assert_eq!(shown_mode("U:800x1080p-0\n"), Some((800, 1080)));
        assert_eq!(shown_mode("D:1920x1080p-60\nV:1280x720p-60\n"), Some((1920, 1080)));
        // No mode: the size of the framebuffer.
        for none in ["", "\n", "U:0x0p-0\n", "1920x1080\n", "U:x\n"] {
            assert_eq!(shown_mode(none), None, "{none:?}");
        }
    }

    #[test]
    fn power_off_needs_the_recovery_key_written_down() {
        // A recovery key on the page: p, the "I wrote it down" key. Enter does not power off.
        assert_eq!(off_key(true, false), Some(KeyCode::Char('p')));
        // No security key: Enter. A security key install without its key: install again.
        assert_eq!(off_key(false, false), Some(KeyCode::Enter));
        assert_eq!(off_key(false, true), None);
    }

    #[test]
    fn busy_lock_preserves_its_owner_until_release() {
        let dir = std::env::temp_dir().join(format!("armbian-firstrun-lock-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("lock");
        let owner = try_session_lock(&path, "/dev/ttyS2").unwrap().unwrap();
        assert!(try_session_lock(&path, "/dev/tty1").unwrap().is_none());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "/dev/ttyS2\n");
        drop(owner);
        assert!(try_session_lock(&path, "/dev/tty1").unwrap().is_some());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "/dev/tty1\n");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn lock_open_error_is_not_contention() {
        let path = std::env::current_exe().unwrap().join("lock");
        let err = try_session_lock(&path, "/dev/tty1").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotADirectory);
    }

    #[test]
    fn takeover_requires_a_current_reservation_for_another_tty() {
        use std::fs::{self, File};
        use std::time::SystemTime;
        let dir = std::env::temp_dir().join(format!("armbian-firstrun-takeover-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("takeover");
        assert_eq!(takeover_tty(&path, "/dev/tty1"), None);
        fs::write(&path, "").unwrap();
        assert_eq!(takeover_tty(&path, "/dev/tty1"), None);
        fs::write(&path, "/dev/tty1\n").unwrap();
        assert_eq!(takeover_tty(&path, "/dev/tty1"), None);
        fs::write(&path, "/dev/ttyS2\n").unwrap();
        assert_eq!(takeover_tty(&path, "/dev/tty1").as_deref(), Some("/dev/ttyS2"));
        File::open(&path).unwrap().set_modified(SystemTime::now() - Duration::from_secs(31)).unwrap();
        assert_eq!(takeover_tty(&path, "/dev/tty1"), None);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

#[cfg(test)]
mod background_tests {
    use super::*;

    #[test]
    fn light_and_dark_backgrounds() {
        assert!(is_light("rgb:ffff/ffff/ffff".into()));
        assert!(is_light("rgb:fa/fa/f0".into()));
        assert!(!is_light("rgb:0000/0000/0000".into()));
        assert!(!is_light("rgb:3030/0a0a/2424".into()));
        assert!(!is_light("garbage".into()));
    }

    fn key(c: char, m: KeyModifiers) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), m)
    }

    /// The keys that pass for a sequence of crossterm key events.
    fn pass(late: &mut LateReply, keys: &[KeyEvent]) -> String {
        let mut out = String::new();
        for k in keys {
            for k in late.filter(*k) {
                match k.code {
                    KeyCode::Char(c) => out.push(c),
                    KeyCode::Esc => out.push('E'),
                    _ => out.push('?'),
                }
            }
        }
        out
    }

    fn chars(s: &str) -> Vec<KeyEvent> {
        s.chars().map(|c| key(c, KeyModifiers::NONE)).collect()
    }

    #[test]
    fn late_reply_is_dropped_and_typed_keys_stay() {
        let mut late = LateReply::new(Tail::Idle);
        let mut keys = chars("a");
        keys.push(key(']', KeyModifiers::ALT));
        keys.extend(chars("11;rgb:ffff/ffff/ffff"));
        keys.push(key('\\', KeyModifiers::ALT));
        keys.extend(chars("r"));
        assert_eq!(pass(&mut late, &keys), "ar");
        assert_eq!(pass(&mut LateReply::new(Tail::None), &[key(']', KeyModifiers::ALT)]), "]");
    }

    #[test]
    fn answer_split_before_the_timeout_is_dropped() {
        assert_eq!(tail_of(b"\x1b]11;rgb:ff"), Tail::Osc);
        assert_eq!(tail_of(b"\x1b]11;rgb:ffff/ffff/ffff\x1b"), Tail::OscEsc);
        assert_eq!(tail_of(b"\x1b]11;rgb:ffff/ffff/ffff\x07\x1b[?6"), Tail::Da1);
        assert_eq!(tail_of(b"\x1b]11;rgb:ffff/ffff/ffff\x07"), Tail::Idle);
        assert_eq!(tail_of(b"q"), Tail::Idle);
        let mut late = LateReply::new(Tail::Osc);
        let mut keys = chars("ff/ffff/ffff");
        keys.push(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL));
        keys.extend(chars("x"));
        assert_eq!(pass(&mut late, &keys), "x");
        assert_eq!(pass(&mut LateReply::new(Tail::Da1), &chars("2;22cx")), "x");
    }

    #[test]
    fn esc_split_from_its_answer_is_dropped_and_a_real_esc_stays() {
        let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
        let mut late = LateReply::new(Tail::Idle);
        let mut keys = vec![esc];
        keys.extend(chars("]11;rgb:ffff/ffff/ffff"));
        keys.push(esc);
        keys.extend(chars("\\"));
        keys.push(esc);
        keys.extend(chars("[?62;22c"));
        assert_eq!(pass(&mut late, &keys), "");
        // A real Esc: another key, or the hold time, lets it through.
        assert_eq!(pass(&mut late, &[esc, key('x', KeyModifiers::NONE)]), "Ex");
        assert_eq!(pass(&mut late, &[esc]), "");
        late.held = late.held.map(|(k, t)| (k, t - ESC_HOLD));
        assert_eq!(late.flush().map(|k| k.code), Some(KeyCode::Esc));
    }

    #[test]
    fn late_reply_expires_also_inside_an_answer() {
        let mut late = LateReply::new(Tail::Osc);
        late.until = Some(Instant::now() - Duration::from_millis(1));
        assert_eq!(pass(&mut late, &chars("q")), "q");
    }

    #[test]
    fn da1_answer_ends_the_wait() {
        assert!(!da1_answered(b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\"));
        assert!(!da1_answered(b"\x1b[?62;22"));
        assert!(da1_answered(b"\x1b]11;rgb:ffff/ffff/ffff\x07\x1b[?62;22c"));
    }
}
