//! Opens the Google sign-in window and reports how many cookies came back.
//! Run: `cargo run --example sign_in -- ./profile`
//! The cookie values are never printed.

fn main() -> anyhow::Result<()> {
    // Must come first: runs the sign-in window when this process is the child.
    google_login::handle_child_process();

    let profile = std::env::args().nth(1).unwrap_or_else(|| "./profile".into());
    let options = google_login::Options::youtube_music();
    match google_login::sign_in(std::path::Path::new(&profile), &options)? {
        Some(session) => println!("Signed in: {session:?}"),
        None => println!("Sign-in was cancelled."),
    }
    Ok(())
}
