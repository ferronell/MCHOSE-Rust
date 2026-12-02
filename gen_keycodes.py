"""Generate src/keycodes.rs from the vendor M-HUB key table (re/keytypes.json).

Wire encoding, verified on hardware (examples/record_encoding.rs):
  type 0x10 -> HID keyboard page, code1 = modifier mask, code2 = usage
  type 0x30 -> HID consumer page,  code1/code2 = usage low/high
  type 0xF0 -> vendor/advanced function, code1 = function id

Consumer ids come from the vendor table and are confirmed by the board's own
default layers (brightness 111/112, volume 233/234, transport 181..183,
play/pause 205, mute 226). Advanced ids are only emitted where a default layer
on this board proves them.

Do not hand-edit src/keycodes.rs; re-run this script.
"""

import json

ROOT = r"C:\Users\nell\Projects\MCHOSE-Rust"
KT = json.load(open(rf"{ROOT}\docs\vendor-keytypes.json", encoding="utf-8"))
BY_NAME = {e["name"]: e for e in KT}

WIRE_KEYBOARD = 0x10
WIRE_CONSUMER = 0x30
WIRE_SPECIAL = 0xF0

SPECIAL_IDS = {
    "LockWin": 0x02,
    "Win": 0x04,
    "Mac": 0x05,
    "Empty": 0xFF,
}

LABEL = {
    "KC_EMPTY": "Empty", "KC_ESCAPE": "Esc", "KC_BACKSPACE": "Bksp",
    "KC_TAB": "Tab", "KC_SPACE": "Space", "KC_ENTER": "Enter",
    "KC_CAPS_LOCK": "Caps", "KC_MINUS": "-", "KC_EQUAL": "=",
    "KC_BRACKET_LEFT": "[", "KC_BRACKET_RIGHT": "]", "KC_BACKSLASH": "\\",
    "KC_SEMICOLON": ";", "KC_QUOTE": "'", "KC_BACKQUOTE": "`",
    "KC_COMMA": ",", "KC_PERIOD": ".", "KC_SLASH": "/",
    "KC_PRINT_SCREEN": "PrtSc", "KC_SCROLL_LOCK": "ScrLk", "KC_PAUSE": "Pause",
    "KC_INSERT": "Ins", "KC_DELETE": "Del", "KC_HOME": "Home", "KC_END": "End",
    "KC_PAGEUP": "PgUp", "KC_PAGEDOWN": "PgDn",
    "KC_ARROW_UP": "Up", "KC_ARROW_DOWN": "Down",
    "KC_ARROW_LEFT": "Left", "KC_ARROW_RIGHT": "Right",
    "KC_CONTEXT_MENU": "Menu", "KC_CONTROL_LEFT": "LCtrl", "KC_SHIFT_LEFT": "LShift",
    "KC_ALT_LEFT": "LAlt", "KC_META_LEFT": "LWin", "KC_CONTROL_RIGHT": "RCtrl",
    "KC_SHIFT_RIGHT": "RShift", "KC_ALT_RIGHT": "RAlt", "KC_META_RIGHT": "RWin",
    "KC_NUM_LOCK": "NumLock",
}

CONSUMER_LABEL = {
    "MEDIA_BRIGHTNESS_ADD": "Brightness +",
    "MEDIA_BRIGHTNESS_SUBTRACT": "Brightness -",
    "MEDIA_WEB_SEARCH": "Search",
    "MEDIA_WEB_HOME": "Browser Home",
    "MEDIA_WEB_BACK": "Browser Back",
    "MEDIA_WEB_FORWARD": "Browser Fwd",
    "MEDIA_WEB_STOP": "Browser Stop",
    "MEDIA_WEB_REFRESH": "Browser Reload",
    "MEDIA_WEB_FAVORITE": "Browser Favs",
    "MEDIA_MEDIA": "Media Player",
    "MEDIA_EMAIL": "Email",
    "MEDIA_COMPUTER": "This PC",
    "MEDIA_TRACK_NEXT": "Next Track",
    "MEDIA_TRACK_PREVIOUS": "Prev Track",
    "MEDIA_STOP": "Stop",
    "MEDIA_PLAY_PAUSE": "Play/Pause",
    "AUDIO_VOLUME_MUTE": "Mute",
    "AUDIO_VOLUME_UP": "Volume +",
    "AUDIO_VOLUME_DOWN": "Volume -",
    "MEDIA_MISSION_CONTROL": "Mission Ctrl",
    "MEDIA_SIRI": "Siri",
    "MEDIA_LAUNCHPAD": "Launchpad",
    "MEDIA_CALCULATOR": "Calc",
}

