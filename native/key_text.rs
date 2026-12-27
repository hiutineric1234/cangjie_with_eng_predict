//! Resolve a printable separator using the host thread's keyboard layout.
//! No keyboard state changes, synthesized keys or hard-coded US punctuation.
use crate::engine::{CAPS, SHIFT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub(crate) fn separator(key: u32, flags: u32) -> Option<char> {
    // OEM punctuation, numeric keypad operators, and shifted digits such as @.
    if !matches!(key, 0x6a..=0x6f | 0xba..=0xc0 | 0xdb..=0xdf | 0xe2)
        && !(flags & SHIFT != 0 && (0x30..=0x39).contains(&key))
    {
        return None;
    }
    let mut state = [0u8; 256];
    if flags & SHIFT != 0 {
        state[VK_SHIFT.0 as usize] = 0x80;
    }
    if flags & CAPS != 0 {
        state[VK_CAPITAL.0 as usize] = 1;
    }
    let mut buf = [0u16; 8];
    const NO_STATE_CHANGE: u32 = 4;
    let count = unsafe {
        let layout = GetKeyboardLayout(0);
        let scan = MapVirtualKeyExW(key, MAPVK_VK_TO_VSC, Some(layout));
        ToUnicodeEx(key, scan, &state, &mut buf, NO_STATE_CHANGE, Some(layout))
    };
    // Leave dead keys, multi-character results and other scripts to Windows.
    if count == 1 && buf[0] < 128 && (buf[0] as u8).is_ascii_punctuation() {
        Some(buf[0] as u8 as char)
    } else {
        None
    }
}
