//! Sign in to Google in a system webview and get the session cookies back.
//!
//! The sign-in window runs in a child process (this same binary, started with
//! [`FLAG`]). A window and its event loop can't be run twice in one process, and a
//! child process gives its webview memory back to the OS once sign-in ends.
//!
//! Usage: call [`handle_child_process`] first thing in `main`, then [`sign_in`].
//! See `SKILL.md` for the full checklist.

mod window;

use std::fmt;
use std::path::Path;

use anyhow::{Context, Result, bail};

/// Command-line flag that makes the binary run only the sign-in window.
pub const FLAG: &str = "--google-login-window";

/// What to sign in to.
#[derive(Clone, Debug)]
pub struct Options {
    /// Where sign-in starts: a Google sign-in page whose `continue` leads to your site.
    pub start_url: String,
    /// Sign-in counts as done once the webview finishes loading a page under this URL.
    pub home_url: String,
    /// A cookie only a signed-in session has. It must be set on the domain of `home_url`.
    pub session_cookie: String,
    /// Title of the sign-in window.
    pub title: String,
}

impl Options {
    /// Google account sign-in, landing on myaccount.google.com.
    ///
    /// Untested as a preset: check that the flow completes before you rely on it, since
    /// Google may refuse sign-in in embedded webviews.
    pub fn google_account() -> Self {
        Self {
            start_url: "https://accounts.google.com/ServiceLogin?continue=https%3A%2F%2Fmyaccount.google.com%2F".into(),
            home_url: "https://myaccount.google.com/".into(),
            session_cookie: "SAPISID".into(),
            title: "Sign in with Google".into(),
        }
    }

    /// The YouTube Music flow from ytm-rs, which is known to work.
    pub fn youtube_music() -> Self {
        Self {
            start_url: "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F".into(),
            home_url: "https://music.youtube.com/".into(),
            session_cookie: "SAPISID".into(),
            title: "Sign in with Google".into(),
        }
    }
}

/// A signed-in session. The cookies are secrets: store them in the OS keyring or an
/// owner-only file, and never log them.
#[derive(Clone)]
pub struct Session {
    /// A `Cookie` header value, e.g. `SAPISID=…; SID=…`.
    pub cookie_header: String,
}

impl Session {
    /// How many cookies the session holds, for logging without the values.
    pub fn cookie_count(&self) -> usize {
        self.cookie_header.split("; ").filter(|c| !c.is_empty()).count()
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Session {{ {} cookies, <redacted> }}", self.cookie_count())
    }
}

/// Call first in `main`. If this process was started as the sign-in window, runs the
/// window, prints the result on stdout and exits. Otherwise returns at once.
pub fn handle_child_process() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some(FLAG) {
        return;
    }
    let result = match (args.get(2), args.get(3), args.get(4), args.get(5), args.get(6)) {
        (Some(profile), Some(start), Some(home), Some(cookie), Some(title)) => {
            let options = Options { start_url: start.clone(), home_url: home.clone(), session_cookie: cookie.clone(), title: title.clone() };
            window::run(profile.into(), &options)
        }
        _ => Err(anyhow::anyhow!("sign-in window started with missing arguments")),
    };
    match result {
        Ok(window::Outcome::Cookie(c)) => println!("cookie {c}"),
        Ok(window::Outcome::Cancelled) => println!("cancelled"),
        Ok(window::Outcome::Failed(e)) => println!("failed {e}"),
        Err(e) => println!("failed {e:#}"),
    }
    std::process::exit(0);
}

/// Open the sign-in window and wait for the user to finish.
///
/// `profile_dir` keeps the webview's storage between runs (cookies, cache). Reuse one
/// folder per app, and call [`sign_out`] to clear it. Returns `Ok(None)` if the user
/// closed the window first.
pub fn sign_in(profile_dir: &Path, options: &Options) -> Result<Option<Session>> {
    let exe = std::env::current_exe().context("find this program's executable")?;
    let output = std::process::Command::new(exe)
        .arg(FLAG)
        .arg(profile_dir)
        .arg(&options.start_url)
        .arg(&options.home_url)
        .arg(&options.session_cookie)
        .arg(&options.title)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit())
        .output()
        .context("start the sign-in window")?;
    parse_child_output(&String::from_utf8_lossy(&output.stdout), output.status.success())
}

/// Read the child's last stdout line: `cookie …`, `cancelled` or `failed …`.
fn parse_child_output(text: &str, exited_ok: bool) -> Result<Option<Session>> {
    let line = text.lines().last().unwrap_or_default();
    if let Some(cookie) = line.strip_prefix("cookie ") {
        return Ok(Some(Session { cookie_header: cookie.to_owned() }));
    }
    if line == "cancelled" {
        return Ok(None);
    }
    if let Some(e) = line.strip_prefix("failed ") {
        bail!("sign-in failed: {e}");
    }
    bail!("sign-in window exited unexpectedly (ok: {exited_ok})")
}

/// Delete the sign-in window's stored profile, so the next sign-in starts fresh.
/// Retries for a few seconds, since browser processes can keep files open briefly.
pub fn sign_out(profile_dir: &Path) -> std::io::Result<()> {
    window::forget(profile_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_cookie_line() {
        let s = parse_child_output("noise\ncookie SAPISID=a; SID=b\n", true).unwrap().unwrap();
        assert_eq!(s.cookie_header, "SAPISID=a; SID=b");
        assert_eq!(s.cookie_count(), 2);
    }

    #[test]
    fn cancelled_is_none_not_an_error() {
        assert!(parse_child_output("cancelled\n", true).unwrap().is_none());
    }

    #[test]
    fn failure_and_crash_are_errors() {
        assert!(parse_child_output("failed could not read cookies\n", false).is_err());
        assert!(parse_child_output("", false).is_err());
    }

    #[test]
    fn session_debug_hides_cookie_values() {
        let s = Session { cookie_header: "SAPISID=secret-value".into() };
        let shown = format!("{s:?}");
        assert!(!shown.contains("secret-value"));
        assert!(shown.contains("1 cookies"));
    }
}
