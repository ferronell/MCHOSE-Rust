//! Live key-output capture for verifying what the board emits.
//!
//! Windows gives the keyboard HID collection to the OS exclusively, so a
//! `hidapi` read on the config interface sees nothing. A `WH_KEYBOARD_LL` hook
//! taps the OS input stream instead, which is the only reliable way to prove a
//! layer mapping actually fires — and critically, to see the **scan code**:
//! a genuine Numpad 7 arrives as `vk=0x67 scan=0x47`, while a software remapper
//! leaves the original `scan=0x02` ('1') in the stream. Scan codes are what
//! distinguish firmware output from software rewriting.
//!
//! The hook runs on its own thread with a message pump; the GUI drains a
//! shared log.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// One captured keypress.
#[derive(Clone, Debug)]
pub struct KeyEvent {
    /// Milliseconds since the capture started.
    pub elapsed_ms: u128,
    pub vk: u32,
    pub scan: u32,
    pub extended: bool,
    pub up: bool,
}

impl KeyEvent {
    /// A one-line rendering, marking the scan code because that is the whole
    /// point of the panel.
    pub fn render(&self) -> String {
        format!(
            "{:>8.2}s  {:>3} vk=0x{:02x} scan=0x{:02x}{}{}",
            self.elapsed_ms as f64 / 1000.0,
            if self.up { "up" } else { "down" },
            self.vk,
            self.scan,
            if self.extended { " ext" } else { "" },
            if self.vk != 0 {
                format!("  {}", vk_label(self.vk))
            } else {
                String::new()
            }
        )
    }
}

/// Common virtual-key names so the log reads like a keyboard, not a table.
pub fn vk_name(vk: u32) -> &'static str {
    match vk {
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0d => "Enter",
        0x10 => "Shift",
        0x13 => "Pause",
        0x14 => "CapsLock",
        0x1b => "Esc",
        0x20 => "Space",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0x2d => "Insert",
        0x2e => "Delete",
        0x30 => "0",
        0x31 => "1",
        0x32 => "2",
        0x33 => "3",
        0x34 => "4",
        0x35 => "5",
        0x36 => "6",
        0x37 => "7",
        0x38 => "8",
        0x39 => "9",
        0x5b => "LWin",
        0x5c => "RWin",
        0x5d => "Menu",
        0x60 => "Numpad 0",
        0x61 => "Numpad 1",
        0x62 => "Numpad 2",
        0x63 => "Numpad 3",
        0x64 => "Numpad 4",
        0x65 => "Numpad 5",
        0x66 => "Numpad 6",
        0x67 => "Numpad 7",
        0x68 => "Numpad 8",
        0x69 => "Numpad 9",
        0x6a => "Numpad *",
        0x6b => "Numpad +",
        0x6d => "Numpad -",
        0x6e => "Numpad .",
        0x6f => "Numpad /",
        0x70..=0x87 => "F-key",
        0x90 => "NumLock",
        0x91 => "ScrollLock",
        0xa0 => "LShift",
        0xa1 => "RShift",
        0xa2 => "LCtrl",
        0xa3 => "RCtrl",
        0xa4 => "LAlt",
        0xa5 => "RAlt",
        0xba => ";",
        0xbb => "=",
        0xbc => ",",
        0xbd => "-",
        0xbe => ".",
        0xbf => "/",
        0xc0 => "`",
        0xdb => "[",
        0xdc => "\\",
        0xdd => "]",
        0xde => "'",
        _ => "?",
    }
}

