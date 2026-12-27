//! Native controls owned by the test thread. The standalone test is hidden.
//! Only the opt-in installed check needs foreground focus. Both tests send
//! characters solely to the controls they create. Windows supplies the TSF document.
use crate::{
    engine::LANG_EN,
    service::Service,
    setup::{CLSID, LANG, PROFILE},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::*},
        UI::{
            Controls::{EM_GETSEL, EM_SETCUEBANNER, EM_SETSEL},
            Input::KeyboardAndMouse::*,
            TextServices::*,
            WindowsAndMessaging::*,
        },
    },
};

unsafe fn flush() {
    pump_until(|_| false);
}

unsafe fn pump_until(stop: impl Fn(&MSG) -> bool) -> bool {
    let mut msg = MSG::default();
    for _ in 0..100 {
        if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            break;
        }
        if stop(&msg) {
            return true;
        }
        // The test supplies keys through TSF and explicitly sends WM_CHAR
        // when a key is released. Do not translate incidental physical keys
        // from the desktop into additional characters in our test document.
        if matches!(
            msg.message,
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP
        ) {
            continue;
        }
        DispatchMessageW(&msg);
    }
    false
}

unsafe fn contents(field: HWND) -> (String, u32, u32) {
    let mut buf = [0; 128];
    let n = GetWindowTextW(field, &mut buf) as usize;
    let mut start = 0u32;
    let mut end = 0u32;
    SendMessageW(
        field,
        EM_GETSEL,
        Some(WPARAM((&mut start as *mut u32) as usize)),
        Some(LPARAM((&mut end as *mut u32) as isize)),
    );
    (String::from_utf16_lossy(&buf[..n]), start, end)
}

