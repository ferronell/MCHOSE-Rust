//! Standalone check of `mchose::key_capture` — installs the hook, prints what
//! it sees, and exits. Same code path the GUI's Verify tab uses.
//!
//!   key_capture_check [seconds]

use mchose::key_capture::Capture;
use std::time::{Duration, Instant};

fn main() {
    let secs: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    let capture = Capture::start();
    println!("hook running: {}", capture.is_running());
    if !capture.is_running() {
        println!("SetWindowsHookEx failed");
        return;
    }
    println!("capturing for {secs}s — press keys anywhere...");
    let deadline = Instant::now() + Duration::from_secs(secs);
    let mut total = 0usize;
    while Instant::now() < deadline {
        let events = capture.drain();
        for event in &events {
            println!("{}", event.render());
            let note = mchose::key_capture::scan_note(event.scan);
            if !note.is_empty() {
                println!("           ↳ {note}");
            }
        }
        total += events.len();
        std::thread::sleep(Duration::from_millis(40));
    }
    capture.stop();
    println!("\n{total} event(s) captured");
}
