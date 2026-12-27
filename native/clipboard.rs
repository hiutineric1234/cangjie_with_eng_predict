//! On-demand reader for the foreground TSF thread. It never owns the
//! clipboard, installs a listener, enables history or stores an item.
//! Poll WinRT operations from the popup timer instead of blocking input or
//! running a callback after our in-process DLL has been unloaded.
use crate::tools::{ClipState, MAX_CLIPS, MAX_CLIP_UNITS};
use std::time::{Duration, Instant};
use windows::{
    core::*,
    ApplicationModel::DataTransfer::{
        Clipboard, ClipboardHistoryItemsResult, ClipboardHistoryItemsResultStatus as Status,
        DataPackageView, StandardDataFormats,
    },
    Win32::{
        Foundation::HWND,
        System::{DataExchange::*, Threading::GetCurrentProcessId},
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};
use windows_future::{AsyncStatus, IAsyncOperation};

type TextRead = IAsyncOperation<HSTRING>;
type Entries = (Vec<String>, ClipState);
const DEADLINE: Duration = Duration::from_millis(1800);

pub fn foreground() -> Option<HWND> {
    let mut owner = 0;
    unsafe {
        let active = GetForegroundWindow();
        if active.is_invalid() {
            return None;
        }
        GetWindowThreadProcessId(active, Some(&mut owner));
        (owner == GetCurrentProcessId()).then_some(active)
    }
}

fn text(view: DataPackageView) -> Option<TextRead> {
    if !view.Contains(&StandardDataFormats::Text().ok()?).ok()? {
        return None;
    }
    view.GetTextAsync().ok()
}

// When Windows history is off, do not expose a current item marked as
// private by the source. Conservatively omit any item with a history flag,
// including formats where the payload can't be inspected without a read.
fn excluded() -> bool {
    unsafe {
        [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
            w!("Clipboard Viewer Ignore"),
            w!("ClipboardHistoryItemPrivate"),
        ]
        .into_iter()
        .any(|name| {
            let id = RegisterClipboardFormatW(name);
            id == 0 || IsClipboardFormatAvailable(id).is_ok()
        })
    }
}

pub struct Read {
    active: HWND,
    start: Instant,
    history: Option<IAsyncOperation<ClipboardHistoryItemsResult>>,
    reads: Vec<TextRead>,
    current: Option<u32>,
}
impl Read {
    pub fn begin() -> Result<Self> {
        let active = foreground().ok_or(windows::Win32::Foundation::E_ACCESSDENIED)?;
        let start = Instant::now();
        let history = Some(Clipboard::GetHistoryItemsAsync()?);
        Ok(Self {
            active,
            start,
            history,
            reads: vec![],
            current: None,
        })
    }
    pub fn active(&self) -> bool {
        foreground() == Some(self.active)
    }
    fn take_current(&mut self) -> Result<()> {
        let seq = unsafe { GetClipboardSequenceNumber() };
        self.current = Some(seq);
        if seq != 0 && !excluded() {
            if let Some(read) = text(Clipboard::GetContent()?) {
                self.reads.push(read);
            }
        }
        Ok(())
    }
    fn load(&mut self, result: ClipboardHistoryItemsResult) -> Result<()> {
        match result.Status()? {
            Status::Success => {
                let entries = result.Items()?;
                let count = entries.Size()?.min(MAX_CLIPS as u32);
                if count == 0 {
                    return self.take_current();
                }
                for i in 0..count {
                    if let Some(task) = entries
                        .GetAt(i)
                        .and_then(|entry| entry.Content())
                        .ok()
                        .and_then(text)
                    {
                        self.reads.push(task)
                    }
                }
                Ok(())
            }
            Status::ClipboardHistoryDisabled => self.take_current(),
            // Never fall back to a different access path after denial.
            _ => Err(windows::Win32::Foundation::E_ACCESSDENIED.into()),
        }
    }
    pub fn poll(&mut self) -> Result<Option<Entries>> {
        let timed_out = self.start.elapsed() >= DEADLINE;
        if !self.active() {
            return Err(windows::Win32::Foundation::E_ACCESSDENIED.into());
        }
        if let Some(history) = &self.history {
            match history.Status()? {
                AsyncStatus::Started if !timed_out => return Ok(None),
                AsyncStatus::Completed => {
                    let values = history.GetResults()?;
                    self.history = None;
                    self.load(values)?;
                }
                _ => return Err(windows::Win32::Foundation::E_FAIL.into()),
            }
        }
        if !timed_out
            && self
                .reads
                .iter()
                .any(|r| r.Status() == Ok(AsyncStatus::Started))
        {
            return Ok(None);
        }
        if self
            .current
            .is_some_and(|seq| unsafe { seq != GetClipboardSequenceNumber() } || excluded())
        {
            return Ok(Some((vec![], ClipState::Current)));
        }
        let mut entries = vec![];
        for op in &self.reads {
            if op.Status() != Ok(AsyncStatus::Completed) {
                continue;
            }
            if let Ok(value) = op.GetResults() {
                if value.len() <= MAX_CLIP_UNITS {
                    if let Ok(s) = String::from_utf16(&value) {
                        entries.push(s);
                    }
                }
            }
        }
        let state = if self.current.is_some() {
            ClipState::Current
        } else if entries.is_empty() && !self.reads.is_empty() && timed_out {
            ClipState::Unavailable
        } else {
            ClipState::Ready
        };
        Ok(Some((entries, state)))
    }
}
impl Drop for Read {
    fn drop(&mut self) {
        if let Some(op) = self.history.take() {
            let _ = op.Cancel();
        }
        for op in self.reads.drain(..) {
            let _ = op.Cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{
        ApplicationModel::DataTransfer::DataPackage,
        Win32::{System::Com::*, UI::WindowsAndMessaging::*},
    };

    #[test]
    fn desktop_sta_text_operation() -> Result<()> {
        // Read a WinRT DataPackage made entirely within this test. Never
        // call GetContent or SetContent on the Windows clipboard.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        let test = (|| -> Result<()> {
            let package = DataPackage::new()?;
            let expected = " Flow\t你好\r\n☕️ ";
            package.SetText(&HSTRING::from(expected))?;
            let operation = text(package.GetView()?).expect("Text data package");
            let start = Instant::now();
            while operation.Status()? == AsyncStatus::Started && start.elapsed() < DEADLINE {
                unsafe {
                    let mut msg = MSG::default();
                    if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&msg);
                    }
                }
                std::thread::yield_now();
            }
            assert_eq!(operation.Status()?, AsyncStatus::Completed);
            assert_eq!(operation.GetResults()?.to_string(), expected);
            assert!(text(DataPackage::new()?.GetView()?).is_none());
            Ok(())
        })();
        unsafe {
            CoUninitialize();
        }
        test
    }
}
