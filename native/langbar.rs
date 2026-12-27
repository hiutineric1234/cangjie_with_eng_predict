use crate::{service::Service_Impl, setup};
use windows::Win32::System::Ole::{CONNECT_E_ADVISELIMIT, CONNECT_E_NOCONNECTION};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        UI::{TextServices::*, WindowsAndMessaging::*},
    },
};

impl ITfLangBarItem_Impl for Service_Impl {
    fn GetInfo(&self, info: *mut TF_LANGBARITEMINFO) -> Result<()> {
        if info.is_null() {
            return Err(E_POINTER.into());
        }
        let mut desc = [0u16; 32];
        for (d, c) in desc.iter_mut().zip(setup::NAME.encode_utf16()) {
            *d = c
        }
        unsafe {
            *info = TF_LANGBARITEMINFO {
                clsidService: setup::CLSID,
                guidItem: GUID_LBI_INPUTMODE,
                dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY,
                ulSort: 0,
                szDescription: desc,
            }
        };
        Ok(())
    }
    fn GetStatus(&self) -> Result<u32> {
        Ok(0)
    }
    fn Show(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
    fn GetTooltipString(&self) -> Result<BSTR> {
        let e = self.session.engine.borrow();
        let hint = if e.hotkeys.tap_shift() && e.options & crate::engine::NO_SHIFT == 0 {
            "    Shift"
        } else {
            ""
        };
        Ok(BSTR::from(
            format!("{} · {}{hint}", e.badge(), e.title()).as_str(),
        ))
    }
}
impl ITfLangBarItemButton_Impl for Service_Impl {
    fn OnClick(&self, click: TfLBIClick, _: &POINT, _: *const RECT) -> Result<()> {
        if click == TF_LBI_CLK_LEFT {
            self.session.change_mode()
        }
        Ok(())
    }
    fn InitMenu(&self, _: Ref<ITfMenu>) -> Result<()> {
        Ok(())
    }
    fn OnMenuSelect(&self, _: u32) -> Result<()> {
        Ok(())
    }
    fn GetIcon(&self) -> Result<HICON> {
        let e = self.session.engine.borrow();
        let id = if e.english() {
            103
        } else if e.simple() {
            104
        } else {
            102
        };
        unsafe {
            let icon = LoadIconW(Some(setup::module()?.into()), PCWSTR(id as *const u16))?;
            CopyIcon(icon)
        }
    }
    fn GetText(&self) -> Result<BSTR> {
        Ok(BSTR::from(self.session.engine.borrow().badge()))
    }
}
impl ITfSource_Impl for Service_Impl {
    fn AdviseSink(&self, iid: *const GUID, unknown: Ref<IUnknown>) -> Result<u32> {
        if iid.is_null() {
            return Err(E_POINTER.into());
        }
        if unsafe { *iid } != ITfLangBarItemSink::IID {
            return Err(E_NOINTERFACE.into());
        }
        if self.session.lang_sink.borrow().is_some() {
            return Err(CONNECT_E_ADVISELIMIT.into());
        }
        self.session.lang_sink.replace(Some(unknown.ok()?.cast()?));
        Ok(1)
    }
    fn UnadviseSink(&self, id: u32) -> Result<()> {
        if id != 1 || self.session.lang_sink.take().is_none() {
            return Err(CONNECT_E_NOCONNECTION.into());
        }
        Ok(())
    }
}