unsafe fn native_field(rich: bool, installed: bool) -> Result<()> {
    let tm: ITfThreadMgrEx = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
    let mut owner = 0;
    tm.ActivateEx(
        &mut owner,
        if installed {
            TF_TMAE_UIELEMENTENABLEDONLY
        } else {
            TF_TMAE_NOACTIVATETIP
        },
    )?;
    let tid = tm.cast::<ITfClientId>()?.GetClientId(&CLSID)?;
    // Activation can restore the desktop's input layout on this thread.
    let _field_layout = ThreadLayout::for_field()?;
    let module = if rich {
        Some(LoadLibraryExW(
            w!("msftedit.dll"),
            None,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        )?)
    } else {
        None
    };
    let hwnd = CreateWindowExW(
        if installed {
            WS_EX_APPWINDOW
        } else {
            WS_EX_TOOLWINDOW
        },
        w!("STATIC"),
        w!("Cangjie Flow  |  Address typing test"),
        WS_CAPTION | WS_SYSMENU,
        200,
        200,
        520,
        100,
        None,
        None,
        None,
        None,
    )?;
    let class = if rich { w!("RICHEDIT50W") } else { w!("EDIT") };
    let field = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class,
        w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        5,
        10,
        490,
        34,
        Some(hwnd),
        Some(HMENU(301 as _)),
        None,
        None,
    )?;
    if rich {
        const EM_SETTEXTMODE: u32 = WM_USER + 89;
        const EM_SETEDITSTYLE: u32 = WM_USER + 204;
        const TM_PLAINTEXT: usize = 1;
        const SES_USECTF: usize = 0x10000;
        assert_eq!(
            SendMessageW(field, EM_SETTEXTMODE, Some(WPARAM(TM_PLAINTEXT)), None).0,
            0
        );
        let style = SendMessageW(
            field,
            EM_SETEDITSTYLE,
            Some(WPARAM(SES_USECTF)),
            Some(LPARAM(SES_USECTF as isize)),
        );
        assert_ne!(style.0 as usize & SES_USECTF, 0);
    } else {
        SendMessageW(
            field,
            EM_SETCUEBANNER,
            Some(WPARAM(1)),
            Some(LPARAM(w!("Search or type an address").0 as isize)),
        );
    }
    if installed {
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        if GetForegroundWindow() != hwnd {
            let _ = SetForegroundWindow(hwnd);
        }
        let start = std::time::Instant::now();
        while GetForegroundWindow() != hwnd && start.elapsed().as_secs() < 35 {
            flush();
            if !IsWindow(Some(hwnd)).as_bool() {
                return Err(E_ABORT.into());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            GetForegroundWindow(),
            hwnd,
            "The installed test needs foreground focus"
        );
    }
    let _ = SetFocus(Some(field));
    assert_eq!(GetFocus(), field);
    // A desktop focus notification can clear the background thread's
    // current document while the hidden test pumps Windows messages.
    let mut document = tm.GetFocus().ok();
    flush();
    if document.is_none() {
        document = tm.GetFocus().ok();
    }
    let mut focus_layout = None;
    if !installed && document.is_none() {
        println!(
            "Waiting for TSF field, rich={rich}, layout={:?}",
            GetKeyboardLayout(0)
        );
        let _ = SetFocus(Some(hwnd));
        focus_layout = Some(ThreadLayout::for_field()?);
        let _ = SetFocus(Some(field));
        document = tm.GetFocus().ok();
        let started = std::time::Instant::now();
        while document.is_none() && started.elapsed().as_millis() < 600 {
            flush();
            document = tm.GetFocus().ok();
            if document.is_none() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        println!(
            "TSF field available={}, layout={:?}",
            document.is_some(),
            GetKeyboardLayout(0)
        );
    }
    if let Some(doc) = &document {
        tm.SetFocus(doc)?;
    }
    let km: ITfKeystrokeMgr = tm.cast()?;
    let (sink, private) = if installed {
        // Use the registered keyboard in this process only. Never change its
        // saved mode, the user's default profile, or another app's document.
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profiles.ActivateProfile(
            TF_PROFILETYPE_INPUTPROCESSOR,
            LANG,
            &CLSID,
            &PROFILE,
            HKL::default(),
            TF_IPPMF_FORPROCESS,
        )?;
        flush();
        assert_eq!(km.GetForeground()?, CLSID);
        // Win32 foreground activation and TSF thread focus are distinct.
        // Wait for the TSF event before delivering the first key.
        let started = std::time::Instant::now();
        while !tm.IsThreadFocus()?.as_bool() && started.elapsed().as_secs() < 3 {
            if GetForegroundWindow() != hwnd {
                return Err(E_ABORT.into());
            }
            flush();
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        assert!(
            tm.IsThreadFocus()?.as_bool(),
            "Waiting for TSF thread focus timed out"
        );
        let _ = SetFocus(Some(field));
        let doc = tm.GetFocus()?;
        tm.SetFocus(&doc)?;
        flush();
        println!(
            "Installed service active, thread focus={:?}, layout={:?}",
            tm.IsThreadFocus(),
            GetKeyboardLayout(0)
        );
        assert_eq!(
            crate::mode::FlowReadMode() & LANG_EN,
            LANG_EN,
            "The installed field check requires EN"
        );
        let item = tm
            .cast::<ITfLangBarItemMgr>()?
            .GetItem(&GUID_LBI_INPUTMODE)?;
        assert_eq!(
            item.cast::<ITfLangBarItemButton>()?.GetText()?.to_string(),
            "EN"
        );
        // Call the loaded service's key sink with this specific control's
        // context. The IMM bridge in classic EDIT can decline synthetic
        // TestKeyDown calls. The separate registered_windows_keyboard test
        // exercises ITfKeystrokeMgr against a native TSF text store.
        (item.cast::<ITfKeyEventSink>()?, None)
    } else {
        let svc = Service::new();
        let state = svc.session.clone();
        state.testing.set(true);
        // This hidden window intentionally never owns the desktop. Directly
        // connect the test sink to its TSF context, so real foreground app
        // changes cannot suspend an unrelated test in the middle of a word.
        state.id.set(tid);
        state.flags.set(TF_TMF_UIELEMENTENABLEDONLY);
        state.manager.replace(Some(tm.cast()?));
        state.configure(0, LANG_EN);
        let tip: ITfTextInputProcessorEx = svc.into();
        let sink: ITfKeyEventSink = tip.cast()?;
        sink.OnSetFocus(true)?;
        (sink, Some(state))
    };
    let ctx = if installed {
        tm.GetFocus()?.GetTop()?
    } else {
        document
            .ok_or_else(|| {
                Error::new(
                    E_FAIL,
                    "Windows did not create the test field's TSF document",
                )
            })?
            .GetTop()?
    };
    let test_down = |w, down| sink.OnTestKeyDown(&ctx, w, down);
    let type_char = |ch: u8| -> Result<bool> {
        if installed && (GetForegroundWindow() != hwnd || GetFocus() != field) {
            return Err(E_ABORT.into());
        }
        let key = match ch {
            b'.' => 0xbe,
            b'/' => 0xbf,
            b'-' => 0xbd,
            b',' => 0xbc,
            _ => ch.to_ascii_uppercase() as u32,
        };
        let scan = MapVirtualKeyW(key, MAPVK_VK_TO_VSC);
        let w = WPARAM(key as usize);
        let down = LPARAM((1 | (scan << 16)) as isize);
        let up = LPARAM((0xc0000001u32 | (scan << 16)) as isize);
        let test = test_down(w, down)?.as_bool();
        let eaten = test && sink.OnKeyDown(&ctx, w, down)?.as_bool();
        if !eaten {
            if ch.is_ascii_alphabetic() {
                eprintln!(
                    "rich={rich}, tested={test}, blocked={}, focused={}, current={}, flags={:x}",
                    crate::edit::blocked(&ctx),
                    tm.IsThreadFocus()?.as_bool(),
                    tm.GetFocus()?.GetTop()? == ctx,
                    tm.GetActiveFlags()?
                );
            }
            // Hosts may translate a released punctuation key to WM_CHAR
            // immediately, before the queued IME result has been inserted.
            SendMessageW(field, WM_CHAR, Some(WPARAM(ch as usize)), Some(down));
        }
        if sink.OnTestKeyUp(&ctx, w, up)?.as_bool() {
            let _ = sink.OnKeyUp(&ctx, w, up)?;
        }
        flush();
        Ok(eaten)
    };
    for (initial, start, end, sample) in [
        ("", 0, 0, "google.com"),
        ("https://", 8, 8, "www.google.com"),
        ("[]", 1, 1, "google.com"),
        ("[old]", 1, 4, "google.com"),
        ("", 0, 0, "a.b.c"),
        ("", 0, 0, "hello,world"),
        ("", 0, 0, "my-site.com/path"),
        ("", 0, 0, "google..com"),
        ("", 0, 0, ".com"),
        ("", 0, 0, "git"),
        ("", 0, 0, "docs.example.org"),
        ("", 0, 0, "example.test/path"),
        ("", 0, 0, "example."),
    ] {
        SetWindowTextW(field, &HSTRING::from(initial))?;
        SendMessageW(
            field,
            EM_SETSEL,
            Some(WPARAM(start)),
            Some(LPARAM(end as isize)),
        );
        flush();
        let check = |typed: &str| {
            let expected = format!("{}{}{}", &initial[..start], typed, &initial[end..]);
            let pos = (start + typed.len()) as u32;
            assert_eq!(
                contents(field),
                (expected, pos, pos),
                "rich={rich} initial={initial} typed={typed}"
            );
        };
        for (i, ch) in sample.bytes().enumerate() {
            let eaten = type_char(ch)?;
            if ch.is_ascii_punctuation() {
                let joined = i > 0 && sample.as_bytes()[i - 1].is_ascii_alphabetic();
                check(&sample[..=i]);
                assert_eq!(eaten, joined, "{sample} at {i}");
                if let Some(state) = &private {
                    assert!(state.composition.borrow().is_none());
                }
            } else {
                assert!(eaten, "Flow did not receive the letter {}", ch as char);
            }
        }
        // A host may read the text directly on Enter, or post a submit action.
        // Draining the queue first would mask a missing final word. RichEdit
        // exposes inline text at both points. The classic EDIT bridge may
        // still have an IME result pending even when the submit action runs.
        let key = VK_RETURN.0 as u32;
        let enter = LPARAM((1 | (MapVirtualKeyW(key, MAPVK_VK_TO_VSC) << 16)) as isize);
        assert!(!test_down(WPARAM(key as usize), enter)?.as_bool());
        if let Some(state) = &private {
            assert!(state.composition.borrow().is_none());
            assert!(!state.engine.borrow().open());
        }
        if rich {
            check(sample);
        }
        const SUBMIT: u32 = WM_APP + 1;
        PostMessageW(Some(hwnd), SUBMIT, WPARAM(0), LPARAM(0))?;
        assert!(pump_until(|m| m.hwnd == hwnd && m.message == SUBMIT));
        if rich {
            check(sample);
        }
        flush();
        check(sample);
        println!(
            "{} {sample} -> {:?}",
            if rich { "RichEdit" } else { "Edit" },
            contents(field)
        );
    }
    if let Some(state) = private {
        sink.OnSetFocus(false)?;
        state.manager.take();
    }
    drop(sink);
    drop(ctx);
    DestroyWindow(hwnd)?;
    drop(focus_layout);
    tm.Deactivate()?;
    drop(km);
    drop(tm);
    if let Some(module) = module {
        FreeLibrary(module)?;
    }
    Ok(())
}
// EDIT needs a CJK layout to expose a TSF document. Use only an existing
// layout on the native test thread, without changing the default keyboard.
struct ThreadLayout(HKL);
impl ThreadLayout {
    unsafe fn for_field() -> Result<Self> {
        let original = GetKeyboardLayout(0);
        if original.0 as usize as u16 != LANG {
            let mut layouts = vec![HKL::default(); GetKeyboardLayoutList(None) as usize];
            GetKeyboardLayoutList(Some(&mut layouts));
            let target = layouts
                .into_iter()
                .find(|h| h.0 as usize as u16 == LANG)
                .ok_or_else(|| {
                    Error::new(E_FAIL, "Enable a Traditional Chinese layout for this test")
                })?;
            ActivateKeyboardLayout(target, ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0))?;
        }
        Ok(Self(original))
    }
}
impl Drop for ThreadLayout {
    fn drop(&mut self) {
        unsafe {
            if GetKeyboardLayout(0) != self.0 {
                let _ = ActivateKeyboardLayout(self.0, ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0));
            }
        }
    }
}

#[test]
#[ignore = "uses built-in Windows editing controls"]
fn windows_fields() -> Result<()> {
    unsafe {
        let _layout = ThreadLayout::for_field()?;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let installed = std::env::var_os("FLOW_INSTALLED_FIELDS").is_some();
        let result = native_field(false, installed).and_then(|_| native_field(true, installed));
        CoUninitialize();
        result
    }
}
