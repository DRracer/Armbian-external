//! GitHub sign-in with the OAuth device flow, and the setup that it allows: an SSH key of
//! this device for push and for signed commits.
//! The device flow needs no client secret: the client ID is public.
//! The token never goes on a command line: curl reads it from its standard input.

use crate::i18n::{fill, tr};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::process::{Command, Stdio};

/// OAuth App "Armbian" of the armbian organization, with the device flow on.
pub const CLIENT_ID: &str = "Ov23lijQfnF4EHSNL3lJ";
/// Sign commits: add the signing key of the device, read the verified emails.
pub const SCOPES_SIGN: &str = "write:ssh_signing_key user:email";
/// Push too: add the key of the device for login, and a GitHub CLI login that writes to
/// public repositories. The login key can push to every repository of the account.
pub const SCOPES_PUSH: &str = "public_repo write:public_key";

/// The scopes of a sign-in: signing only, or signing and push.
pub fn scopes(push: bool) -> String {
    if push { format!("{SCOPES_PUSH} {SCOPES_SIGN}") } else { SCOPES_SIGN.to_string() }
}

/// Files for armbian-firstlogin. Only root can read them.
pub const BUNDLE: &str = "/run/armbian-firstrun-gui.git";

/// A device code: the user enters `user_code` at `uri`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub uri: String,
    /// Seconds between two polls.
    pub interval: u64,
    /// Seconds until the code expires.
    pub expires_in: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Poll {
    Pending,
    SlowDown,
    Token(String),
    Denied,
    Expired,
    Failed(String),
}

/// The signed-in account.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignedIn {
    pub token: String,
    pub login: String,
    /// The display name of the profile. The anonymous lookup can miss it (rate limit).
    pub name: Option<String>,
    /// The email for commits. GitHub shows a commit as verified only with a verified email.
    pub email: String,
}

/// POST a form to github.com. Returns the HTTP code and the body.
fn post_form(url: &str, form: &[(&str, &str)]) -> (u16, String) {
    let mut args: Vec<String> =
        ["-sS", "--proto", "=https", "--max-time", "10", "-A", "armbian-firstrun-gui", "-H", "Accept: application/json", "-w", "\n%{http_code}", "-X", "POST"]
            .iter()
            .map(|s| s.to_string())
            .collect();
    for (k, v) in form {
        args.push("--data-urlencode".into());
        args.push(format!("{k}={v}"));
    }
    args.push(url.into());
    run_curl(&args, None)
}