/// Name a virtual-key code precisely, including letters and numbered F-keys.
pub fn vk_label(vk: u32) -> String {
    match vk {
        0x41..=0x5a => ((b'A' + (vk - 0x41) as u8) as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x30..=0x39 => ((b'0' + (vk - 0x30) as u8) as char).to_string(),
        _ => vk_name(vk).to_string(),
    }
}

/// A running capture.
pub struct Capture {
    events: Arc<Mutex<Vec<KeyEvent>>>,
    running: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Capture {
    /// Install the hook and pump messages on a background thread.
    pub fn start() -> Self {
        let events = Arc::new(Mutex::new(Vec::new()));
        let running = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        {
            let events = events.clone();
            let running = running.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("key-capture".into())
                .spawn(move || hook_thread(events, running, stop))
                .expect("spawn key-capture thread");
        }
        // Give the thread a moment to install the hook before the GUI reports
        // the capture as live.
        let deadline = Instant::now() + std::time::Duration::from_millis(600);
        while Instant::now() < deadline && !running.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Self {
            events,
            running,
            stop,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Take everything captured since the last call.
    pub fn drain(&self) -> Vec<KeyEvent> {
        match self.events.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(_) => Vec::new(),
        }
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.events.lock() {
            guard.clear();
        }
    }

    /// Total hook callbacks since process start, including ones that could not
    /// reach the sink. Zero here with a live hook means the OS never delivered
    /// a keystroke; non-zero with an empty drain means the sink was missed.
    pub fn callback_hits(&self) -> u64 {
        CALLBACK_HITS.load(Ordering::Relaxed)
    }

    /// Ask the thread to unhook and exit.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop();
    }
}

// Function pointers and the Arc must outlive the hook, so they live in statics.
// `SINK` is only mutated before the hook is installed and only read from the
// hook thread afterwards; `START` is written once for the same reason.
static SINK: Mutex<Option<Arc<Mutex<Vec<KeyEvent>>>>> = Mutex::new(None);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
/// How many times the hook callback actually fired — survives even when the
/// sink could not be reached, which is what distinguishes "no keys arrived"
/// from "keys arrived but were dropped".
pub static CALLBACK_HITS: AtomicU64 = AtomicU64::new(0);

fn hook_thread(
    events: Arc<Mutex<Vec<KeyEvent>>>,
    running: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
) {
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, PeekMessageW, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, PM_REMOVE, WH_KEYBOARD_LL,
    };

    let trace = std::env::var("MCHOSE_CAPTURE_TRACE").is_ok();
    let log = move |message: &str| {
        if trace {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("C:/Hermes/cache/scratch/capture-trace.log")
            {
                let _ = writeln!(file, "{message}");
            }
        }
    };
    log("thread started");
    unsafe extern "system" fn handler(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            CALLBACK_HITS.fetch_add(1, Ordering::Relaxed);
            let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let sink = SINK.lock().ok().and_then(|guard| guard.clone());
            if let (Some(sink), Some(start)) = (sink, START.get()) {
                let down = wparam as u32 == 0x0100 || wparam as u32 == 0x0104;
                let event = KeyEvent {
                    elapsed_ms: start.elapsed().as_millis(),
                    vk: info.vkCode,
                    scan: info.scanCode,
                    extended: info.flags & 0x01 != 0,
                    up: !down,
                };
                if let Ok(mut guard) = sink.lock()
                    && guard.len() < 20_000
                {
                    guard.push(event);
                }
            }
        }
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }

    if let Ok(mut guard) = SINK.lock() {
        *guard = Some(events);
    }
    let _ = START.set(Instant::now());
    log("sink installed");

    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(handler), module, 0);
        if hook.is_null() {
            log("hook install FAILED");
            running.store(false, Ordering::SeqCst);
            return;
        }
            log("hook installed");
        running.store(true, Ordering::SeqCst);

        let mut msg: MSG = std::mem::zeroed();
        while !stop.load(Ordering::SeqCst) {
            // A blocking GetMessageW never returns for low-level hooks on a
            // thread that owns no window, so pump with PeekMessage + a sleep.
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        UnhookWindowsHookEx(hook);
        running.store(false, Ordering::SeqCst);
    }
    if let Ok(mut guard) = SINK.lock() {
        *guard = None;
    }
    log("thread exiting");
}

#[cfg(not(windows))]
fn hook_thread(
    _events: Arc<Mutex<Vec<KeyEvent>>>,
    running: Arc<AtomicBool>,
    _stop: Arc<AtomicBool>,
) {
    running.store(false, Ordering::SeqCst);
}

/// Human-readable scan-code note, e.g. `0x47 -> Numpad 7`.
///
/// This is the check that separates firmware output from software rewriting:
/// a remapper cannot change the scan code in the input stream.
pub fn scan_note(scan: u32) -> &'static str {
    match scan {
        0x00 => "no scan code — a synthetic (software-injected) event, not a real keypress",
        0x02 => "the physical '1' key — a remapper leaves this here",
        0x03 => "the physical '2' key",
        0x04 => "the physical '3' key",
        0x1e => "the physical 'A' key",
        0x20 => "the physical 'D' key",
        0x38 => "a modifier (Alt)",
        0x47 => "Numpad 7 — impossible to fake from software",
        0x48 => "Numpad 8",
        0x49 => "Numpad 9",
        0x4a => "Numpad -",
        0x4b => "Numpad 4",
        0x4c => "Numpad 5",
        0x4d => "Numpad 6",
        0x4e => "Numpad +",
        0x4f => "Numpad 1",
        0x50 => "Numpad 2",
        0x51 => "Numpad 3",
        0x52 => "Numpad 0",
        0x53 => "Numpad .",
        0x57 => "F11",
        0x58 => "F12",
        0x3b => "F1",
        0x3c => "F2",
        0x3d => "F3",
        _ => "",
    }
}