SHORTCUT_LABEL = {
    "SHORTCUT_ZOOM_OUT": "Zoom Out", "SHORTCUT_ZOOM_IN": "Zoom In",
    "SHORTCUT_RESETTING": "Reset View", "SHORTCUT_RECOVER": "Recover",
    "SHORTCUT_REPEAL": "Undo", "SHORTCUT_SELECT_ALL": "Select All",
    "SHORTCUT_NEW": "New", "SHORTCUT_COPY": "Copy", "SHORTCUT_CUT": "Cut",
    "SHORTCUT_PASTE": "Paste", "SHORTCUT_SAVE": "Save", "SHORTCUT_OPEN": "Open",
    "SHORTCUT_NEW_ITEM": "New Item", "SHORTCUT_CLOSE_ITEM": "Close Item",
    "SHORTCUT_FORWARD": "Forward", "SHORTCUT_BACKWARD": "Back",
    "SHORTCUT_CONV_OR_SWITCH": "IME Switch",
    "SHORTCUT_SHOW_DESKTOP": "Show Desktop",
    "SHORTCUT_FILE_EXPLORER": "File Explorer",
    "SHORTCUT_WIN_SETTINGS_CENTER": "Win Settings",
    "SHORTCUT_LOCK_COMPUTER": "Lock PC",
    "SHORTCUT_PROJECT_TO_OTHER_DEVICES": "Project",
    "SHORTCUT_JUMP_TO_TRAY": "Jump Tray",
    "SHORTCUT_LAUNCH_XBOX_GAME_BAR": "Xbox Bar",
    "SHORTCUT_SAVE_OR_SEARCH": "Search",
    "SHORTCUT_DISPLAY_SETTING": "Display",
    "SHORTCUT_MENU_OR_CUT": "Context Menu",
    "SHORTCUT_EMOJI_BOX": "Emoji",
    "SHORTCUT_START_MENU": "Start Menu",
    "SHORTCUT_TASKBAR": "Taskbar",
    "SHORTCUT_CLOSE_WINDOW": "Close Window",
    "SHORTCUT_SWITCH_NEXT_APPLICATION": "Next App",
    "SHORTCUT_WINDOWS_SECURITY": "Win Security",
    "SHORTCUT_TASK_MANAGER": "Task Manager",
    "SHORTCUT_MAC_ZOOM_OUT": "Zoom Out", "SHORTCUT_MAC_ZOOM_IN": "Zoom In",
    "SHORTCUT_MAC_RESETTING": "Actual Size", "SHORTCUT_MAC_RECOVER": "Redo",
    "SHORTCUT_MAC_REPEAL": "Undo", "SHORTCUT_MAC_NEW": "New",
    "SHORTCUT_MAC_COPY": "Copy", "SHORTCUT_MAC_PASTE": "Paste",
    "SHORTCUT_MAC_OPEN": "Open", "SHORTCUT_MAC_CLOSE_ITEM": "Close Tab",
    "SHORTCUT_MAC_BACKWARD": "Back", "SHORTCUT_MAC_FORWARD": "Forward",
    "SHORTCUT_MAC_DOCK": "Dock", "SHORTCUT_MAC_SHOW_DESKTOP": "Show Desktop",
    "SHORTCUT_MAC_VOICE_OVER": "VoiceOver",
    "SHORTCUT_MAC_REVEAL_FINDER": "Finder",
    "SHORTCUT_MAC_LOCK": "Lock Screen",
    "SHORTCUT_MAC_FOCUS_MENU": "Menu Bar",
    "SHORTCUT_MAC_SPOTLIGHT": "Spotlight",
    "SHORTCUT_MAC_EMOJI": "Emoji",
    "SHORTCUT_MAC_MISSION_CONTROL": "Mission Ctrl",
    "SHORTCUT_MAC_BROWSER_HOME": "Browser Home",
    "SHORTCUT_MAC_COMPUTER": "Computer",
    "SHORTCUT_MAC_BOOKMARKS": "Bookmarks",
    "SHORTCUT_MAC_FORCE_QUIT": "Force Quit",
    "SHORTCUT_MAC_FIND": "Find",
    "SHORTCUT_MAC_SCREENSHOT": "Screenshot",
}

