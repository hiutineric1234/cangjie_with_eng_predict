//! The TSF global compartment is shared between active instances of Flow.
//! It never contains keystrokes, text, window identifiers or app names.
use crate::setup;
use std::cell::{Cell, RefCell};
use windows::{
    core::*,
    Win32::{
        System::{Com::*, Variant::VARIANT},
        UI::TextServices::*,
    },
};

const FLOW_MODE: GUID = GUID::from_u128(0x0feefcec_b52a_47f5_88b6_e00a275ffde5);
const BITS: u32 = 3;
const MASK: u32 = i32::MAX as u32;

// Store one atomic integer in each location. Its low bits remain compatible
// with the original HKCU value. A newer explicit choice wins if just one of
// the two writes succeeded, including inside a restricted editor. No clocks.
fn latest(previous: u32, candidate: u32) -> u32 {
    if candidate > MASK {
        return previous;
    }
    let distance = (candidate >> 2).wrapping_sub(previous >> 2) & (MASK >> 2);
    if previous <= BITS || (candidate > BITS && distance < (1 << 28)) {
        candidate
    } else {
        previous
    }
}

fn next(current: u32, mode: u32) -> u32 {
    let sequence = ((current & !BITS) + 4) & MASK;
    sequence.max(4) | (mode & BITS)
}

fn compartment(manager: &ITfThreadMgr, id: &GUID) -> Result<ITfCompartment> {
    unsafe { manager.GetGlobalCompartment()?.GetCompartment(id) }
}

fn live_value(slot: &ITfCompartment) -> Option<u32> {
    let value = unsafe { slot.GetValue().ok()? };
    i32::try_from(&value)
        .ok()
        .and_then(|i| u32::try_from(i).ok())
        .filter(|i| *i > BITS) // VT_EMPTY converts to zero.
}

fn send(slot: &ITfCompartment, client: u32, data: u32) -> Result<()> {
    unsafe { slot.SetValue(client, &VARIANT::from(data as i32)) }
}

#[derive(Default)]
pub struct Memory {
    slot: RefCell<Option<ITfCompartment>>,
    last: Cell<u32>,
    registry: Cell<bool>,
}
impl Memory {
    pub fn connect(&self, manager: &ITfThreadMgr) {
        self.registry.set(true);
        self.slot.replace(compartment(manager, &FLOW_MODE).ok());
    }
    #[cfg(test)]
    pub fn isolated(&self, slot: &ITfCompartment) {
        assert!(!self.registry.get());
        self.slot.replace(Some(slot.clone()));
    }
    pub fn enabled(&self) -> bool {
        self.registry.get() || self.slot.borrow().is_some()
    }
    pub fn disconnect(&self) {
        self.registry.set(false);
        self.slot.take();
    }
    fn current(&self) -> u32 {
        let mut word = self.last.get();
        if self.registry.get() {
            word = latest(word, setup::read_setting(w!("Mode"), u32::MAX));
        }
        // TSF can re-enter the service. Release all RefCell borrows first.
        let slot = self.slot.borrow().clone();
        if let Some(value) = slot.as_ref().and_then(live_value) {
            word = latest(word, value);
        }
        self.last.set(word);
        word
    }
    pub fn read(&self) -> u32 {
        self.current() & BITS
    }
    pub fn publish(&self, client: u32, mode: u32) -> bool {
        let word = next(self.current(), mode);
        self.last.set(word);
        let persisted = self.registry.get() && setup::save_mode(word);
        let slot = self.slot.borrow().clone();
        if let Some(slot) = slot {
            let _ = send(&slot, client, word);
        }
        persisted
    }
}

// The settings window runs in an STA. Use that thread's manager without
// activating any profile or changing the keyboard selected by Windows.
fn with_settings_memory<T>(action: impl FnOnce(&Memory, u32) -> T) -> T {
    let memory = Memory::default();
    memory.registry.set(true);
    unsafe {
        if let Ok(manager) =
            CoCreateInstance::<_, ITfThreadMgr>(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)
        {
            if let Ok(id) = manager
                .cast::<ITfClientId>()
                .and_then(|c| c.GetClientId(&setup::CLSID))
            {
                memory.connect(&manager);
                return action(&memory, id);
            }
        }
    }
    action(&memory, 0)
}

#[no_mangle]
pub extern "system" fn FlowReadMode() -> u32 {
    with_settings_memory(|m, _| m.read())
}

#[no_mangle]
pub extern "system" fn FlowSaveMode(mode: u32) -> i32 {
    with_settings_memory(|m, client| m.publish(client, mode) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        os::windows::process::CommandExt,
        process::Command,
        time::{Duration, Instant},
    };
    use windows::Win32::{System::Threading::CREATE_NO_WINDOW, UI::WindowsAndMessaging::*};

    #[test]
    fn language_script_and_partial_writes() {
        for old_mode in 0..4 {
            for selected in 0..4 {
                let newer = next(old_mode, selected);
                assert_eq!(newer & BITS, selected);
                assert_eq!(latest(newer, old_mode), newer);
                assert_eq!(latest(old_mode, newer), newer);
                let newest = next(newer, old_mode);
                assert_eq!(latest(newer, newest), newest);
                assert_eq!(latest(newest, newer), newest);
                assert_eq!(latest(newest, u32::MAX), newest);
                assert_eq!(latest(0, old_mode), old_mode);
            }
        }
        assert_eq!(next(MASK, 1), 5);
        assert_eq!(latest(MASK, 5), 5);
        assert_eq!(latest(5, MASK), 5);
    }

    // Exercise the Windows broker across two independent processes. The GUID
    // is fresh for every run, so these checks never toggle the user's IME.
    #[test]
    fn cross_process() -> Result<()> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let result = exchange();
            CoUninitialize();
            result
        }
    }

    unsafe fn exchange() -> Result<()> {
        let tm: ITfThreadMgrEx = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
        let mut owner = 0;
        tm.ActivateEx(&mut owner, TF_TMAE_NOACTIVATETIP)?;
        let client = tm
            .cast::<ITfClientId>()?
            .GetClientId(&crate::setup::CLSID)?;
        const NAME: &str = "FLOW_TEST_SLOT";
        let peer = std::env::var(NAME).ok();
        let id = match &peer {
            Some(hex) => GUID::from_u128(u128::from_str_radix(hex, 16).unwrap()),
            None => CoCreateGuid()?,
        };
        let slot = compartment(&tm.cast()?, &id)?;
        crate::host_test::exchange_editor(&tm, owner, client, &slot, peer.is_some(), || {
            assert_eq!(live_value(&slot), Some(5));
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "mode::tests::cross_process", "--nocapture"])
                .env(NAME, format!("{:032x}", id.to_u128()))
                .creation_flags(CREATE_NO_WINDOW.0)
                .spawn()
                .unwrap();
            let start = Instant::now();
            loop {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
                if let Some(status) = child.try_wait().unwrap() {
                    assert!(status.success(), "TSF peer failed");
                    break;
                }
                if start.elapsed() > Duration::from_secs(10) {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("TSF peer timeout");
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(
                live_value(&slot),
                Some(8),
                "first app must receive Chinese back"
            );
        })?;
        if peer.is_none() {
            let _ = tm.GetGlobalCompartment()?.ClearCompartment(client, &id);
            println!("Two Windows processes shared English then Chinese through TSF.");
        }
        drop(slot);
        tm.Deactivate()
    }
}
