use crate::{
    candidates, clipboard, compat, edit,
    engine::*,
    hotkeys::Command,
    mode::Memory,
    panel::{Panel, Snapshot},
    setup::{self, Live},
    tools::{ClipState, Tool},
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
    pub mode: Memory,
    game: bool,
    options: Cell<u32>,
    declined: Cell<bool>,
    pub outside: Cell<bool>,
    clipboard: RefCell<Option<clipboard::Read>>,
    generation: Cell<u64>,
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
            mode: Memory::default(),
            game: compat::host_is_league(),
            options: Cell::new(0),
            declined: Cell::new(false),
            outside: Cell::new(false),
            clipboard: RefCell::new(None),
            generation: Cell::new(0),
        }
    }
    pub fn has_menu(&self) -> bool {
        let e = self.engine.borrow();
        e.picker.is_none() && !e.menu.is_empty()
    }
    pub fn reset_input(&self) {
        self.engine.borrow_mut().clear();
        self.cancel_clipboard();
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
            let mut page = Snapshot::capture(&self.engine.borrow(), flash);
            page.show_button &= self.allow_tools();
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
        if !self.mode.enabled() {
            return;
        }
        if !self.testing.get() {
            self.engine.borrow_mut().hotkeys = setup::read_shortcuts();
            self.refresh_mode(setup::read_setting(w!("Options"), self.options.get()));
        } else {
            self.sync_idle();
        }
    }
    // Some hosts reuse a document and skip both focus notifications. Check
    // the shared mode before starting another word, never part-way through one.
    fn sync_idle(&self) {
        self.refresh_mode(self.options.get());
    }
    fn refresh_mode(&self, options: u32) {
        if !self.mode.enabled() || self.editing.get() {
            return;
        }
        {
            let e = self.engine.borrow();
            if !e.raw.is_empty() || e.picker.is_some() {
                return;
            }
        }
        let new_mode = self.mode.read();
        let changed = {
            let e = self.engine.borrow();
            if !e.raw.is_empty() || e.picker.is_some() || self.editing.get() {
                return;
            }
            e.mode != new_mode
        };
        if changed || self.options.get() != options {
            // A continuation from the previous language must not be chosen
            // invisibly by Tab after an external change of language/script.
            self.reset_input();
            self.configure(options, new_mode);
            if changed {
                self.language_changed();
            }
        }
    }
    pub fn configure(&self, opts: u32, mode: u32) {
        self.options.set(opts);
        let outside = compat::outside(opts, self.flags.get(), self.game, self.declined.get());
        self.outside.set(outside);
        self.engine
            .borrow_mut()
            .config(compat::config(opts, outside), mode);
        if self.engine.borrow().tool() != Some(Tool::Clipboard) && self.clipboard.borrow().is_some()
        {
            self.cancel_clipboard();
        }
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
    fn focused_document(self: &Rc<Self>, ctx: &ITfContext) {
        if self.ctx.borrow().as_ref() == Some(ctx) {
            self.load();
        } else {
            self.bind(ctx);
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
            self.focused_document(&c)
        } else {
            self.blur();
            self.load()
        }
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
        self.sync_idle();
        let a = self.engine.borrow_mut().switch();
        let ctx = self.ctx.borrow().clone();
        if let Some(c) = ctx {
            self.apply(&c, a, true);
        } else {
            self.notify_mode();
        }
    }
    fn notify_mode(&self) {
        if self.mode.enabled() {
            let mode = self.engine.borrow().mode;
            self.mode.publish(self.id.get(), mode);
        }
        self.language_changed();
    }
    pub fn tools_button(self: &Rc<Self>) {
        let ctx = self.ctx.borrow().clone();
        let Some(ctx) = ctx else {
            return;
        };
        if !self.allow_tools()
            || self.editing.get()
            || !self.focused(&ctx)
            || edit::blocked(&ctx)
            || self.engine.borrow().options & NO_TOOLS != 0
        {
            return;
        }
        let action = self.engine.borrow_mut().run_command(Command::Menu);
        self.apply(&ctx, action, false);
    }
    fn allow_tools(&self) -> bool {
        !self.game
            && compat::allowed(self.flags.get())
            && !self.private.get()
            && !self.suspended.get()
    }
    fn focused(&self, ctx: &ITfContext) -> bool {
        if self.ctx.borrow().as_ref() != Some(ctx) {
            return false;
        }
        if self.testing.get() {
            return true;
        }
        let manager = self.manager.borrow().clone();
        let top = unsafe {
            manager
                .and_then(|m| m.GetFocus().ok())
                .and_then(|d| d.GetTop().ok())
        };
        top.as_ref() == Some(ctx)
    }
    fn cancel_clipboard(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
        let panel = self.panel.borrow().clone();
        if let Some(p) = panel {
            p.clip_timer(false);
        }
        // Release any WinRT objects without a borrow across a COM call.
        let previous = self.clipboard.take();
        drop(previous);
    }
    fn current_reader(&self, epoch: u64) -> bool {
        self.generation.get() == epoch
            && self.allow_tools()
            && self.engine.borrow().tool() == Some(Tool::Clipboard)
    }
    pub fn poll_clipboard(self: &Rc<Self>) {
        let Some(mut read) = self.clipboard.take() else {
            return;
        };
        let epoch = self.generation.get();
        if !self.current_reader(epoch) || !read.active() {
            self.reset_input();
            return;
        }
        let result = read.poll();
        if !self.current_reader(epoch) {
            return;
        }
        if let Ok(None) = result {
            self.clipboard.replace(Some(read));
            return;
        }
        self.cancel_clipboard();
        let epoch = self.generation.get();
        let ctx = self.ctx.borrow().clone();
        if !ctx
            .as_ref()
            .is_some_and(|c| self.focused(c) && !edit::blocked(c) && edit::probe(self, c))
            || !read.active()
            || !self.current_reader(epoch)
        {
            self.reset_input();
            return;
        }
        let (clips, state) = result
            .ok()
            .flatten()
            .unwrap_or((vec![], ClipState::Unavailable));
        self.engine.borrow_mut().provide_clips(clips, state);
        self.display(false);
    }
    fn present_tool(self: &Rc<Self>, ctx: &ITfContext, request: Option<Tool>) -> bool {
        // The menu is private to this popup. Never hand clipboard contents
        // or personal phrases to an application-owned TSF candidate list.
        candidates::end(self);
        if request.is_some() {
            self.cancel_clipboard();
            if !self.allow_tools()
                || !self.focused(ctx)
                || edit::blocked(ctx)
                || !edit::probe(self, ctx)
            {
                self.engine.borrow_mut().close_tools();
                self.hide();
                return false;
            }
            match request {
                Some(Tool::Phrases) if !self.testing.get() => {
                    let personal = setup::personal_phrases();
                    self.engine.borrow_mut().provide_phrases(&personal);
                }
                Some(Tool::Clipboard) if self.testing.get() => {
                    self.engine.borrow_mut().provide_clips(
                        vec!["Sample text".into(), "一行\r\n兩行".into()],
                        ClipState::Sample,
                    );
                }
                _ => {}
            }
        }
        if self.engine.borrow().picker.is_none() {
            return false;
        }
        self.display(false);
        if self.testing.get() {
            return true;
        }
        let panel = self.panel.borrow().clone();
        let Some(panel) = panel.filter(|p| p.visible()) else {
            self.engine.borrow_mut().close_tools();
            self.cancel_clipboard();
            return false;
        };
        if request == Some(Tool::Clipboard) {
            let epoch = self.generation.get();
            if !self.current_reader(epoch) {
                return true;
            }
            let read = clipboard::Read::begin();
            if !self.current_reader(epoch) {
                return true;
            }
            match read {
                Ok(task) if panel.clip_timer(true) => {
                    self.clipboard.replace(Some(task));
                }
                _ => {
                    self.engine
                        .borrow_mut()
                        .provide_clips(vec![], ClipState::Unavailable);
                    self.display(false);
                }
            }
        }
        true
    }
    fn apply(self: &Rc<Self>, ctx: &ITfContext, a: Action, edit_text: bool) -> bool {
        // Finalizing the old composition can synchronously move focus.
        // Publish the new language before the next app can request it.
        if a.changed_mode {
            self.notify_mode();
        }
        if self.engine.borrow().picker.is_some() {
            return self.present_tool(ctx, a.request);
        }
        if self.clipboard.borrow().is_some() {
            self.cancel_clipboard();
        }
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
        a.eaten
    }
    pub fn key(self: &Rc<Self>, ctx: &ITfContext, k: u32, f: u32, test: bool) -> bool {
        if self.editing.get() || self.suspended.get() || self.flags.get() & TF_TMF_SECUREMODE != 0 {
            return false;
        }
        self.bind(ctx);
        if self.private.get() || edit::blocked(ctx) {
            self.engine.borrow_mut().cancel_shift();
            if self.engine.borrow().picker.is_some() {
                self.reset_input();
            }
            return false;
        }
        if self.moved.replace(false) {
            edit::leave(self, ctx)
        }
        if f & UP == 0 {
            if f & REPEAT == 0 {
                self.sync_idle();
            }
            self.engine.borrow_mut().note_down(k, f)
        }
        let command = self.engine.borrow().command(k, f);
        if !self.allow_tools() && command.and_then(Command::tool).is_some() {
            return false;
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
        let picking = self.engine.borrow().picker.is_some();
        let a = self.engine.borrow_mut().step(k, f);
        // No text has changed for navigation or a script preview.
        let reformat = wanted
            && (matches!(k, 0x21 | 0x22 | 0x26 | 0x28)
                || command == Some(Command::Script)
                || picking && a.commit.is_empty() && !a.changed_mode);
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
        if f & (CTRL | ALT) == (CTRL | ALT) && GetKeyState(0xa5) < 0 {
            f |= ALT_GRAPH;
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
        if !s.testing.get() && flags & TF_TMF_SECUREMODE == 0 {
            s.mode.connect(mgr);
        }
        s.manager.replace(Some(mgr.clone()));
        let keys: ITfKeyEventSink = self.to_interface();
        unsafe {
            if let Err(e) = km.AdviseKeyEventSink(tid, &keys, true) {
                // A private test host deliberately runs with TF_TMAE_NOACTIVATETIP.
                // Exercise its sink directly without changing machine registration.
                if !s.testing.get() {
                    s.mode.disconnect();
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
        s.mode.disconnect();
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
            self.session.focused_document(&c)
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
