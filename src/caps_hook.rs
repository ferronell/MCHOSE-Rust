//! Win32 layer for [`crate::caps_chords`]: a low-level keyboard hook plus
//! synthetic key emission. The arbitration logic lives in `caps_chords` so it
//! can be tested without a desktop.
//!
//! Only the UI uses this: Caps passes through untouched when the app is not
//! running, and the hook owns Caps entirely while it is.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW, SendInput, VK_CAPITAL,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::caps_chords::{CapsSettings, ChordOutput, ChordState, HookEvent};
use crate::hid_usage::{usage_to_vk, vk_to_usage};
use crate::macros::MacroAction;

const LLKHF_INJECTED: u32 = 0x10;

struct Shared {
    settings: CapsSettings,
    profile: u8,
    state: ChordState,
    /// Macro bodies read from the board, keyed by slot. The hook replays these
    /// for a macro chord; the board's own macro area is the source of truth.
    macros: BTreeMap<u8, Vec<MacroAction>>,
}

static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();
static RUNNING: AtomicBool = AtomicBool::new(false);
static INSTALL_FAILED: AtomicBool = AtomicBool::new(false);

fn shared() -> &'static Mutex<Shared> {
    SHARED.get_or_init(|| {
        Mutex::new(Shared {
            settings: CapsSettings::load().unwrap_or_default(),
            profile: 0,
            state: ChordState::default(),
            macros: BTreeMap::new(),
        })
    })
}

/// Install the hook on a dedicated thread with its own message loop. Calling it
/// twice is a no-op; the thread never exits, so the hook lives with the process.
pub fn start() {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("caps-chords-hook".into())
        .spawn(|| unsafe {
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), std::ptr::null_mut(), 0);
            if hook.is_null() {
                RUNNING.store(false, Ordering::SeqCst);
                INSTALL_FAILED.store(true, Ordering::SeqCst);
                return;
            }
            let mut message = std::mem::zeroed();
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {}
            UnhookWindowsHookEx(hook);
        });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
        INSTALL_FAILED.store(true, Ordering::SeqCst);
    }
}

pub fn is_running() -> bool {
    status() == HookStatus::Running
}

pub fn update(settings: CapsSettings) {
    if let Ok(mut shared) = shared().lock() {
        shared.settings = settings;
        shared.state.reset();
    }
}

pub fn set_profile(profile: u8) {
    if let Ok(mut shared) = shared().lock()
        && shared.profile != profile
    {
        shared.profile = profile;
        shared.state.reset();
    }
}

/// Upload the macros a chord may replay.
pub fn set_macros(macros: BTreeMap<u8, Vec<MacroAction>>) {
    if let Ok(mut shared) = shared().lock() {
        shared.macros = macros;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HookStatus {
    Running,
    InstallFailed,
    Starting,
}

pub fn status() -> HookStatus {
    match (
        RUNNING.load(Ordering::SeqCst),
        INSTALL_FAILED.load(Ordering::SeqCst),
    ) {
        (_, true) => HookStatus::InstallFailed,
        (true, false) => HookStatus::Running,
        (false, false) => HookStatus::Starting,
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { hook_proc_inner(code, wparam, lparam) }
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn hook_proc_inner(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let next = |code, wparam, lparam| unsafe {
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    };
    if code < 0 {
        return next(code, wparam, lparam);
    }
    let info = unsafe {
        &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::KBDLLHOOKSTRUCT)
    };
    let injected = info.flags & LLKHF_INJECTED != 0;
    let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    let up = matches!(wparam as u32, WM_KEYUP | WM_SYSKEYUP);
    if !down && !up {
        return next(code, wparam, lparam);
    }

    let Ok(mut shared) = shared().lock() else {
        return next(code, wparam, lparam);
    };
    if !shared.settings.enabled {
        return next(code, wparam, lparam);
    }

    let is_caps = info.vkCode == VK_CAPITAL as u32;
    let event = if is_caps {
        shared.state.caps(down, injected)
    } else {
        match vk_to_usage(info.vkCode as u16) {
            Some(usage) => {
                let profile = shared.profile;
                let settings = shared.settings.clone();
                shared.state.key(profile, usage, down, injected, &settings)
            }
            None => HookEvent::None,
        }
    };

    // Macro playback sleeps, so it must run off the hook thread: blocking here
    // would stall every keystroke system-wide.
    let replay = match event {
        HookEvent::Replace(ChordOutput::Macro(slot), true) => shared.macros.get(&slot).cloned(),
        _ => None,
    };
    drop(shared);

    match event {
        HookEvent::None => {
            if is_caps && !injected {
                // Caps is swallowed while the hook is enabled; taps are emitted
                // atomically on release by the state machine.
                1
            } else {
                next(code, wparam, lparam)
            }
        }
        HookEvent::CapsTap => {
            emit_usage(0x39, true);
            emit_usage(0x39, false);
            1
        }
        HookEvent::ReleaseAll(held) => {
            for output in held {
                if let ChordOutput::Key(usage) = output {
                    emit_usage(usage, false);
                }
            }
            1
        }
        HookEvent::Replace(output, press) => {
            match output {
                ChordOutput::Key(usage) => emit_usage(usage, press),
                ChordOutput::Macro(_) => {
                    if press && let Some(actions) = replay {
                        std::thread::spawn(move || replay_macro(&actions));
                    }
                }
            }
            1
        }
    }
}

fn replay_macro(actions: &[MacroAction]) {
    for action in actions {
        match action {
            MacroAction::Delay(ms) => {
                std::thread::sleep(std::time::Duration::from_millis(*ms as u64))
            }
            MacroAction::Key { usage, down, .. } | MacroAction::Modifier { usage, down } => {
                emit_usage(*usage, *down);
            }
            // Mouse buttons are not emitted from a keyboard hook; a macro that
            // contains one must be played by the board, not a Caps chord.
            MacroAction::Mouse { .. } => {}
        }
    }
}

/// Emit a HID usage as a scan-code key event (layout independent).
fn emit_usage(usage: u8, press: bool) {
    let Some(vk) = usage_to_vk(usage) else {
        return;
    };
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC_EX) } as u16;
    if scan == 0 {
        return;
    }
    let mut flags: KEYBD_EVENT_FLAGS = KEYEVENTF_SCANCODE;
    if !press {
        flags |= KEYEVENTF_KEYUP;
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Press and release a usage, used by the UI's self-test.
#[allow(dead_code)]
pub fn tap_usage(usage: u8) {
    emit_usage(usage, true);
    std::thread::sleep(std::time::Duration::from_millis(20));
    emit_usage(usage, false);
}
