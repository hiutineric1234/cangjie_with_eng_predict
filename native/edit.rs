//! All document changes run inside a TSF edit lock. No keyboard injection,
//! simulated backspaces or clipboard reads.
use crate::{service::Session, setup::Live};
use std::{
    mem::ManuallyDrop,
    ptr,
    rc::{Rc, Weak},
};
use windows::{
    core::*,
    Win32::{Foundation::*, System::Com::CoTaskMemFree, UI::TextServices::*},
};

pub fn blocked(ctx: &ITfContext) -> bool {
    unsafe {
        if ctx
            .GetStatus()
            .is_ok_and(|s| s.dwDynamicFlags & TS_SD_READONLY != 0)
        {
            return true;
        }
        if let Ok(mgr) = ctx.cast::<ITfCompartmentMgr>() {
            for id in [
                GUID_COMPARTMENT_EMPTYCONTEXT,
                GUID_COMPARTMENT_KEYBOARD_DISABLED,
            ] {
                if let Ok(v) = mgr.GetCompartment(&id).and_then(|c| c.GetValue()) {
                    if i32::try_from(&v).unwrap_or(0) != 0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}
unsafe fn selection(ctx: &ITfContext, ec: u32) -> Result<ITfRange> {
    let mut sel = [TF_SELECTION::default()];
    let mut count = 0;
    let res = ctx.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut count);
    let range = ManuallyDrop::take(&mut sel[0].range);
    res?;
    range
        .filter(|_| count == 1)
        .ok_or_else(|| TF_E_EMPTYCONTEXT.into())
}
unsafe fn sensitive(ctx: &ITfContext, ec: u32, range: &ITfRange) -> bool {
    let Ok(value) = ctx
        .GetAppProperty(&GUID_PROP_INPUTSCOPE)
        .and_then(|p| p.GetValue(ec, range))
    else {
        return false;
    };
    let Ok(scope) = IUnknown::try_from(&value).and_then(|u| u.cast::<ITfInputScope>()) else {
        return false;
    };
    let mut items = ptr::null_mut();
    let mut len = 0;
    if scope.GetInputScopes(&mut items, &mut len).is_err() || items.is_null() {
        return false;
    }
    let private = len > 1024
        || std::slice::from_raw_parts(items, len as usize)
            .iter()
            .any(|&x| {
                matches!(
                    x,
                    IS_PASSWORD
                        | IS_PRIVATE
                        | IS_NUMERIC_PASSWORD
                        | IS_NUMERIC_PIN
                        | IS_ALPHANUMERIC_PIN
                        | IS_ALPHANUMERIC_PIN_SET
                )
            });
    CoTaskMemFree(Some(items.cast()));
    private
}
unsafe fn caret(ctx: &ITfContext, ec: u32, range: &ITfRange) -> Option<RECT> {
    let view = ctx.GetActiveView().ok()?;
    let mut rect = RECT::default();
    let mut clipped = BOOL(0);
    view.GetTextExt(ec, range, &mut rect, &mut clipped).ok()?;
    if rect.bottom <= rect.top && rect.left == 0 && rect.top == 0 {
        return None;
    }
    Some(rect)
}
unsafe fn set_caret(ctx: &ITfContext, ec: u32, range: &ITfRange) -> Result<()> {
    let r = range.Clone()?;
    r.Collapse(ec, TF_ANCHOR_END)?;
    let mut s = TF_SELECTION {
        range: ManuallyDrop::new(Some(r)),
        style: TF_SELECTIONSTYLE {
            ase: TF_AE_NONE,
            fInterimChar: false.into(),
        },
    };
    let res = ctx.SetSelection(ec, std::slice::from_ref(&s));
    ManuallyDrop::drop(&mut s.range);
    res
}
#[implement(ITfCompositionSink)]
struct Finish {
    session: Weak<Session>,
    _live: Live,
}
impl ITfCompositionSink_Impl for Finish_Impl {
    fn OnCompositionTerminated(&self, _ec: u32, comp: Ref<ITfComposition>) -> Result<()> {
        if let Some(s) = self.session.upgrade() {
            let active = s
                .composition
                .borrow()
                .as_ref()
                .is_some_and(|c| Some(c) == comp.as_ref());
            if active {
                s.composition.take();
                s.reset_input();
            }
        }
        Ok(())
    }
}

enum Change {
    Preedit(String),
    Final(String),
    Leave,
    Locate,
    Probe,
}
#[implement(ITfEditSession)]
struct Edit {
    s: Rc<Session>,
    ctx: ITfContext,
    change: Change,
    _live: Live,
}
impl ITfEditSession_Impl for Edit_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        unsafe { self.apply(ec) }
    }
}
impl Edit_Impl {
    unsafe fn apply(&self, ec: u32) -> Result<()> {
        let s = &self.s;
        let ctx = &self.ctx;
        let existing = s.composition.borrow().clone();
        if matches!(self.change, Change::Leave) {
            if let Some(comp) = existing {
                s.composition.take();
                return comp.EndComposition(ec);
            }
            return Ok(());
        }
        let selected = selection(ctx, ec)?;
        if sensitive(ctx, ec, &selected) {
            s.private.set(true);
            return Err(E_ACCESSDENIED.into());
        }
        if let Some(r) = caret(ctx, ec, &selected) {
            s.caret.set(Some(r))
        }
        if matches!(self.change, Change::Probe) {
            // Ask the host whether an insertion is available here. QUERYONLY
            // is deliberately non-mutating. Never buffer into a dead field.
            let insert: ITfInsertAtSelection = ctx.cast()?;
            insert.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[0x4e00])?;
            return Ok(());
        }
        let final_text = matches!(self.change, Change::Final(_));
        let raw = match &self.change {
            Change::Preedit(s) | Change::Final(s) => s,
            _ => return Ok(()),
        };
        let text: Vec<u16> = raw.encode_utf16().collect();
        if final_text && existing.is_none() {
            if text.is_empty() {
                return Ok(());
            }
            let insert: ITfInsertAtSelection = ctx.cast()?;
            let range =
                insert.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?;
            // Some editors already move the caret when text is inserted.
            let _ = set_caret(ctx, ec, &range);
        } else {
            let composition = match existing {
                Some(c) => c,
                None => {
                    let sink: ITfCompositionSink = Finish {
                        session: Rc::downgrade(s),
                        _live: Live::new(),
                    }
                    .into();
                    let c = match ctx
                        .cast::<ITfContextComposition>()
                        .and_then(|service| service.StartComposition(ec, &selected, &sink))
                    {
                        Ok(c) => c,
                        Err(err) => {
                            // Only the refusal to START an inline composition
                            // can trigger the fallback. No text has been written.
                            if !s.can_fallback() {
                                return Err(err);
                            }
                            let insert: ITfInsertAtSelection = ctx.cast()?;
                            insert.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &text)?;
                            s.use_fallback();
                            return Ok(());
                        }
                    };
                    s.composition.replace(Some(c.clone()));
                    c
                }
            };
            let range = composition.GetRange()?;
            if let Err(err) = range.SetText(ec, 0, &text) {
                s.composition.take();
                let _ = composition.EndComposition(ec);
                return Err(err);
            }
            let _ = set_caret(ctx, ec, &range);
            if final_text {
                s.composition.take();
                // SetText has committed the user's choice. Never duplicate that
                // key in the editor if the host ended composition concurrently.
                let _ = composition.EndComposition(ec);
            }
        }
        if let Some(r) = selection(ctx, ec).ok().and_then(|r| caret(ctx, ec, &r)) {
            s.caret.set(Some(r))
        }
        Ok(())
    }
}
fn run(s: &Rc<Session>, ctx: &ITfContext, change: Change) -> Result<()> {
    let flags = if matches!(change, Change::Locate) {
        TF_ES_READ
    } else {
        TF_ES_READWRITE
    };
    let edit: ITfEditSession = Edit {
        s: s.clone(),
        ctx: ctx.clone(),
        change,
        _live: Live::new(),
    }
    .into();
    s.editing.set(true);
    let result = unsafe { ctx.RequestEditSession(s.id.get(), &edit, TF_ES_SYNC | flags) }
        .and_then(|hr| hr.ok());
    s.editing.set(false);
    result
}
pub fn write(s: &Rc<Session>, ctx: &ITfContext, raw: &str, commit: &str) -> Result<()> {
    if raw.is_empty() {
        run(s, ctx, Change::Final(commit.into()))
    } else {
        run(s, ctx, Change::Preedit(raw.into()))
    }
}
pub fn locate(s: &Rc<Session>, ctx: &ITfContext) {
    let _ = run(s, ctx, Change::Locate);
}
pub fn probe(s: &Rc<Session>, ctx: &ITfContext) -> bool {
    run(s, ctx, Change::Probe).is_ok()
}
pub fn leave(s: &Rc<Session>, ctx: &ITfContext) {
    if !s.editing.get() && s.composition.borrow().is_some() {
        let _ = run(s, ctx, Change::Leave);
    }
    s.composition.take();
}
#[implement(ITfTextEditSink)]
struct Watch {
    session: Weak<Session>,
    _live: Live,
}
pub fn watch(s: &Rc<Session>, ctx: &ITfContext) -> Option<(ITfSource, u32)> {
    let source = ctx.cast::<ITfSource>().ok()?;
    let sink: ITfTextEditSink = Watch {
        session: Rc::downgrade(s),
        _live: Live::new(),
    }
    .into();
    let cookie = unsafe { source.AdviseSink(&ITfTextEditSink::IID, &sink).ok()? };
    Some((source, cookie))
}
impl ITfTextEditSink_Impl for Watch_Impl {
    fn OnEndEdit(&self, ctx: Ref<ITfContext>, ec: u32, record: Ref<ITfEditRecord>) -> Result<()> {
        let Some(s) = self.session.upgrade() else {
            return Ok(());
        };
        if s.editing.get() {
            return Ok(());
        }
        unsafe {
            if !record.ok()?.GetSelectionStatus()?.as_bool() {
                return Ok(());
            }
            let ctx = ctx.ok()?;
            let range = selection(ctx, ec)?;
            if let Some(r) = caret(ctx, ec, &range) {
                s.caret.set(Some(r))
            }
            let active = s.composition.borrow().clone();
            if let Some(c) = active {
                let current = c.GetRange()?;
                if range.CompareStart(ec, &current, TF_ANCHOR_START)? < 0
                    || range.CompareEnd(ec, &current, TF_ANCHOR_END)? > 0
                {
                    // A read-only OnEndEdit lock cannot end a composition.
                    // Defer cleanup to the next writable key event.
                    s.moved.set(true);
                    s.reset_input();
                }
            } else if s.engine.borrow().open() {
                s.reset_input()
            }
        }
        Ok(())
    }
}
