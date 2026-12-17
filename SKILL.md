---
name: google-login
description: Add "Sign in with Google" to a Rust app. Opens the system webview (WebView2, WKWebView or WebKitGTK), waits for the user to sign in, and returns the Google session cookies. Use when a Rust project needs a user's Google or YouTube session, when wiring sign-in, or when a cookie-based login stops working.
---

# google-login

Reusable Google sign-in for Rust apps, extracted from ytm-rs (GPL-3.0). It does not use
OAuth. It opens Google's own sign-in page in a webview and keeps the session cookies once
the user lands on the target site. That suits personal tools and apps that need the same
session a browser has. It is not a substitute for OAuth when you need a Google API
credential for other users.

## Steps to add it to a project

1. Add the crate (a git dependency until it is published):

   ```toml
   [dependencies]
   google-login = { git = "https://github.com/Tuanmetal32/login_google" }
   ```

2. Call `handle_child_process()` as the first statement of `main`, before logging,
   GUI setup or argument parsing. The sign-in window runs as a child process of the
   same binary. Without this call, sign-in hangs or opens nothing.

   ```rust
   fn main() -> anyhow::Result<()> {
       google_login::handle_child_process();
       // ... the rest of the app
       Ok(())
   }
   ```

3. Sign in with a profile folder that belongs to the app:

   ```rust
   let options = google_login::Options::youtube_music(); // or Options::google_account()
   match google_login::sign_in(&data_dir.join("login"), &options)? {
       Some(session) => { /* store session.cookie_header */ }
       None => { /* the user closed the window */ }
   }
   ```

   `sign_in` blocks until the window closes. Run it on a worker thread if the app has a UI.

4. To sign out, call `google_login::sign_out(&profile_dir)`. It deletes the profile, so
   the next sign-in starts fresh.

5. Build your own `Options` for another Google service. Set `start_url` to a Google
   sign-in URL whose `continue` leads to the site. Set `home_url` to a page on that
   site. Set `session_cookie` to a cookie that only a signed-in session has. It must be
   set on the domain of `home_url`, or it will not be found.

## Handling the session

- `session.cookie_header` is a secret. Store it in the OS keyring or an owner-only
  file. Never log it, put it in a URL, or commit it.
- `Session`'s `Debug` output hides the values, so `{:?}` is safe to log.
- Cookies expire and Google can revoke them. When requests start failing with
  signed-out answers, run `sign_out` and then `sign_in` again.

## Platform requirements

- **Linux:** WebKitGTK 4.1 and GTK 3 (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`). Playback
  inside the page also needs GStreamer's good plugins. Without them sign-in can freeze at
  Google's captcha.
- **Windows:** the WebView2 runtime, which is present on current Windows 10 and 11.
- **macOS:** WKWebView. The code sends a Safari user agent so Google does not treat the
  window as an unknown browser.

## Known limits

- Google may refuse sign-in in embedded webviews, with "This browser or app may not be
  secure". The `youtube_music()` preset is the flow known to work. Test `google_account()`
  before relying on it.
- The Windows browser flags for device-bound sessions were not ported from ytm-rs. The
  source comment and the code appear to disagree about which way they should go. Check
  that before adding them.
- Google's terms restrict some automated use of its services. Using the session
  cookies for your own tool is your responsibility, and you should review the terms that
  apply to the service you connect to.

## Checking the crate

- `cargo test` runs the unit tests. They need no display.
- `cargo run --example sign_in -- ./profile` opens the window for a real sign-in. It
  prints only the cookie count.