/// A GitHub API request with the token. `body`: JSON for a POST.
fn api(token: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut args: Vec<String> = [
        "-sS", "--proto", "=https", "--max-time", "10", "-A", "armbian-firstrun-gui", "-H", "Accept: application/vnd.github+json", "-H",
        "X-GitHub-Api-Version: 2022-11-28", "-w", "\n%{http_code}", "-K", "-",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Some(b) = body {
        args.extend(["-X".into(), "POST".into(), "-H".into(), "Content-Type: application/json".into(), "--data-binary".into(), b.into()]);
    }
    args.push(format!("https://api.github.com{path}"));
    // curl reads the header from its standard input (-K -): the token is not in the process list.
    run_curl(&args, Some(&format!("header = \"Authorization: Bearer {token}\"\n")))
}

fn run_curl(args: &[String], stdin: Option<&str>) -> (u16, String) {
    let child = Command::new("curl").args(args).stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = child else { return (0, String::new()) };
    if let (Some(text), Some(mut input)) = (stdin, child.stdin.take()) {
        let _ = input.write_all(text.as_bytes());
    }
    let Ok(out) = child.wait_with_output() else { return (0, String::new()) };
    if !out.status.success() {
        return (0, String::new());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", &text));
    (code.trim().parse().unwrap_or(0), body.to_string())
}

fn json(body: &str) -> serde_json::Value {
    serde_json::from_str(body).unwrap_or(serde_json::Value::Null)
}

pub fn parse_device(body: &str) -> Option<DeviceCode> {
    let j = json(body);
    let s = |k: &str| j.get(k).and_then(|v| v.as_str()).map(String::from);
    Some(DeviceCode {
        device_code: s("device_code")?,
        user_code: s("user_code")?,
        uri: s("verification_uri")?,
        interval: j.get("interval").and_then(|v| v.as_u64()).unwrap_or(5).max(1),
        expires_in: j.get("expires_in").and_then(|v| v.as_u64()).unwrap_or(900),
    })
}

pub fn parse_poll(code: u16, body: &str) -> Poll {
    let j = json(body);
    if let Some(t) = j.get("access_token").and_then(|v| v.as_str()) {
        return Poll::Token(t.into());
    }
    match j.get("error").and_then(|v| v.as_str()) {
        Some("authorization_pending") => Poll::Pending,
        Some("slow_down") => Poll::SlowDown,
        Some("access_denied") => Poll::Denied,
        Some("expired_token") => Poll::Expired,
        Some(e) => Poll::Failed(e.into()),
        // No answer: try again at the next poll.
        None if code == 0 => Poll::Pending,
        None => Poll::Failed(format!("HTTP {code}")),
    }
}

/// Ask for a device code.
pub fn device_code(push: bool) -> Result<DeviceCode, String> {
    let scope = scopes(push);
    let (code, body) = post_form("https://github.com/login/device/code", &[("client_id", CLIENT_ID), ("scope", scope.as_str())]);
    if code == 0 {
        return Err(tr("Could not reach github.com"));
    }
    parse_device(&body).ok_or_else(|| fill(&tr("GitHub did not give a code (HTTP {})."), &[&code.to_string()]))
}

/// Ask once whether the user entered the code.
pub fn poll(dev: &DeviceCode) -> Poll {
    let (code, body) = post_form(
        "https://github.com/login/oauth/access_token",
        &[("client_id", CLIENT_ID), ("device_code", &dev.device_code), ("grant_type", "urn:ietf:params:oauth:grant-type:device_code")],
    );
    parse_poll(code, &body)
}

/// The email for commits: the primary email when it is verified and public. When the user
/// keeps the email private, the noreply address: GitHub refuses a push with the private one
/// when "Block command line pushes that expose my email" is on.
pub fn commit_email(id: u64, login: &str, emails: &str) -> String {
    let noreply = format!("{id}+{login}@users.noreply.github.com");
    let list = json(emails);
    let Some(list) = list.as_array() else { return noreply };
    let primary = list.iter().find(|e| e.get("primary").and_then(|v| v.as_bool()) == Some(true));
    match primary {
        Some(e) if e.get("verified").and_then(|v| v.as_bool()) == Some(true) && e.get("visibility").and_then(|v| v.as_str()) != Some("private") => {
            e.get("email").and_then(|v| v.as_str()).map(String::from).unwrap_or(noreply)
        }
        _ => noreply,
    }
}

/// The account of the token, and its email for commits.
pub fn account(token: &str) -> Result<SignedIn, String> {
    let (code, body) = api(token, "/user", None);
    let j = json(&body);
    let (Some(login), Some(id)) = (j.get("login").and_then(|v| v.as_str()), j.get("id").and_then(|v| v.as_u64())) else {
        return Err(fill(&tr("GitHub did not give the account (HTTP {})."), &[&code.to_string()]));
    };
    let (_, emails) = api(token, "/user/emails", None);
    let name = j.get("name").and_then(|v| v.as_str()).map(str::trim).filter(|n| !n.is_empty()).map(String::from);
    Ok(SignedIn { token: token.into(), login: login.into(), name, email: commit_email(id, login, &emails) })
}

/// The lines of known_hosts for github.com, from the API: no trust on first use.
pub fn known_hosts(meta: &str) -> String {
    let j = json(meta);
    let keys = j.get("ssh_keys").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    keys.iter().filter_map(|k| k.as_str()).map(|k| format!("github.com {k}\n")).collect()
}

/// The hosts.yml file of the GitHub CLI: gh works at once, also when it is installed later.
pub fn gh_hosts(login: &str, token: &str) -> String {
    format!("github.com:\n    users:\n        {login}:\n            oauth_token: {token}\n    git_protocol: ssh\n    oauth_token: {token}\n    user: {login}\n")
}

/// Name of the key on GitHub: the device and the date, to find old keys.
pub fn key_title(hostname: &str, date: &str) -> String {
    format!("{hostname} (Armbian) {date}")
}

/// Name of the login key on the security key.
pub fn sk_title(title: &str) -> String {
    format!("{title} security key")
}

/// The manual steps when the GitHub setup was skipped. Both wizards show them.
pub fn later_steps() -> String {
    tr("To set up GitHub later, run as the user:\n\
sudo apt install gh\n\
ssh-keygen -t ed25519 -f ~/.ssh/id_ed25519  (another key: use its path below)\n\
gh auth login -p ssh --skip-ssh-key -s admin:public_key,admin:ssh_signing_key\n\
gh ssh-key add ~/.ssh/id_ed25519.pub --type authentication\n\
gh ssh-key add ~/.ssh/id_ed25519.pub --type signing\n\
git config --global gpg.format ssh\n\
git config --global user.signingkey ~/.ssh/id_ed25519.pub\n\
git config --global commit.gpgSign true")
}

fn cmd_out(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// Make the files for armbian-firstlogin in BUNDLE: a new SSH key of this device, added to
/// the account for signing, and known_hosts. With `push`, the key is also added for login,
/// and the gh login and the file "push" go to BUNDLE. Else the device only signs commits.
/// With `push` and a FIDO2 security key plugged in, a second key on the security key
/// (id_ed25519_sk) is the login key: a push needs a touch. Commits stay signed without one.
/// `touch`: true while ssh-keygen waits for the touch, then false.
/// `user`: the Linux username, for the key comment.
/// Ok(Some(text)): a note for the user, the push key is not on the security key.
pub fn prepare(s: &SignedIn, user: &str, push: bool, mut touch: impl FnMut(bool)) -> Result<Option<String>, String> {
    let dir = BUNDLE;
    let _ = fs::remove_dir_all(dir);
    fs::DirBuilder::new().mode(0o700).create(dir).map_err(|e| format!("{dir}: {e}"))?;
    let hostname = fs::read_to_string("/etc/hostname").unwrap_or_default().trim().to_string();
    let hostname = if hostname.is_empty() { "armbian".to_string() } else { hostname };
    let key = format!("{dir}/id_ed25519");
    let ok = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", &format!("{user}@{hostname}"), "-f", &key])
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        return Err(tr("Cannot make an SSH key (ssh-keygen)."));
    }
    let public = fs::read_to_string(format!("{key}.pub")).map_err(|e| e.to_string())?.trim().to_string();
    let title = key_title(&hostname, &cmd_out("date", &["+%F"]));
    let body = serde_json::json!({ "title": title, "key": public }).to_string();
    // The login key on the security key. No touch or another failure: the file key logs in.
    let mut login_body = body.clone();
    let mut login_title = title.clone();
    let mut note = None;
    if push && crate::clone::key_present() {
        let sk = format!("{dir}/id_ed25519_sk");
        touch(true);
        let ok = Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519-sk", "-N", "", "-C", &format!("{user}@{hostname}"), "-f", &sk])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        touch(false);
        match fs::read_to_string(format!("{sk}.pub")) {
            Ok(p) if ok => {
                login_title = sk_title(&title);
                login_body = serde_json::json!({ "title": login_title, "key": p.trim() }).to_string();
            }
            _ => {
                let _ = fs::remove_file(&sk);
                let _ = fs::remove_file(format!("{sk}.pub"));
                note = Some(tr("The security key made no push key. Push uses the key of this device, without a touch."));
            }
        }
    }
    let (code, meta) = run_curl(&["-sS".into(), "--proto".into(), "=https".into(), "--max-time".into(), "10".into(), "-w".into(), "\n%{http_code}".into(), "https://api.github.com/meta".into()], None);
    // The host keys of github.com from the API: SSH then trusts no first answer. Get them
    // first: a failure then leaves no unused key in the account.
    let hosts = known_hosts(&meta);
    if code != 200 || hosts.is_empty() {
        return Err(fill(&tr("GitHub did not give its SSH host keys (HTTP {})."), &[&code.to_string()]));
    }
    // The files first: a write that fails then leaves no key in the account. The token
    // cannot delete a key (write:public_key), so a key on GitHub cannot be taken back.
    let write = |name: &str, text: &str| -> Result<(), String> {
        let path = format!("{dir}/{name}");
        fs::write(&path, text).and_then(|_| fs::set_permissions(&path, fs::Permissions::from_mode(0o600))).map_err(|e| format!("{path}: {e}"))
    };
    // The token goes to the device only with push: it can write to the account.
    let files = write("known_hosts", &hosts)
        .and_then(|()| if push { write("hosts.yml", &gh_hosts(&s.login, &s.token)) } else { Ok(()) })
        .and_then(|()| if push { write("push", "") } else { Ok(()) })
        .and_then(|()| write("email", &s.email))
        .and_then(|()| write("login", &s.login));
    if let Err(e) = files {
        let _ = fs::remove_dir_all(dir);
        return Err(e);
    }
    let paths: &[(&str, &str)] = if push { &[("/user/keys", &login_body), ("/user/ssh_signing_keys", &body)] } else { &[("/user/ssh_signing_keys", &body)] };
    for (i, (path, body)) in paths.iter().enumerate() {
        let (code, answer) = api(&s.token, path, Some(body));
        // Only 201 adds the key. 422 is also a validation error: the key is new here.
        if code != 201 {
            let _ = fs::remove_dir_all(dir);
            let msg = json(&answer).get("message").and_then(|v| v.as_str()).unwrap_or("").to_string();
            return Err(if i == 0 {
                fill(&tr("GitHub did not add the SSH key (HTTP {}): {}"), &[&code.to_string(), &msg])
            } else {
                // The login key is on the account already: name it, so the user can remove it.
                fill(&tr("GitHub added the key \"{}\" for login, but not for signing (HTTP {}): {}. Remove the key in the GitHub settings."), &[&login_title, &code.to_string(), &msg])
            });
        }
    }
    Ok(note)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device() {
        let d = parse_device(r#"{"device_code":"dc","user_code":"ABCD-1234","verification_uri":"https://github.com/login/device","expires_in":899,"interval":5}"#).unwrap();
        assert_eq!(d.user_code, "ABCD-1234");
        assert_eq!(d.interval, 5);
        assert_eq!(parse_device(r#"{"error":"unauthorized_client"}"#), None);
    }

    #[test]
    fn polls() {
        assert_eq!(parse_poll(200, r#"{"error":"authorization_pending"}"#), Poll::Pending);
        assert_eq!(parse_poll(200, r#"{"error":"slow_down","interval":10}"#), Poll::SlowDown);
        assert_eq!(parse_poll(200, r#"{"error":"access_denied"}"#), Poll::Denied);
        assert_eq!(parse_poll(200, r#"{"error":"expired_token"}"#), Poll::Expired);
        assert_eq!(parse_poll(200, r#"{"access_token":"gho_x","token_type":"bearer","scope":"public_repo"}"#), Poll::Token("gho_x".into()));
        assert_eq!(parse_poll(0, ""), Poll::Pending);
        assert_eq!(parse_poll(500, "<html>"), Poll::Failed("HTTP 500".into()));
    }

    #[test]
    fn emails() {
        let public = r#"[{"email":"a@x.org","primary":true,"verified":true,"visibility":"public"},{"email":"b@y.org","primary":false,"verified":true,"visibility":null}]"#;
        assert_eq!(commit_email(7, "ana", public), "a@x.org");
        let private = r#"[{"email":"a@x.org","primary":true,"verified":true,"visibility":"private"}]"#;
        assert_eq!(commit_email(7, "ana", private), "7+ana@users.noreply.github.com");
        let unverified = r#"[{"email":"a@x.org","primary":true,"verified":false,"visibility":"public"}]"#;
        assert_eq!(commit_email(7, "ana", unverified), "7+ana@users.noreply.github.com");
        assert_eq!(commit_email(7, "ana", "{}"), "7+ana@users.noreply.github.com");
    }

    #[test]
    fn files() {
        assert_eq!(known_hosts(r#"{"ssh_keys":["ssh-ed25519 AAAA","ecdsa-sha2-nistp256 BBBB"]}"#), "github.com ssh-ed25519 AAAA\ngithub.com ecdsa-sha2-nistp256 BBBB\n");
        assert_eq!(known_hosts("{}"), "");
        assert!(gh_hosts("ana", "gho_x").contains("    user: ana\n"));
        assert_eq!(key_title("rpi4b", "2026-12-01"), "rpi4b (Armbian) 2026-12-01");
    }
}
