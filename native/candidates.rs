//! TSF candidate lists for editors that render their own UI. Other editors get
//! the service's lightweight, non-activating popup.
use crate::{engine::PAGE, service::Session, setup::Live};
use std::rc::{Rc, Weak};
use windows::{
    core::*,
    Win32::{Foundation::*, UI::TextServices::*},
};

fn manager(s: &Session) -> Option<ITfUIElementMgr> {
    s.manager.borrow().as_ref()?.cast().ok()
}
pub fn end(s: &Session) {
    if let Some(id) = s.ui_id.take() {
        if let Some(m) = manager(s) {
            unsafe {
                let _ = m.EndUIElement(id);
            }
        }
    }
    s.ui_visible.set(true);
}
pub fn update(s: &Rc<Session>) {
    if let Some(mgr) = manager(s) {
        unsafe {
            if let Some(id) = s.ui_id.get() {
                let _ = mgr.UpdateUIElement(id);
            } else {
                let ui: ITfCandidateListUIElementBehavior = List {
                    state: Rc::downgrade(s),
                    _live: Live::new(),
                }
                .into();
                let mut show = BOOL(1);
                let mut id = u32::MAX;
                if mgr.BeginUIElement(&ui, &mut show, &mut id).is_ok() {
                    s.ui_id.set(Some(id));
                    s.ui_visible.set(show.as_bool());
                    let _ = mgr.UpdateUIElement(id);
                }
            }
        }
    }
    if s.ui_visible.get() {
        s.display(false)
    } else {
        s.hide()
    }
}
#[implement(ITfCandidateListUIElementBehavior)]
struct List {
    state: Weak<Session>,
    _live: Live,
}
impl List_Impl {
    fn state(&self) -> Result<Rc<Session>> {
        self.state
            .upgrade()
            .filter(|s| s.engine.borrow().picker.is_none())
            .ok_or_else(|| TF_E_DISCONNECTED.into())
    }
}
impl ITfUIElement_Impl for List_Impl {
    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("Cangjie Flow"))
    }
    fn GetGUID(&self) -> Result<GUID> {
        Ok(GUID::from_u128(0x9a6bfb9f_9b20_435b_8259_26a02f8a7225))
    }
    fn Show(&self, show: BOOL) -> Result<()> {
        let s = self.state()?;
        s.ui_visible.set(show.as_bool());
        if show.as_bool() && s.has_menu() {
            s.display(false)
        } else {
            s.hide()
        };
        Ok(())
    }
    fn IsShown(&self) -> Result<BOOL> {
        let s = self.state()?;
        Ok(
            (s.ui_visible.get()
                && s.has_menu()
                && s.flags.get() & TF_TMF_UIELEMENTENABLEDONLY == 0)
                .into(),
        )
    }
}
impl ITfCandidateListUIElement_Impl for List_Impl {
    fn GetUpdatedFlags(&self) -> Result<u32> {
        Ok(TF_CLUIE_DOCUMENTMGR
            | TF_CLUIE_COUNT
            | TF_CLUIE_SELECTION
            | TF_CLUIE_STRING
            | TF_CLUIE_PAGEINDEX
            | TF_CLUIE_CURRENTPAGE)
    }
    fn GetDocumentMgr(&self) -> Result<ITfDocumentMgr> {
        let ctx = self
            .state()?
            .ctx
            .borrow()
            .clone()
            .ok_or(TF_E_DISCONNECTED)?;
        unsafe { ctx.GetDocumentMgr() }
    }
    fn GetCount(&self) -> Result<u32> {
        Ok(self.state()?.engine.borrow().menu.len() as u32)
    }
    fn GetSelection(&self) -> Result<u32> {
        Ok(self.state()?.engine.borrow().selected as u32)
    }
    fn GetString(&self, index: u32) -> Result<BSTR> {
        let s = self.state()?;
        let engine = s.engine.borrow();
        let c = engine.menu.get(index as usize).ok_or(E_INVALIDARG)?;
        Ok(BSTR::from(c.text.as_str()))
    }
    fn GetPageIndex(&self, p: *mut u32, size: u32, count: *mut u32) -> Result<()> {
        if count.is_null() {
            return Err(E_POINTER.into());
        }
        let n = self.GetCount()?.div_ceil(PAGE as u32);
        unsafe {
            *count = n;
            if !p.is_null() {
                for i in 0..n.min(size) {
                    *p.add(i as usize) = i * PAGE as u32;
                }
            }
        }
        Ok(())
    }
    fn SetPageIndex(&self, _: *const u32, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetCurrentPage(&self) -> Result<u32> {
        Ok(self.GetSelection()? / PAGE as u32)
    }
}
impl ITfCandidateListUIElementBehavior_Impl for List_Impl {
    fn SetSelection(&self, n: u32) -> Result<()> {
        let s = self.state()?;
        if n >= self.GetCount()? {
            return Err(E_INVALIDARG.into());
        }
        let changed = s.engine.borrow().selected != n as usize;
        if changed {
            s.engine.borrow_mut().selected = n as usize;
            update(&s)
        }
        Ok(())
    }
    fn Finalize(&self) -> Result<()> {
        let s = self.state()?;
        let n = s.engine.borrow().selected;
        s.select(n);
        Ok(())
    }
    fn Abort(&self) -> Result<()> {
        let s = self.state()?;
        let ctx = s.ctx.borrow().clone();
        if let Some(c) = ctx {
            s.key(&c, 27, 0, false);
        }
        Ok(())
    }
}
