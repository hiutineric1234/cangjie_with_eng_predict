"""
Pure-stdlib Windows (Win32) helpers via ctypes:
  - High-DPI awareness for crisp UI rendering
  - Global hotkey listener (Ctrl+Alt+Space by default)
  - Remembering foreground window & sending Unicode text directly into any app via SendInput
"""

import ctypes
import ctypes.wintypes as wt
import threading
import time
from typing import Callable, Optional

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32

# Hotkey modifiers
MOD_ALT = 0x0001
MOD_CONTROL = 0x0002
MOD_SHIFT = 0x0004
MOD_WIN = 0x0008
MOD_NOREPEAT = 0x4000

WM_HOTKEY = 0x0312
WM_QUIT = 0x0012
VK_SPACE = 0x20

# SendInput constants
INPUT_KEYBOARD = 1
KEYEVENTF_KEYUP = 0x0002
KEYEVENTF_UNICODE = 0x0004

ULONG_PTR = ctypes.c_uint64 if ctypes.sizeof(ctypes.c_void_p) == 8 else ctypes.c_uint32


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ("dx", wt.LONG),
        ("dy", wt.LONG),
        ("mouseData", wt.DWORD),
        ("dwFlags", wt.DWORD),
        ("time", wt.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ("wVk", wt.WORD),
        ("wScan", wt.WORD),
        ("dwFlags", wt.DWORD),
        ("time", wt.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class HARDWAREINPUT(ctypes.Structure):
    _fields_ = [
        ("uMsg", wt.DWORD),
        ("wParamL", wt.WORD),
        ("wParamH", wt.WORD),
    ]


class _INPUT_UNION(ctypes.Union):
    _fields_ = [
        ("mi", MOUSEINPUT),
        ("ki", KEYBDINPUT),
        ("hi", HARDWAREINPUT),
    ]


class INPUT(ctypes.Structure):
    _anonymous_ = ("u",)
    _fields_ = [
        ("type", wt.DWORD),
        ("u", _INPUT_UNION),
    ]


def enable_dpi_awareness():
    """Enable per-monitor DPI awareness on Windows 10/11 so tkinter renders crisply."""
    try:
        ctypes.windll.shcore.SetProcessDpiAwareness(2)
    except Exception:
        try:
            user32.SetProcessDPIAware()
        except Exception:
            pass


def get_foreground_window() -> int:
    try:
        return int(user32.GetForegroundWindow())
    except Exception:
        return 0


def focus_window(hwnd: int) -> bool:
    if not hwnd:
        return False
    try:
        if not user32.IsWindow(hwnd):
            return False
        cur_thread = kernel32.GetCurrentThreadId()
        fg_hwnd = user32.GetForegroundWindow()
        fg_thread = user32.GetWindowThreadProcessId(fg_hwnd, None) if fg_hwnd else 0
        target_thread = user32.GetWindowThreadProcessId(hwnd, None)

        attached_fg = False
        attached_target = False
        if fg_thread and fg_thread != cur_thread:
            attached_fg = bool(user32.AttachThreadInput(cur_thread, fg_thread, True))
        if target_thread and target_thread != cur_thread and target_thread != fg_thread:
            attached_target = bool(user32.AttachThreadInput(cur_thread, target_thread, True))

        user32.BringWindowToTop(hwnd)
        user32.SetForegroundWindow(hwnd)

        if attached_target:
            user32.AttachThreadInput(cur_thread, target_thread, False)
        if attached_fg:
            user32.AttachThreadInput(cur_thread, fg_thread, False)
        return True
    except Exception:
        return False


def send_unicode_text(text: str):
    """
    Type arbitrary Unicode text (including Traditional Chinese) directly into
    the currently focused Windows application via SendInput (KEYEVENTF_UNICODE).
    Handles UTF-16 surrogate pairs properly.
    """
    if not text:
        return
    utf16 = text.encode("utf-16-le")
    code_units = [int.from_bytes(utf16[i : i + 2], "little") for i in range(0, len(utf16), 2)]

    inputs = []
    for unit in code_units:
        down = INPUT(type=INPUT_KEYBOARD)
        down.ki = KEYBDINPUT(wVk=0, wScan=unit, dwFlags=KEYEVENTF_UNICODE, time=0, dwExtraInfo=0)
        up = INPUT(type=INPUT_KEYBOARD)
        up.ki = KEYBDINPUT(
            wVk=0,
            wScan=unit,
            dwFlags=KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
            time=0,
            dwExtraInfo=0,
        )
        inputs.append(down)
        inputs.append(up)

    arr = (INPUT * len(inputs))(*inputs)
    user32.SendInput(len(inputs), ctypes.byref(arr), ctypes.sizeof(INPUT))


def commit_text_to_window(target_hwnd: int, text: str, delay_sec: float = 0.06) -> bool:
    """Restore focus to target_hwnd and inject Unicode text directly."""
    if not text:
        return False
    if target_hwnd and focus_window(target_hwnd):
        time.sleep(delay_sec)
        send_unicode_text(text)
        return True
    return False


class GlobalHotkeyThread:
    """Listens for a Windows global hotkey (default: Ctrl+Alt+Space) on a background thread."""

    def __init__(
        self,
        callback: Callable[[], None],
        modifiers: int = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
        vk: int = VK_SPACE,
    ):
        self.callback = callback
        self.modifiers = modifiers
        self.vk = vk
        self._thread: Optional[threading.Thread] = None
        self._thread_id: Optional[int] = None
        self._hotkey_id = 1
        self.registered = False

    def start(self):
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def _run(self):
        self._thread_id = kernel32.GetCurrentThreadId()
        self.registered = bool(
            user32.RegisterHotKey(None, self._hotkey_id, self.modifiers, self.vk)
        )
        if not self.registered:
            return
        msg = wt.MSG()
        try:
            while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) != 0:
                if msg.message == WM_HOTKEY and msg.wParam == self._hotkey_id:
                    try:
                        self.callback()
                    except Exception:
                        pass
        finally:
            user32.UnregisterHotKey(None, self._hotkey_id)

    def stop(self):
        if self._thread_id:
            try:
                user32.PostThreadMessageW(self._thread_id, WM_QUIT, 0, 0)
            except Exception:
                pass