MODIFIERS = [
    ("LCtrl", 0xE0, 0x01), ("LShift", 0xE1, 0x02), ("LAlt", 0xE2, 0x04),
    ("LWin", 0xE3, 0x08), ("RCtrl", 0xE4, 0x10), ("RShift", 0xE5, 0x20),
    ("RAlt", 0xE6, 0x40), ("RWin", 0xE7, 0x80),
]

EXTRA_KB = [
    ("Num /", 0x54), ("Num *", 0x55), ("Num -", 0x56), ("Num +", 0x57),
    ("Num Enter", 0x58), ("Num .", 0x63),
] + [(f"Num {d}", v) for d, v in
     zip("1234567890", (0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F, 0x60, 0x61, 0x62))]


def esc(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def kb_lines(pred, extra=()):
    out, seen = [], set()
    for c in BY_NAME["KeyboardNormal"]["codes"]:
        value = c.get("value")
        if value is None or value == 0 or not pred(value) or value in seen:
            continue
        seen.add(value)
        kc = c.get("keycode") or ""
        label = LABEL.get(kc)
        if label is None and kc.startswith("KC_") and len(kc) <= 6:
            label = kc[3:]
        label = label or (c.get("label") or "").replace("\\n", " ").strip() or kc
        out.append(f"    kb({esc(label)}, {value}),")
    for label, value in extra:
        if value in seen:
            continue
        seen.add(value)
        out.append(f"    kb({esc(label)}, {value}),")
    return out


def consumer_lines(group_name, pred=lambda c: True):
    out, seen = [], set()
    for c in BY_NAME[group_name]["codes"]:
        value = c.get("value")
        if value is None or not pred(c) or value in seen:
            continue
        seen.add(value)
        name = c.get("name") or ""
        label = CONSUMER_LABEL.get(name) or SHORTCUT_LABEL.get(name)
        if label is None:
            label = (c.get("label") or "").strip() or name.replace("_", " ").title()
        out.append(f"    media({esc(label)}, 0x{value:04x}),")
    return out


groups = [
    ("Letters", kb_lines(lambda v: 4 <= v <= 29)),
    ("Numbers", kb_lines(lambda v: 30 <= v <= 39)),
    ("Punctuation", kb_lines(lambda v: v in (45, 46, 47, 48, 49, 51, 52, 53, 54, 55, 56))),
    ("Modifiers",
     [f"    k({esc(l)}, WIRE_KEYBOARD, 0x{m:02x}, 0x00)," for l, _u, m in MODIFIERS]),
    ("Function Keys", kb_lines(lambda v: 58 <= v <= 69)),
    ("Editing & Nav",
     kb_lines(lambda v: v in (40, 41, 42, 43, 44, 57, 70, 71, 72, 73, 74, 75, 76, 77, 79, 80, 81, 82, 83, 101),
              EXTRA_KB)),
    ("Media", consumer_lines("KeyboardMedia")),
    ("Windows Shortcuts",
     consumer_lines("KeyboardShortcut", lambda c: "MAC_" not in (c.get("name") or ""))),
    ("Mac Shortcuts",
     consumer_lines("KeyboardShortcut", lambda c: "MAC_" in (c.get("name") or ""))),
    ("System",
     [
         f"    k({esc('Lock Win')}, WIRE_SPECIAL, 0x{SPECIAL_IDS['LockWin']:02x}, 0x00),",
         f"    k({esc('Win Layer')}, WIRE_SPECIAL, 0x{SPECIAL_IDS['Win']:02x}, 0x00),",
         f"    k({esc('Mac Layer')}, WIRE_SPECIAL, 0x{SPECIAL_IDS['Mac']:02x}, 0x00),",
         f"    k({esc('Fn')}, 0x32, 0x01, 0x00),",
         f"    k({esc('Empty')}, WIRE_SPECIAL, 0x{SPECIAL_IDS['Empty']:02x}, 0x00),",
     ]),
]

body = [
    "//! Assignable key functions for the ACE68 V2-III.",
    "//!",
    "//! Generated from the M-HUB vendor key table (`re/keytypes.json`) and mapped onto",
    "//! the wire encoding this firmware stores, verified on hardware:",
    "//! `0x10` keyboard page, `0x30` consumer page, `0xF0` vendor function.",
    "//!",
    "//! Regenerate with `python gen_keycodes.py`; do not hand-edit.",
    "",
    "use crate::ace68::KeyRecord;",
    "",
    "/// HID keyboard-page record type.",
    "pub const WIRE_KEYBOARD: u8 = 0x10;",
    "/// HID consumer-page record type.",
    "pub const WIRE_CONSUMER: u8 = 0x30;",
    "/// Vendor/advanced function record type (id in `code1`).",
    "pub const WIRE_SPECIAL: u8 = 0xF0;",
    "",
    "/// One assignable key function.",
    "#[derive(Clone, Copy, Debug, Eq, PartialEq)]",
    "pub struct FnKey {",
    "    pub label: &'static str,",
    "    pub record: KeyRecord,",
    "}",
    "",
    "const fn k(label: &'static str, key_type: u8, code1: u8, code2: u8) -> FnKey {",
    "    FnKey {",
    "        label,",
    "        record: KeyRecord { key_type, code1, code2 },",
    "    }",
    "}",
    "",
    "/// Keyboard-page usage with no modifier mask.",
    "const fn kb(label: &'static str, usage: u8) -> FnKey {",
    "    k(label, WIRE_KEYBOARD, 0, usage)",
    "}",
    "",
    "/// Consumer-page usage (media, shortcuts).",
    "const fn media(label: &'static str, usage: u16) -> FnKey {",
    "    k(label, WIRE_CONSUMER, (usage & 0xff) as u8, (usage >> 8) as u8)",
    "}",
    "",
]

for name, lines in groups:
    ident = name.upper().replace(" & ", "_").replace(" ", "_")
    body.append(f"/// {name}.")
    body.append(f"pub const {ident}: &[FnKey] = &[")
    body.extend(lines)
    body.append("];")
    body.append("")

body.append("/// Every picker group, in display order.")
body.append("pub const GROUPS: &[(&str, &[FnKey])] = &[")
for name, _ in groups:
    ident = name.upper().replace(" & ", "_").replace(" ", "_")
    body.append(f'    ("{name}", {ident}),')
body.append("];")
body.append("")
body.append("/// Name a record from the catalogue, if it is one the picker offers.")
body.append("pub fn label_for(record: KeyRecord) -> Option<&'static str> {")
body.append("    GROUPS")
body.append("        .iter()")
body.append("        .flat_map(|(_, keys)| keys.iter())")
body.append("        .find(|key| key.record == record)")
body.append("        .map(|key| key.label)")
body.append("}")
body.append("")

open(rf"{ROOT}\src\keycodes.rs", "w", encoding="utf-8").write("\n".join(body))
print("groups:", [(n, len(l)) for n, l in groups])
print("entries:", sum(len(l) for _, l in groups))
