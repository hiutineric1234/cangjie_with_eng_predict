use crate::{
    candidates, compat, edit,
    engine::*,
    panel::{Panel, Snapshot},
    setup::{self, Live},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        UI::{Input::KeyboardAndMouse::GetKeyState, TextServices::*},
    },
};

pub struct Session {
    pub id: Cell<u32>,
    pub flags: Cell<u32>,
    pub manager: RefCell<Option<ITfThreadMgr>>,
    pub ctx: RefCell<Option<ITfContext>>,
    pub composition: RefCell<Option<ITfComposition>>,
    watcher: RefCell<Option<(ITfSource, u32)>>,
    pub editing: Cell<bool>,
    pub moved: Cell<bool>,
    pub private: Cell<bool>,
    pub caret: Cell<Option<RECT>>,
    pub engine: RefCell<Engine>,
    pub panel: RefCell<Option<Rc<Panel>>>,
    pub ui_id: Cell<Option<u32>>,
    pub ui_visible: Cell<bool>,
    pub lang_sink: RefCell<Option<ITfLangBarItemSink>>,
    pub suspended: Cell<bool>,
    pub testing: Cell<bool>,
    game: bool,
    options: Cell<u32>,
    declined: Cell<bool>,
    pub outside: Cell<bool>,
}
impl Session {
    pub fn new() -> Self {
        Self {
            id: Cell::new(0),
            flags: Cell::new(0),
            manager: RefCell::new(None),
            ctx: RefCell::new(None),
            composition: RefCell::new(None),
            watcher: RefCell::new(None),
            editing: Cell::new(false),
            moved: Cell::new(false),
            private: Cell::new(false),
            caret: Cell::new(None),
            engine: RefCell::new(Engine::default()),
            panel: RefCell::new(None),
            ui_id: Cell::new(None),
            ui_visible: Cell::new(true),
            lang_sink: RefCell::new(None),
            suspended: Cell::new(false),
            testing: Cell::new(false),
            game: compat::host_is_league(),
            options: Cell::new(0),
            declined: Cell::new(false),
            outside: Cell::new(false),
        }
    }
    pub fn has_menu(&self) -> bool {
        !self.engine.borrow().menu.is_empty()
    }
    pub fn reset_input(&self) {
        self.engine.borrow_mut().clear();
        candidates::end(self);
        self.hide();
    }
    pub fn hide(&self) {
        let panel = self.panel.borrow().clone();
        if let Some(p) = panel {
            p.hide()
        }
    }
    pub fn display(self: &Rc<Self>, flash: bool) {
        if self.testing.get()
            || self.suspended.get()
            || self.private.get()
            || self.flags.get() & (TF_TMF_SECUREMODE | TF_TMF_UIELEMENTENABLEDONLY) != 0
            || !self.ui_visible.get()
        {
            self.hide();
            return;
        }
        if self.panel.borrow().is_none() {
            let p = Panel::new(Rc::downgrade(self)).ok();
            self.panel.replace(p);
        }
        let window = self.panel.borrow().clone();
        if let Some(p) = window {
            // Never hold a RefCell borrow across a window message. Only copy
            // the visible page, including for large Quick character lists.
            let page = Snapshot::capture(&self.engine.borrow(), flash);
            p.show(page, self.caret.get());
        }
    }
    pub fn language_changed(&self) {
        let sink = self.lang_sink.borrow().clone();
        if let Some(s) = sink {
            unsafe {
                let _ = s.OnUpdate(TF_LBI_ICON | TF_LBI_TEXT | TF_LBI_TOOLTIP);
            }
        }
    }
    fn load(&self) {
        if self.testing.get() {
            return;
        }
        let mode = self.engine.borrow().mode;
        let new_mode = setup::read_setting(w!("Mode"), mode) & 3;
        let new_options = setup::read_setting(w!("Options"), self.options.get());
        self.configure(new_options, new_mode);
        if mode != new_mode {
            self.language_changed()
        }
    }
    pub fn configure(&self, opts: u32, mode: u32) {
        self.options.set(opts);
        let outside = compat::outside(opts, self.flags.get(), self.game, self.declined.get());
        self.outside.set(outside);
        self.engine
            .borrow_mut()
            .config(compat::config(opts, outside), mode);
    }
    pub fn can_fallback(&self) -> bool {
        !self.outside.get()
            && compat::outside(self.options.get(), self.flags.get(), self.game, true)
    }
    pub fn use_fallback(&self) {
        self.declined.set(true);
        self.outside.set(true);
        self.engine.borrow_mut().options |= DIRECT_EN;
    }
    fn detach(&self) {
        if let Some((src, cookie)) = self.watcher.take() {
            unsafe {
                let _ = src.UnadviseSink(cookie);
            }
        }
    }
    fn blur(self: &Rc<Self>) {
        self.detach();
        let ctx = self.ctx.take();
        self.reset_input();
        if let Some(c) = ctx {
            edit::leave(self, &c)
        }
        self.declined.set(false);
        let mode = self.engine.borrow().mode;
        self.configure(self.options.get(), mode);
        self.caret.set(None);
        self.private.set(false);
        self.moved.set(false);
    }
    fn bind(self: &Rc<Self>, ctx: &ITfContext) {
        if self.ctx.borrow().as_ref() == Some(ctx) {
            return;
        }
        self.blur();
        self.load();
        self.ctx.replace(Some(ctx.clone()));
        self.watcher.replace(edit::watch(self, ctx));
        if !self.suspended.get() && self.flags.get() & TF_TMF_SECUREMODE == 0 && !edit::blocked(ctx)
        {
            edit::locate(self, ctx);
        }
    }
    fn current(self: &Rc<Self>) {
        let manager = self.manager.borrow().clone();
        let ctx = unsafe {
            manager
                .and_then(|m| m.GetFocus().ok())
                .and_then(|d| d.GetTop().ok())
        };
        if let Some(c) = ctx {
            self.bind(&c)
        } else {
            self.blur()
        }
        self.load();
    }
    pub fn select(self: &Rc<Self>, index: usize) {
        if self.suspended.get() || self.editing.get() || self.private.get() {
            return;
        }
        let ctx = self.ctx.borrow().clone();
        let Some(ctx) = ctx else { return };
        if !self.testing.get() {
            let manager = self.manager.borrow().clone();
            let current = unsafe {
                manager
                    .and_then(|m| m.GetFocus().ok())
                    .and_then(|d| d.GetTop().ok())
            };
            if current.as_ref() != Some(&ctx) {
                self.reset_input();
                return;
            }
        }
        let a = self.engine.borrow_mut().choose(index);
        if a.eaten {
            self.apply(&ctx, a, true);
        }
    }
    pub fn change_mode(self: &Rc<Self>) {
        let a = self.engine.borrow_mut().switch();
        let ctx = self.ctx.borrow().clone();
        if let Some(c) = ctx {
            self.apply(&c, a, true);
        } else {
            self.notify_mode();
        }
    }
    fn notify_mode(&self) {
        self.language_changed();
        if !self.testing.get() {
            setup::save_mode(self.engine.borrow().mode)
        }
    }
    fn apply(self: &Rc<Self>, ctx: &ITfContext, a: Action, edit_text: bool) -> bool {
        let raw = self.engine.borrow().raw.clone();
        if edit_text && self.outside.get() && !raw.is_empty() {
            if !edit::probe(self, ctx) {
                self.reset_input();
                return false;
            }
        } else if edit_text
            && (!a.commit.is_empty() || self.composition.borrow().is_some() || !raw.is_empty())
        {
            if edit::write(self, ctx, &raw, &a.commit).is_err() {
                self.reset_input();
                edit::leave(self, ctx);
                if a.changed_mode {
                    self.notify_mode()
                }
                return false;
            }
            if self.outside.get() && !raw.is_empty() && self.engine.borrow().english() {
                // This editor declined the first English preedit. Give the
                // original key straight back and use direct English here.
                self.reset_input();
                return false;
            }
        }
        if self.has_menu() {
            candidates::update(self);
        } else {
            candidates::end(self);
            if self.outside.get() && !raw.is_empty() {
                self.display(false)
            } else if a.changed_mode && self.engine.borrow().options & NO_FLASH == 0 {
                // Draw immediately. The timer only hides the badge later and
                // never delays the next key or the next mode change.
                self.display(true)
            } else {
                self.hide()
            }
        }
        if self.outside.get() && !raw.is_empty() && self.ui_visible.get() && !self.testing.get() {
            let window = self.panel.borrow().clone();
            if !window.is_some_and(|p| p.visible()) {
                self.reset_input();
                return false;
            }
        }
        if a.changed_mode {
            self.notify_mode()
        }
        a.eaten
    }
    pub fn key(self: &Rc<Self>, ctx: &ITfContext, k: u32, f: u32, test: bool) -> bool {
        if self.editing.get() || self.suspended.get() || self.flags.get() & TF_TMF_SECUREMODE != 0 {
            return false;
        }
        self.bind(ctx);
        if self.private.get() || edit::blocked(ctx) {
            self.engine.borrow_mut().cancel_shift();
            return false;
        }
        if self.moved.replace(false) {
            edit::leave(self, ctx)
        }
        if f & UP == 0 {
            self.engine.borrow_mut().note_down(k, f)
        }
        let wanted = self.engine.borrow().preflight(k, f);
        if test && wanted {
            return true;
        }
        // A pass-through key may need to finalize the current word before the
        // host receives Enter, a shortcut or punctuation. Never synthesize keys.
        if !wanted && is_modifier(k) && f & UP == 0 {
            return false;
        }
        if !wanted && f & UP != 0 {
            if matches!(k, 16 | 160 | 161) {
                self.engine.borrow_mut().cancel_shift()
            }
            return false;
        }
        if !wanted && !self.engine.borrow().open() {
            return false;
        }
        let a = self.engine.borrow_mut().step(k, f);
        // No text has changed for navigation or a script preview.
        let reformat =
            wanted && (matches!(k, 0x21 | 0x22 | 0x26 | 0x28) || k == 0x34 && f & CTRL != 0);
        self.apply(ctx, a, !reformat)
    }
}

