//! The separate settings app uses a private instance of the same engine.
//! It can preview a key without registering an IME or touching another app.
use crate::engine::*;
use std::fmt::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[no_mangle]
pub extern "system" fn FlowCreate(options: u32, mode: u32) -> *mut Engine {
    Box::into_raw(Box::new(Engine::new(options, mode)))
}
#[no_mangle]
pub unsafe extern "system" fn FlowFree(p: *mut Engine) {
    if !p.is_null() {
        drop(Box::from_raw(p));
    }
}
/// 0 = refresh, 1..255 = virtual key, 256..511 = choose by index,
/// 512 = Chinese/English, 513 = script, 514 = clear, 515 = set options.
#[no_mangle]
pub unsafe extern "system" fn FlowDispatch(
    p: *mut Engine,
    key: u32,
    flags: u32,
    buf: *mut u16,
    cap: u32,
) -> i32 {
    if p.is_null() || buf.is_null() || cap < 2 {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let e = &mut *p;
        let a = match key {
            0 => Action::default(),
            1..=255 => e.step(key, flags),
            256..=511 => e.choose((key - 256) as usize),
            512 => e.switch(),
            513 => e.script(),
            514 => {
                e.clear();
                Action::default()
            }
            515 => {
                e.config(flags, e.mode);
                Action::default()
            }
            _ => return -1,
        };
        let mut s = format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            e.mode,
            e.raw,
            e.selected,
            u8::from(a.eaten),
            a.commit,
            e.menu.len(),
            e.title()
        );
        for item in e.menu.iter().skip(e.page_start()).take(PAGE) {
            let _ = writeln!(s, "{}\t{}", item.text, item.detail);
        }
        let mut n = 0;
        for ch in s.encode_utf16() {
            if n + 1 >= cap as usize {
                return -2;
            }
            buf.add(n).write(ch);
            n += 1
        }
        buf.add(n).write(0);
        n as i32
    }))
    .unwrap_or(-3)
}
