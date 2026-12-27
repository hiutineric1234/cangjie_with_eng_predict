//! A minimal private ITextStoreACP hosted by the real Windows TSF manager.
//! No global profile registration, desktop keystrokes or user documents.
use super::{service::Service, setup::*};
use std::{
    cell::{Cell, RefCell},
    ptr,
    rc::Rc,
    time::Instant,
};
use windows::{
    core::*,
    Win32::{Foundation::*, System::Com::*, UI::TextServices::*},
};

#[implement(ITfLangBarItemSink)]
struct Indicator {
    notices: Rc<Cell<usize>>,
    flags: Rc<Cell<u32>>,
}
impl ITfLangBarItemSink_Impl for Indicator_Impl {
    fn OnUpdate(&self, mask: u32) -> Result<()> {
        self.notices.set(self.notices.get() + 1);
        self.flags.set(mask);
        Ok(())
    }
}

#[derive(Default)]
struct Memory {
    hwnd: Cell<HWND>,
    text: RefCell<Vec<u16>>,
    sel: Cell<(i32, i32)>,
    sink: RefCell<Option<ITextStoreACPSink>>,
    read_only: Cell<bool>,
    refuse_composition: Cell<bool>,
    refuse_insertion: Cell<bool>,
    active: Cell<bool>,
    locked: Cell<bool>,
}
impl Memory {
    fn value(&self) -> String {
        String::from_utf16_lossy(&self.text.borrow())
    }
    fn replace(&self, a: i32, b: i32, p: &PCWSTR, n: u32) -> Result<TS_TEXTCHANGE> {
        if self.read_only.get() {
            return Err(TS_E_READONLY.into());
        }
        let mut text = self.text.borrow_mut();
        if a < 0 || b < a || b as usize > text.len() {
            return Err(TS_E_INVALIDPOS.into());
        }
        let insert = if n == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(p.as_ptr(), n as usize) }
        };
        text.splice(a as usize..b as usize, insert.iter().copied());
        self.sel.set((a, a + n as i32));
        Ok(TS_TEXTCHANGE {
            acpStart: a,
            acpOldEnd: b,
            acpNewEnd: a + n as i32,
        })
    }
}
#[implement(ITextStoreACP, ITfContextOwnerCompositionSink)]
struct Editor {
    mem: Rc<Memory>,
}
impl ITfContextOwnerCompositionSink_Impl for Editor_Impl {
    fn OnStartComposition(&self, _: Ref<ITfCompositionView>) -> Result<BOOL> {
        if self.mem.refuse_composition.get() {
            return Ok(false.into());
        }
        self.mem.active.set(true);
        Ok(true.into())
    }
    fn OnEndComposition(&self, _: Ref<ITfCompositionView>) -> Result<()> {
        self.mem.active.set(false);
        Ok(())
    }
    fn OnUpdateComposition(&self, _: Ref<ITfCompositionView>, _: Ref<ITfRange>) -> Result<()> {
        Ok(())
    }
}
impl ITextStoreACP_Impl for Editor_Impl {
    fn AdviseSink(&self, _: *const GUID, p: Ref<IUnknown>, _: u32) -> Result<()> {
        self.mem.sink.replace(Some(p.ok()?.cast()?));
        Ok(())
    }
    fn UnadviseSink(&self, _: Ref<IUnknown>) -> Result<()> {
        self.mem.sink.take();
        Ok(())
    }
    fn RequestLock(&self, f: u32) -> Result<HRESULT> {
        if self.mem.locked.replace(true) {
            return Ok(TS_E_SYNCHRONOUS);
        }
        let sink = self.mem.sink.borrow().clone().ok_or(E_FAIL)?;
        let ret = unsafe { sink.OnLockGranted(TEXT_STORE_LOCK_FLAGS(f)) };
        self.mem.locked.set(false);
        Ok(ret.map_or_else(|e| e.code(), |_| S_OK))
    }
    fn GetStatus(&self) -> Result<TS_STATUS> {
        Ok(TS_STATUS {
            dwDynamicFlags: if self.mem.read_only.get() {
                TS_SD_READONLY
            } else {
                0
            },
            dwStaticFlags: TS_SS_NOHIDDENTEXT,
        })
    }
    fn QueryInsert(&self, a: i32, b: i32, _: u32, l: *mut i32, r: *mut i32) -> Result<()> {
        unsafe {
            *l = a;
            *r = b
        };
        Ok(())
    }
    fn GetSelection(&self, _: u32, n: u32, p: *mut TS_SELECTION_ACP, got: *mut u32) -> Result<()> {
        let (a, b) = self.mem.sel.get();
        unsafe {
            *got = n.min(1);
            if n > 0 {
                *p = TS_SELECTION_ACP {
                    acpStart: a,
                    acpEnd: b,
                    style: TS_SELECTIONSTYLE {
                        ase: TS_AE_END,
                        fInterimChar: false.into(),
                    },
                }
            }
        }
        Ok(())
    }
    fn SetSelection(&self, n: u32, p: *const TS_SELECTION_ACP) -> Result<()> {
        if n > 0 {
            unsafe { self.mem.sel.set(((*p).acpStart, (*p).acpEnd)) }
        }
        Ok(())
    }
    fn GetText(
        &self,
        a: i32,
        b: i32,
        out: PWSTR,
        len: u32,
        n: *mut u32,
        r: *mut TS_RUNINFO,
        cap: u32,
        got: *mut u32,
        next: *mut i32,
    ) -> Result<()> {
        let text = self.mem.text.borrow();
        let end = if b < 0 { text.len() as i32 } else { b };
        if a < 0 || end < a || end as usize > text.len() {
            return Err(TS_E_INVALIDPOS.into());
        }
        let size = (end - a) as u32;
        let count = if len == 0 { size } else { size.min(len) };
        unsafe {
            if !out.is_null() && len > 0 {
                ptr::copy_nonoverlapping(text.as_ptr().add(a as usize), out.0, count as usize)
            }
            if !n.is_null() {
                *n = if len == 0 { 0 } else { count }
            }
            if !r.is_null() && cap > 0 {
                *r = TS_RUNINFO {
                    uCount: count,
                    r#type: TS_RT_PLAIN,
                }
            }
            if !got.is_null() {
                *got = u32::from(cap > 0 && count > 0);
            }
            if !next.is_null() {
                *next = a + count as i32
            }
        }
        Ok(())
    }
    fn SetText(&self, _: u32, a: i32, b: i32, p: &PCWSTR, n: u32) -> Result<TS_TEXTCHANGE> {
        self.mem.replace(a, b, p, n)
    }
    fn GetFormattedText(&self, _: i32, _: i32) -> Result<IDataObject> {
        Err(E_NOTIMPL.into())
    }
    fn GetEmbedded(&self, _: i32, _: *const GUID, _: *const GUID) -> Result<IUnknown> {
        Err(TS_E_NOOBJECT.into())
    }
    fn QueryInsertEmbedded(&self, _: *const GUID, _: *const FORMATETC) -> Result<BOOL> {
        Ok(false.into())
    }
    fn InsertEmbedded(&self, _: u32, _: i32, _: i32, _: Ref<IDataObject>) -> Result<TS_TEXTCHANGE> {
        Err(E_NOTIMPL.into())
    }
    fn InsertTextAtSelection(
        &self,
        f: u32,
        p: &PCWSTR,
        n: u32,
        l: *mut i32,
        r: *mut i32,
        ch: *mut TS_TEXTCHANGE,
    ) -> Result<()> {
        if self.mem.refuse_insertion.get() {
            return Err(TS_E_READONLY.into());
        }
        let (a, b) = self.mem.sel.get();
        unsafe {
            if !l.is_null() {
                *l = a
            }
            if !r.is_null() {
                *r = if f & TS_IAS_QUERYONLY != 0 {
                    b
                } else {
                    a + n as i32
                }
            }
            if f & TS_IAS_QUERYONLY == 0 {
                let change = self.mem.replace(a, b, p, n)?;
                if !ch.is_null() {
                    *ch = change
                }
            }
        }
        Ok(())
    }
    fn InsertEmbeddedAtSelection(
        &self,
        _: u32,
        _: Ref<IDataObject>,
        _: *mut i32,
        _: *mut i32,
        _: *mut TS_TEXTCHANGE,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn RequestSupportedAttrs(&self, _: u32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn RequestAttrsAtPosition(&self, _: i32, _: u32, _: *const GUID, _: u32) -> Result<()> {
        Ok(())
    }
    fn RequestAttrsTransitioningAtPosition(
        &self,
        _: i32,
        _: u32,
        _: *const GUID,
        _: u32,
    ) -> Result<()> {
        Ok(())
    }
    fn FindNextAttrTransition(
        &self,
        _: i32,
        b: i32,
        _: u32,
        _: *const GUID,
        _: u32,
        p: *mut i32,
        f: *mut BOOL,
        o: *mut i32,
    ) -> Result<()> {
        unsafe {
            *p = b;
            *f = false.into();
            *o = 0;
        }
        Ok(())
    }
    fn RetrieveRequestedAttrs(&self, _: u32, _: *mut TS_ATTRVAL, n: *mut u32) -> Result<()> {
        unsafe { *n = 0 };
        Ok(())
    }
    fn GetEndACP(&self) -> Result<i32> {
        Ok(self.mem.text.borrow().len() as i32)
    }
    fn GetActiveView(&self) -> Result<u32> {
        Ok(1)
    }
    fn GetACPFromPoint(&self, _: u32, _: *const POINT, _: u32) -> Result<i32> {
        Err(TS_E_INVALIDPOINT.into())
    }
    fn GetTextExt(&self, _: u32, a: i32, b: i32, r: *mut RECT, c: *mut BOOL) -> Result<()> {
        unsafe {
            *r = RECT {
                left: 10 + a * 10,
                top: 40,
                right: 10 + b * 10,
                bottom: 60,
            };
            *c = false.into()
        }
        Ok(())
    }
    fn GetScreenExt(&self, _: u32) -> Result<RECT> {
        Ok(RECT {
            left: 0,
            top: 0,
            right: 600,
            bottom: 300,
        })
    }
    fn GetWnd(&self, _: u32) -> Result<HWND> {
        Ok(self.mem.hwnd.get())
    }
}
unsafe fn run() -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, MSG, PM_REMOVE};
    let flush = || {
        let mut msg = MSG::default();
        for _ in 0..128 {
            if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                break;
            }
            DispatchMessageW(&msg);
        }
    };
    let tm: ITfThreadMgrEx = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
    println!("Initializing thread manager");
    let mut owner = 0;
    tm.ActivateEx(&mut owner, TF_TMAE_NOACTIVATETIP)?;
    println!("Allocating client ID");
    let tid = tm.cast::<ITfClientId>()?.GetClientId(&CLSID)?;
    println!("Creating document");
    let doc = tm.CreateDocumentMgr()?;
    let mem = Rc::new(Memory::default());
    let store: ITextStoreACP = Editor { mem: mem.clone() }.into();
    let mut ctx = None;
    let mut cookie = 0;
    doc.CreateContext(owner, 0, &store, &mut ctx, &mut cookie)?;
    let ctx = ctx.ok_or(E_FAIL)?;
    println!("Focusing temporary document");
    doc.Push(&ctx)?;
    tm.SetFocus(&doc)?;
    let svc = Service::new();
    let state = svc.session.clone();
    state.testing.set(true);
    let tip: ITfTextInputProcessorEx = svc.into();
    let thread: ITfThreadMgr = tm.cast()?;
    println!("Activating TSF service, tid={tid:x}, owner={owner:x}");
    tip.ActivateEx(&thread, tid, TF_TMF_UIELEMENTENABLEDONLY)?;
    println!("Enabling events");
    let sink: ITfKeyEventSink = tip.cast()?;
    sink.OnSetFocus(true)?;
    let send = |k: usize| -> Result<bool> {
        let key = WPARAM(k);
        let mut handled = false;
        if sink.OnTestKeyDown(&ctx, key, LPARAM(1))?.as_bool() {
            handled = sink.OnKeyDown(&ctx, key, LPARAM(1))?.as_bool();
        }
        if sink
            .OnTestKeyUp(&ctx, key, LPARAM(0xc0000001u32 as isize))?
            .as_bool()
        {
            handled |= sink
                .OnKeyUp(&ctx, key, LPARAM(0xc0000001u32 as isize))?
                .as_bool();
        }
        Ok(handled)
    };
    for k in b"ONF" {
        assert!(
            send(*k as usize)?,
            "key {k} was dropped. COM state = {:?}",
            state.engine.borrow().raw
        );
    }
    assert_eq!(mem.value(), "onf");
    assert!(mem.active.get());
    send(32)?;
    assert_eq!(mem.value(), "你");
    assert!(!mem.active.get());
    send(9)?;
    send(49)?;
    assert_eq!(mem.value(), "你好嗎");
    send(16)?;
    assert_eq!(state.engine.borrow().badge(), "EN");
    for k in b"GIT" {
        send(*k as usize)?;
    }
    assert_eq!(mem.value(), "你好嗎git");
    assert!(!send(13)?);
    assert_eq!(mem.value(), "你好嗎git");
    assert!(!mem.active.get());
    for k in b"SIMLAR" {
        send(*k as usize)?;
    }
    send(9)?;
    assert_eq!(mem.value(), "你好嗎gitsimilar ");
    send(16)?;
    assert_eq!(state.engine.borrow().badge(), "中");
    for k in b"OIAR" {
        send(*k as usize)?;
    }
    send(27)?;
    assert_eq!(mem.value(), "你好嗎gitsimilar ");
    println!(
        "TSF ACP edits, composition, focus, Shift switch, Enter and predictions: {}",
        mem.value()
    );
    // Force the game policy without loading, modifying or launching a game.
    state.flags.set(0);
    state.configure(crate::compat::WINDOW, 0);
    let previous = mem.value();
    assert!(state.outside.get());
    for k in b"ONF" {
        assert!(send(*k as usize)?);
    }
    assert_eq!(mem.value(), previous, "unfinished codes reached the host");
    assert!(!mem.active.get());
    assert!(send(32)?);
    assert!(send(49)?);
    assert_eq!(mem.value(), format!("{previous}你好"));
    assert!(send(16)?);
    for k in b"GIT" {
        assert!(!send(*k as usize)?);
    }
    assert!(!send(13)?);
    assert!(send(16)?);
    state.configure(0, 0);
    mem.refuse_composition.set(true);
    assert!(!state.outside.get());
    let previous = mem.value();
    for k in b"OIAR" {
        assert!(send(*k as usize)?, "fallback dropped {k}");
    }
    assert!(state.outside.get());
    assert_eq!(mem.value(), previous);
    assert!(send(9)?);
    assert_eq!(mem.value(), format!("{previous}倉"));
    mem.refuse_composition.set(false);
    sink.OnSetFocus(false)?;
    assert!(!state.outside.get());
    assert!(!send(65)?);
    sink.OnSetFocus(true)?;
    assert!(send(65)?);
    assert!(mem.active.get());
    assert!(send(27)?);
    state.configure(crate::compat::WINDOW, 0);
    mem.refuse_insertion.set(true);
    assert!(!send(65)?);
    assert!(!state.engine.borrow().open());
    mem.refuse_insertion.set(false);
    state.configure(0, 0);
    println!("Compatibility: window-only, automatic fallback, direct English, focus and rejection passed.");
    state.lang_sink.take();
    let count = Rc::new(Cell::new(0usize));
    let mask = Rc::new(Cell::new(0));
    let changes: ITfLangBarItemSink = Indicator {
        notices: count.clone(),
        flags: mask.clone(),
    }
    .into();
    let bar: ITfLangBarItemButton = tip.cast()?;
    let source: ITfSource = tip.cast()?;
    let cookie = source.AdviseSink(&ITfLangBarItemSink::IID, &changes)?;
    let mut elapsed = vec![];
    for i in 0..1000 {
        let before = Instant::now();
        assert!(send(16)?);
        assert_eq!(count.get(), i + 1);
        assert_ne!(mask.get() & TF_LBI_ICON, 0);
        let badge = bar.GetText()?.to_string();
        elapsed.push(before.elapsed().as_nanos());
        assert_eq!(badge, if i % 2 == 0 { "EN" } else { "中" });
    }
    elapsed.sort_unstable();
    println!("TSF Shift tap + item notification + badge read, 1000 samples, no window or settings I/O. p50 / p95 / p99 = {} / {} / {} ns",elapsed[500],elapsed[950],elapsed[990]);
    source.UnadviseSink(cookie)?;
    // Moving between document managers must clear any stale candidates and
    // inline edits. The next document starts in the same language immediately.
    send(16)?;
    send(71)?;
    send(73)?;
    send(84)?;
    let doc2 = tm.CreateDocumentMgr()?;
    let other = Rc::new(Memory::default());
    let editor: ITextStoreACP = Editor { mem: other.clone() }.into();
    let mut ctx2 = None;
    let mut cookie2 = 0;
    doc2.CreateContext(owner, 0, &editor, &mut ctx2, &mut cookie2)?;
    let ctx2 = ctx2.unwrap();
    doc2.Push(&ctx2)?;
    tm.SetFocus(&doc2)?;
    flush();
    assert_eq!(tm.GetFocus()?, doc2);
    // A hidden test thread has no desktop foreground. TSF can change its
    // document without sending the normal foreground focus notifications.
    // The incoming key's ITfContext must therefore be authoritative.
    assert_eq!(state.engine.borrow().badge(), "EN");
    for k in b"FLOW" {
        assert!(sink
            .OnTestKeyDown(&ctx2, WPARAM(*k as usize), LPARAM(1))?
            .as_bool());
        assert_eq!(state.ctx.borrow().as_ref(), Some(&ctx2));
        if *k == b'F' {
            assert!(!state.engine.borrow().open());
            assert!(!mem.active.get());
        }
        assert!(sink
            .OnKeyDown(&ctx2, WPARAM(*k as usize), LPARAM(1))?
            .as_bool());
    }
    assert_eq!(other.value(), "flow");
    assert!(mem.value().ends_with("git"));
    tm.SetFocus(&doc)?;
    flush();
    doc2.Pop(TF_POPF_ALL)?;
    assert_eq!(state.engine.borrow().badge(), "EN");
    assert!(send(16)?);
    for key in b"ONF " {
        assert!(send(*key as usize)?);
    }
    assert!(mem.value().ends_with("git你"));
    assert_eq!(other.value(), "flow");
    let events: ITfThreadMgrEventSink = tip.cast()?;
    events.OnSetFocus(&doc2, &doc)?;
    assert!(!state.engine.borrow().open());
    events.OnSetFocus(&doc, &doc2)?;
    assert_eq!(state.ctx.borrow().as_ref(), Some(&ctx));
    tip.Deactivate()?;
    tm.SetFocus(None)?;
    doc.Pop(TF_POPF_ALL)?;
    tm.Deactivate()?;
    Ok(())
}
#[test]
fn windows_text_store() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = run();
        CoUninitialize();
        result
    }
}