fn flags(lp: LPARAM, up: bool) -> u32 {
    unsafe {
        let mut f = if up { UP } else { 0 };
        if lp.0 & (1 << 30) != 0 {
            f |= REPEAT;
        }
        for (vk, flag) in [(16, SHIFT), (17, CTRL), (18, ALT), (91, WIN), (92, WIN)] {
            if GetKeyState(vk) < 0 {
                f |= flag;
            }
        }
        if GetKeyState(20) & 1 != 0 {
            f |= CAPS
        }
        f
    }
}

#[implement(
    ITfTextInputProcessorEx,
    ITfKeyEventSink,
    ITfThreadMgrEventSink,
    ITfThreadFocusSink,
    ITfLangBarItemButton,
    ITfSource
)]
pub struct Service {
    pub session: Rc<Session>,
    cookies: RefCell<Vec<u32>>,
    _live: Live,
}
impl Service {
    pub fn new() -> Self {
        Self {
            session: Rc::new(Session::new()),
            cookies: RefCell::new(vec![]),
            _live: Live::new(),
        }
    }
}
impl Service_Impl {
    fn start(&self, mgr: &ITfThreadMgr, tid: u32, flags: u32) -> Result<()> {
        if self.session.manager.borrow().is_some() {
            self.stop()
        }
        let km: ITfKeystrokeMgr = mgr.cast()?;
        let s = &self.session;
        s.id.set(tid);
        s.flags.set(flags);
        s.suspended.set(false);
        s.load();
        s.manager.replace(Some(mgr.clone()));
        let keys: ITfKeyEventSink = self.to_interface();
        unsafe {
            if let Err(e) = km.AdviseKeyEventSink(tid, &keys, true) {
                // A private test host deliberately runs with TF_TMAE_NOACTIVATETIP.
                // Exercise its sink directly without changing machine registration.
                if !s.testing.get() {
                    s.manager.take();
                    return Err(e);
                }
                #[cfg(test)]
                eprintln!("Unregistered sink in private host: {e:?}");
            }
            if let Ok(src) = mgr.cast::<ITfSource>() {
                let unknown: IUnknown = keys.cast()?;
                for iid in [ITfThreadMgrEventSink::IID, ITfThreadFocusSink::IID] {
                    let attached = src.AdviseSink(&iid, &unknown);
                    if let Ok(cookie) = attached {
                        self.cookies.borrow_mut().push(cookie)
                    }
                }
            }
            if let Ok(lm) = mgr.cast::<ITfLangBarItemMgr>() {
                let item: ITfLangBarItemButton = self.to_interface();
                let _ = lm.AddItem(&item);
            }
        }
        s.current();
        Ok(())
    }
    fn stop(&self) {
        let s = &self.session;
        s.suspended.set(true);
        s.blur();
        let m = s.manager.take();
        if let Some(manager) = m {
            unsafe {
                if let Ok(km) = manager.cast::<ITfKeystrokeMgr>() {
                    let _ = km.UnadviseKeyEventSink(s.id.get());
                }
                if let Ok(src) = manager.cast::<ITfSource>() {
                    for cookie in self.cookies.take() {
                        let _ = src.UnadviseSink(cookie);
                    }
                }
                if let Ok(lm) = manager.cast::<ITfLangBarItemMgr>() {
                    let item: ITfLangBarItemButton = self.to_interface();
                    let _ = lm.RemoveItem(&item);
                }
            }
        }
        s.lang_sink.take();
        s.panel.take();
        s.id.set(0);
    }
    fn key_event(
        &self,
        c: Ref<ITfContext>,
        w: WPARAM,
        l: LPARAM,
        up: bool,
        test: bool,
    ) -> Result<BOOL> {
        let Some(ctx) = c.as_ref() else {
            return Ok(false.into());
        };
        Ok(self.session.key(ctx, w.0 as u32, flags(l, up), test).into())
    }
}
impl ITfTextInputProcessor_Impl for Service_Impl {
    fn Activate(&self, m: Ref<ITfThreadMgr>, id: u32) -> Result<()> {
        let manager = m.ok()?;
        let f = unsafe {
            manager
                .cast::<ITfThreadMgrEx>()
                .and_then(|ex| ex.GetActiveFlags())
                .unwrap_or_default()
        };
        self.start(manager, id, f)
    }
    fn Deactivate(&self) -> Result<()> {
        self.stop();
        Ok(())
    }
}
impl ITfTextInputProcessorEx_Impl for Service_Impl {
    fn ActivateEx(&self, m: Ref<ITfThreadMgr>, id: u32, f: u32) -> Result<()> {
        self.start(m.ok()?, id, f)
    }
}
impl ITfKeyEventSink_Impl for Service_Impl {
    fn OnSetFocus(&self, fg: BOOL) -> Result<()> {
        self.session.suspended.set(!fg.as_bool());
        if fg.as_bool() {
            self.session.current()
        } else {
            self.session.blur()
        }
        Ok(())
    }
    fn OnTestKeyDown(&self, c: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.key_event(c, w, l, false, true)
    }
    fn OnTestKeyUp(&self, c: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.key_event(c, w, l, true, true)
    }
    fn OnKeyDown(&self, c: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.key_event(c, w, l, false, false)
    }
    fn OnKeyUp(&self, c: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.key_event(c, w, l, true, false)
    }
    fn OnPreservedKey(&self, _: Ref<ITfContext>, _: *const GUID) -> Result<BOOL> {
        Ok(false.into())
    }
}
impl ITfThreadFocusSink_Impl for Service_Impl {
    fn OnSetThreadFocus(&self) -> Result<()> {
        self.session.suspended.set(false);
        self.session.current();
        Ok(())
    }
    fn OnKillThreadFocus(&self) -> Result<()> {
        self.session.suspended.set(true);
        self.session.blur();
        Ok(())
    }
}
impl ITfThreadMgrEventSink_Impl for Service_Impl {
    fn OnInitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }
    fn OnUninitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }
    fn OnSetFocus(&self, d: Ref<ITfDocumentMgr>, _: Ref<ITfDocumentMgr>) -> Result<()> {
        if let Some(c) = d.as_ref().and_then(|m| unsafe { m.GetTop().ok() }) {
            self.session.bind(&c)
        } else {
            self.session.blur()
        }
        Ok(())
    }
    fn OnPushContext(&self, _: Ref<ITfContext>) -> Result<()> {
        self.session.current();
        Ok(())
    }
    fn OnPopContext(&self, c: Ref<ITfContext>) -> Result<()> {
        let old = self.session.ctx.borrow().clone();
        if old.as_ref() == c.as_ref() {
            self.session.blur();
        }
        Ok(())
    }
}
