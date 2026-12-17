//! The sign-in window itself. Runs only in the child process (see `lib.rs`).

use std::path::{Path, PathBuf};

use anyhow::Result;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::run_return::EventLoopExtRunReturn;
use tao::window::WindowBuilder;
use wry::{PageLoadEvent, WebContext, WebViewBuilder};

use crate::Options;

pub enum Outcome {
    /// The `Cookie` header value for the home page's cookies.
    Cookie(String),
    Cancelled,
    Failed(String),
}

/// Safari's user agent. WKWebView's own has no "Version/… Safari/…", so Google and
/// YouTube Music take it for an unknown browser and refuse or degrade the page.
#[cfg(target_os = "macos")]
const SAFARI_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

pub fn run(profile_dir: PathBuf, options: &Options) -> Result<Outcome> {
    let mut event_loop = EventLoopBuilder::<()>::with_user_event().build();

    let window = WindowBuilder::new()
        .with_title(&options.title)
        .with_inner_size(tao::dpi::LogicalSize::new(480.0, 720.0))
        .build(&event_loop)?;

    let proxy = event_loop.create_proxy();
    #[cfg(target_os = "macos")]
    let store = store_id(&profile_dir);
    let mut context = WebContext::new(Some(profile_dir));
    let builder = WebViewBuilder::new_with_web_context(&mut context);
    #[cfg(target_os = "macos")]
    let builder = {
        use wry::WebViewBuilderExtDarwin;
        builder.with_data_store_identifier(store).with_user_agent(SAFARI_UA)
    };

    let home = options.home_url.clone();
    let webview = build_in(
        builder.with_url(options.start_url.clone()).with_on_page_load_handler({
            let home = home.clone();
            move |event, url| {
                // Landing on the home page while signed out also fires this. The
                // session cookie check below tells the two apart.
                if matches!(event, PageLoadEvent::Finished) && url.starts_with(&home) {
                    let _ = proxy.send_event(());
                }
            }
        }),
        &window,
    )?;

    let cookie_name = options.session_cookie.clone();
    let mut outcome = Outcome::Cancelled;
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(()) => match cookies_for(&webview, &home) {
                Ok(cookies) => {
                    if cookies.iter().any(|c| c.name() == cookie_name) {
                        outcome = Outcome::Cookie(cookies.iter().map(|c| format!("{}={}", c.name(), c.value())).collect::<Vec<_>>().join("; "));
                        *flow = ControlFlow::Exit;
                    }
                }
                Err(e) => {
                    outcome = Outcome::Failed(format!("could not read cookies: {e}"));
                    *flow = ControlFlow::Exit;
                }
            },
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
    drop(webview);
    Ok(outcome)
}

/// Put the webview in its window. On Linux it goes in the GTK box tao made for it:
/// wry's plain `build` only works with an X11 window that already exists, and these
/// windows start hidden (and Wayland has no such window at all).
fn build_in<'a>(builder: WebViewBuilder<'a>, window: &'a tao::window::Window) -> wry::Result<wry::WebView> {
    #[cfg(target_os = "linux")]
    {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("tao makes a vbox by default"))
    }
    #[cfg(not(target_os = "linux"))]
    builder.build(window)
}

/// The cookies the browser would send to `url`.
#[cfg(not(target_os = "macos"))]
fn cookies_for(webview: &wry::WebView, url: &str) -> wry::Result<Vec<wry::cookie::Cookie<'static>>> {
    webview.cookies_for_url(url)
}

/// On macOS wry's `cookies_for_url` keeps only cookies set for exactly the page's host,
/// so cookies set for `.google.com` never came back and sign-in never finished.
#[cfg(target_os = "macos")]
fn cookies_for(webview: &wry::WebView, url: &str) -> wry::Result<Vec<wry::cookie::Cookie<'static>>> {
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default();
    Ok(webview.cookies()?.into_iter().filter(|c| c.domain().is_some_and(|d| domain_matches(&host, d))).collect())
}

/// Whether a cookie for `domain` (".google.com", "google.com", "myaccount.google.com")
/// goes to `host`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn domain_matches(host: &str, domain: &str) -> bool {
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    !domain.is_empty() && (host == domain || host.ends_with(&format!(".{domain}")))
}

/// WKWebView has no profile folder, so each profile gets a data store of its own
/// (macOS 14+), named by an id kept in the folder. [`forget`] deletes the folder, so the
/// next sign-in starts from a fresh store.
#[cfg(target_os = "macos")]
fn store_id(profile_dir: &Path) -> [u8; 16] {
    use sha1::Digest;
    let file = profile_dir.join("store-id");
    if let Ok(saved) = std::fs::read(&file)
        && let Ok(id) = <[u8; 16]>::try_from(saved.as_slice())
    {
        return id;
    }
    let seed = format!("{} {:?} {}", profile_dir.display(), std::time::SystemTime::now(), std::process::id());
    let mut id = [0u8; 16];
    id.copy_from_slice(&sha1::Sha1::digest(seed)[..16]);
    let _ = std::fs::create_dir_all(profile_dir);
    let _ = std::fs::write(&file, id);
    id
}

/// Delete the profile folder, retrying while the browser processes let go of it.
pub fn forget(profile_dir: &Path) -> std::io::Result<()> {
    for tries in 1..=10 {
        match std::fs::remove_dir_all(profile_dir) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) if tries == 10 => return Err(e),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(500)),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::domain_matches;

    #[test]
    fn parent_domain_cookies_go_to_subdomains() {
        assert!(domain_matches("myaccount.google.com", ".google.com"));
        assert!(domain_matches("myaccount.google.com", "google.com"));
        assert!(domain_matches("myaccount.google.com", "myaccount.google.com"));
        assert!(!domain_matches("myaccount.google.com", "accounts.youtube.com"));
        assert!(!domain_matches("myaccount.google.com", "oogle.com"));
        assert!(!domain_matches("evilgoogle.com", ".google.com"));
    }
}
