#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() {
    windows::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "The Winviron desktop app runs on Windows. To export pixel art here, run cargo run --release --example render -- --help."
    );
}
