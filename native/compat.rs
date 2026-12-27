//! A TSF-only fallback for editors that accept completed text but decline
//! inline composition. This looks only at the name of the calling host.
use crate::engine::DIRECT_EN;
use windows::Win32::UI::TextServices::{TF_TMF_SECUREMODE, TF_TMF_UIELEMENTENABLEDONLY};
pub const MASK: u32 = 3 << 20;
pub const STANDARD: u32 = 1 << 20;
pub const WINDOW: u32 = 2 << 20;
pub fn league(name: &str) -> bool {
    name.eq_ignore_ascii_case("League of Legends.exe")
}
pub fn host_is_league() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|file| file.file_name().and_then(|n| n.to_str()).map(league))
        .unwrap_or(false)
}
pub fn allowed(flags: u32) -> bool {
    flags & (TF_TMF_SECUREMODE | TF_TMF_UIELEMENTENABLEDONLY) == 0
}
pub fn outside(opts: u32, flags: u32, game: bool, declined: bool) -> bool {
    if !allowed(flags) {
        return false;
    }
    match opts & MASK {
        STANDARD => false,
        WINDOW => true,
        _ => game || declined,
    }
}
pub fn config(opts: u32, window: bool) -> u32 {
    if window {
        opts | DIRECT_EN
    } else {
        opts
    }
}
#[test]
fn policy() {
    assert!(league("League of Legends.exe"));
    assert!(league("LEAGUE OF LEGENDS.EXE"));
    for file in [
        "LeagueClient.exe",
        "LeagueClientUx.exe",
        "chrome.exe",
        "ChatGPT.exe",
        "Other League of Legends.exe",
    ] {
        assert!(!league(file));
    }
    assert!(!outside(0, 0, false, false));
    assert!(outside(0, 0, true, false));
    assert!(outside(0, 0, false, true));
    assert!(!outside(STANDARD, 0, true, true));
    assert!(outside(WINDOW, 0, false, false));
    for f in [TF_TMF_SECUREMODE, TF_TMF_UIELEMENTENABLEDONLY] {
        assert!(!outside(WINDOW, f, true, true));
        assert!(!outside(0, f, true, true));
    }
    assert_eq!(config(0, true), DIRECT_EN);
    assert_eq!(config(0, false), 0);
}