// Bound the check to popups created on our own private test thread.
unsafe fn has_popup() -> bool {
    use windows::Win32::{System::Threading::GetCurrentThreadId, UI::WindowsAndMessaging::*};
    unsafe extern "system" fn check(hwnd: HWND, data: LPARAM) -> BOOL {
        let mut name = [0; 128];
        let n = GetClassNameW(hwnd, &mut name) as usize;
        if String::from_utf16_lossy(&name[..n]).starts_with("CangjieFlow_")
            && IsWindowVisible(hwnd).as_bool()
        {
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if style & WS_EX_NOACTIVATE.0 != 0 {
                *(data.0 as *mut bool) = true;
                return false.into();
            }
        }
        true.into()
    }
    let mut found = false;
    let _ = EnumThreadWindows(
        GetCurrentThreadId(),
        Some(check),
        LPARAM((&mut found as *mut bool) as isize),
    );
    found
}
// Exercise the installed binary via Windows, not a linked-in Service.
// Activation is process-local. No keyboard events are sent to another window.
unsafe fn test_installed() -> Result<()> {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{DispatchMessageW, PeekMessageW, MSG, PM_REMOVE},
    };
    let pump = || {
        let mut msg = MSG::default();
        for _ in 0..64 {
            if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                break;
            }
            DispatchMessageW(&msg);
        }
    };
    let prefs: ITfInputProcessorProfiles =
        CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
    let pm: ITfInputProcessorProfileMgr = prefs.cast()?;
    let mut profile = TF_INPUTPROCESSORPROFILE::default();
    pm.GetProfile(
        TF_PROFILETYPE_INPUTPROCESSOR,
        LANG,
        &CLSID,
        &PROFILE,
        HKL::default(),
        &mut profile,
    )?;
    let description = prefs
        .GetLanguageProfileDescription(&CLSID, LANG, &PROFILE)?
        .to_string();
    let enabled = prefs
        .IsEnabledLanguageProfile(&CLSID, LANG, &PROFILE)?
        .as_bool();
    println!(
        "TSF installed {description}, enabled={enabled}, flags={:x}",
        profile.dwFlags
    );
    assert_eq!(description, NAME);
    assert!(enabled);
    assert_eq!(profile.clsid, CLSID);
    assert_eq!(profile.guidProfile, PROFILE);
    assert_eq!(profile.catid, GUID_TFCAT_TIP_KEYBOARD);
    let boot = GetKeyboardLayout(0);
    let mut layouts = vec![HKL::default(); GetKeyboardLayoutList(None) as usize];
    GetKeyboardLayoutList(Some(&mut layouts));
    if boot.0 as usize as u16 != LANG {
        let target = layouts
            .iter()
            .find(|h| h.0 as usize as u16 == LANG)
            .ok_or(E_FAIL)?;
        ActivateKeyboardLayout(*target, ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0))?;
    }
    let tm: ITfThreadMgrEx = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
    let mut client = 0;
    let check_ui = std::env::var_os("FLOW_TEST_POPUP").is_some();
    tm.ActivateEx(
        &mut client,
        if check_ui {
            0
        } else {
            TF_TMAE_UIELEMENTENABLEDONLY
        },
    )?;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetForegroundWindow, GetSystemMetrics, IsWindow,
        ShowWindow, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNORMAL, WINDOW_STYLE, WS_CAPTION,
        WS_EX_APPWINDOW, WS_SYSMENU,
    };
    let hwnd = CreateWindowExW(
        WS_EX_APPWINDOW,
        w!("STATIC"),
        w!("Cangjie Flow  |  Windows typing test"),
        WS_CAPTION | WS_SYSMENU | WINDOW_STYLE(0x201),
        (GetSystemMetrics(SM_CXSCREEN) - 430) / 2,
        (GetSystemMetrics(SM_CYSCREEN) - 110) / 2,
        430,
        110,
        None,
        None,
        None,
        None,
    )?;
    let doc = tm.CreateDocumentMgr()?;
    let mem = Rc::new(Memory::default());
    mem.hwnd.set(hwnd);
    let _ = tm.AssociateFocus(hwnd, &doc);
    let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
    if GetForegroundWindow() != hwnd {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
    }
    let _ = SetFocus(Some(hwnd));
    println!("Private thread has input focus {}", GetFocus() == hwnd);
    let store: ITextStoreACP = Editor { mem: mem.clone() }.into();
    let mut ctx = None;
    let mut cookie = 0;
    doc.CreateContext(client, 0, &store, &mut ctx, &mut cookie)?;
    let ctx = ctx.ok_or(E_FAIL)?;
    doc.Push(&ctx)?;
    tm.SetFocus(&doc)?;
    pump();
    println!(
        "Private language={:x}, layout={:?}",
        prefs.GetCurrentLanguage()?,
        GetKeyboardLayout(0)
    );
    let activation = pm.ActivateProfile(
        TF_PROFILETYPE_INPUTPROCESSOR,
        LANG,
        &CLSID,
        &PROFILE,
        HKL::default(),
        TF_IPPMF_FORPROCESS,
    );
    println!("Process-local activation {activation:?}");
    activation?;
    pump();
    let km: ITfKeystrokeMgr = tm.cast()?;
    let active = km.GetForeground()?;
    println!("Registered key handler {active:?}");
    assert_eq!(active, CLSID);
    let mut active_profile = TF_INPUTPROCESSORPROFILE::default();
    pm.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut active_profile)?;
    assert_eq!(active_profile.guidProfile, PROFILE);
    let timeout = std::env::var("FLOW_TEST_FOCUS_MS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(10000);
    let started = Instant::now();
    while GetForegroundWindow() != hwnd && started.elapsed().as_millis() < timeout as u128 {
        pump();
        if !IsWindow(Some(hwnd)).as_bool() {
            return Err(E_ABORT.into());
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    pump();
    assert_eq!(
        GetForegroundWindow(),
        hwnd,
        "The test window requires foreground focus."
    );
    let langbar: ITfLangBarItemButton = tm
        .cast::<ITfLangBarItemMgr>()?
        .GetItem(&GUID_LBI_INPUTMODE)?
        .cast()?;
    let check_badge = |expected: &str| -> Result<()> {
        assert_eq!(langbar.GetText()?.to_string(), expected);
        assert!(langbar
            .GetTooltipString()?
            .to_string()
            .starts_with(expected));
        let icon = langbar.GetIcon()?;
        windows::Win32::UI::WindowsAndMessaging::DestroyIcon(icon)?;
        assert_eq!(has_popup(), check_ui);
        Ok(())
    };
    let _ = SetFocus(Some(hwnd));
    tm.SetFocus(&doc)?;
    pump();
    let press = |vk: u8| -> Result<bool> {
        let w = WPARAM(vk as usize);
        let scan = MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC);
        let down = LPARAM((1 | (scan << 16)) as isize);
        let up = LPARAM((0xc0000001u32 | (scan << 16)) as isize);
        let mut eaten = false;
        let test = km.TestKeyDown(w, down)?.as_bool();
        if test {
            eaten = km.KeyDown(w, down)?.as_bool();
        }
        if km.TestKeyUp(w, up)?.as_bool() {
            eaten |= km.KeyUp(w, up)?.as_bool();
        }
        Ok(eaten)
    };
    let opts = read_setting(w!("Options"), 0);
    let mode = read_setting(w!("Mode"), 0);
    if opts == 0 && mode == 0 {
        for vk in b"ONF \t\t" {
            assert!(press(*vk)?, "key {vk} was not handled");
            if *vk == b'N' {
                assert_eq!(has_popup(), check_ui);
            }
        }
        assert_eq!(mem.value(), "你好嗎");
        println!(
            "Windows delivered all six keys to the installed service. Result {}",
            mem.value()
        );
        let t = Instant::now();
        assert!(press(16)?);
        check_badge("EN")?;
        println!(
            "Installed Shift to EN and badge + icon verification {:?} (popup={check_ui})",
            t.elapsed()
        );
        for vk in b"GIT" {
            assert!(press(*vk)?);
        }
        let passed = !press(13)?;
        let t = Instant::now();
        assert!(press(16)?);
        check_badge("中")?;
        println!(
            "Installed Shift to Chinese and badge + icon verification {:?}",
            t.elapsed()
        );
        assert_eq!(GetForegroundWindow(), hwnd);
        if check_ui {
            let timer = Instant::now();
            while has_popup() && timer.elapsed().as_millis() < 2500 {
                pump();
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
            println!("Popup wait {:?}", timer.elapsed());
            assert!(!has_popup());
        }
        assert_eq!(mem.value(), "你好嗎git");
        assert!(passed);
        assert_eq!(read_setting(w!("Mode"), 0), 0);
        if check_ui {
            for _ in 0..3 {
                for language in ["EN", "中"] {
                    assert_eq!(GetForegroundWindow(), hwnd);
                    let t = Instant::now();
                    assert!(press(16)?);
                    check_badge(language)?;
                    let redraw = t.elapsed();
                    while has_popup() && t.elapsed().as_millis() < 1900 {
                        pump();
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    println!(
                        "Switch {language} + status check {redraw:?}, badge duration {:?}",
                        t.elapsed()
                    );
                    assert!(!has_popup());
                }
            }
        }
        println!("Registered Shift, English, Enter and Shift back passed.");
    } else {
        println!("Personal settings present. Only checking activation.");
    }
    tm.SetFocus(None)?;
    doc.Pop(TF_POPF_ALL)?;
    let _ = tm.AssociateFocus(hwnd, None);
    let _ = DestroyWindow(hwnd);
    tm.Deactivate()?;
    if GetKeyboardLayout(0) != boot {
        ActivateKeyboardLayout(boot, ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0))?;
    }
    Ok(())
}
#[test]
#[ignore = "requires the installed Cangjie Flow profile and a private Chinese test thread"]
fn registered_windows_keyboard() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = test_installed();
        CoUninitialize();
        result
    }
}
