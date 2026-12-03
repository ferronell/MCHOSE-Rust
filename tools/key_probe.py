"""Global low-level keyboard hook: logs every keypress regardless of focus.

Windows gives the keyboard HID collection to the OS exclusively, so this taps
the OS input stream (WH_KEYBOARD_LL) — the reliable way to prove what the board
actually emits without owning a focused window.
"""
import ctypes, ctypes.wintypes as wt, time, sys

SECS = int(sys.argv[1]) if len(sys.argv) > 1 else 90
OUT = r'C:\Hermes\cache\scratch\key-probe.txt'
log = open(OUT, 'w', buffering=1)

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32
WH_KEYBOARD_LL = 13
WM_KEYDOWN, WM_SYSKEYDOWN = 0x100, 0x104

ULONG_PTR = ctypes.c_size_t

# 64-bit handles must be declared, otherwise the default c_int return truncates
# the module handle and SetWindowsHookExW silently fails.
kernel32.GetModuleHandleW.restype = ctypes.c_void_p
kernel32.GetModuleHandleW.argtypes = [wt.LPCWSTR]
user32.SetWindowsHookExW.restype = ctypes.c_void_p
user32.SetWindowsHookExW.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, wt.DWORD]
user32.CallNextHookEx.restype = ctypes.c_int
user32.CallNextHookEx.argtypes = [ctypes.c_void_p, ctypes.c_int, wt.WPARAM, wt.LPARAM]
user32.UnhookWindowsHookEx.argtypes = [ctypes.c_void_p]


class KBDLLHOOKSTRUCT(ctypes.Structure):
    _fields_ = [
        ('vkCode', wt.DWORD),
        ('scanCode', wt.DWORD),
        ('flags', wt.DWORD),
        ('time', wt.DWORD),
        ('dwExtraInfo', ULONG_PTR),
    ]


HOOKPROC = ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_int, wt.WPARAM, wt.LPARAM)
start = time.time()
records = []


def handler(nCode, wParam, lParam):
    if nCode == 0 and wParam in (WM_KEYDOWN, WM_SYSKEYDOWN):
        kb = ctypes.cast(lParam, ctypes.POINTER(KBDLLHOOKSTRUCT)).contents
        line = (f'{time.time()-start:7.2f}s vk=0x{kb.vkCode:02x} '
                f'({kb.vkCode:3d}) scan=0x{kb.scanCode:02x} flags=0x{kb.flags:x}')
        records.append(line)
        log.write(line + '\n')
    return user32.CallNextHookEx(None, nCode, wParam, lParam)


proc = HOOKPROC(handler)
hook = user32.SetWindowsHookExW(WH_KEYBOARD_LL, proc, kernel32.GetModuleHandleW(None), 0)
print('hook installed:', bool(hook), '->', OUT, flush=True)

msg = wt.MSG()
deadline = time.time() + SECS
while time.time() < deadline:
    while user32.PeekMessageW(ctypes.byref(msg), None, 0, 0, 1):
        user32.TranslateMessage(ctypes.byref(msg))
        user32.DispatchMessageW(ctypes.byref(msg))
    time.sleep(0.02)

user32.UnhookWindowsHookEx(hook)
log.close()
print(f'captured {len(records)} keydowns', flush=True)
