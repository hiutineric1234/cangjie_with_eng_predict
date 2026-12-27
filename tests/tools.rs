use flow::{
    engine::*,
    tools::{ClipState, Tool, MAX_CLIPS, MAX_CLIP_UNITS},
};
use std::collections::HashSet;

fn press(e: &mut Engine, key: u32) -> String {
    assert!(e.preflight(key, 0), "unhandled {key} on {:?}", e.tool());
    let a = e.step(key, 0);
    assert!(a.eaten);
    a.commit
}
fn search(e: &mut Engine, text: &str) {
    for k in text.bytes() {
        assert!(press(e, k.to_ascii_uppercase() as u32).is_empty());
    }
}
fn open(e: &mut Engine, n: u32) {
    let a = e.step(0xba, CTRL);
    assert_eq!(a.request, Some(Tool::Home));
    assert_eq!(e.menu.len(), 5);
    assert!(press(e, 0x30 + n).is_empty());
}

#[test]
fn cancel_resume_and_shortcuts() {
    for (options, mode) in [(0, 0), (0, SIMPLIFIED), (0, LANG_EN), (DIRECT_EN, LANG_EN)] {
        let mut e = Engine::new(options, mode);
        for flags in [CTRL | ALT, WIN | CTRL, SHIFT, ALT, 0] {
            assert!(!e.preflight(0xba, flags));
        }
        assert!(!e.preflight(0x56, CTRL | SHIFT));
        assert!(!e.preflight(0x56, CTRL));
        assert!(e.preflight(0xba, CTRL));
        assert!(e.step(0xba, CTRL).eaten);
        assert!(e.step(0xba, CTRL | REPEAT).eaten);
        assert_eq!(e.tool(), Some(Tool::Home));
        assert!(e.step(0xba, CTRL).eaten);
        assert!(!e.open());
        assert_eq!(e.step(0xba, CTRL | SHIFT).request, Some(Tool::Clipboard));
        assert!(e.open());
        assert!(press(&mut e, 0x0d).is_empty());
        assert!(press(&mut e, 0x28).is_empty());
        assert!(press(&mut e, 0x1b).is_empty());
        assert!(!e.open());
        assert_eq!(e.mode, mode);
    }
    let mut e = Engine::default();
    search(&mut e, "on");
    press(&mut e, 0x28);
    let prior = e.menu.clone();
    open(&mut e, 3);
    search(&mut e, "zzzzzz");
    assert!(e.menu.is_empty());
    assert_eq!(press(&mut e, 9), "");
    assert_eq!(press(&mut e, 32), "");
    assert_eq!(press(&mut e, 27), "");
    assert_eq!(e.raw, "on");
    assert_eq!(e.menu, prior);
    assert_eq!(e.selected, 1);
    search(&mut e, "f");
    assert_eq!(press(&mut e, 32), "你");
    open(&mut e, 4);
    assert_eq!(press(&mut e, 9), "「");
    assert!(!e.open());
    e.config(NO_TOOLS, 0);
    assert!(!e.preflight(0xba, CTRL));
    assert!(!e.preflight(0xba, CTRL | SHIFT));
    e.config(NO_CLIPBOARD, 0);
    assert!(!e.preflight(0xba, CTRL | SHIFT));
    open(&mut e, 1);
    assert_eq!(e.tool(), Some(Tool::Home));
    assert_eq!(press(&mut e, 0x56), "");
    assert_eq!(e.tool(), Some(Tool::Home));
}

#[test]
fn sample_clips_preserve_content_and_are_discarded() {
    for mode in [0, 1, 2, 3] {
        let mut e = Engine::new(0, mode);
        open(&mut e, 1);
        let value = "  倉頡\tHello\r\n☕️🌍  ";
        e.provide_clips(
            vec![
                "".into(),
                " \r\n".into(),
                "\0".into(),
                "a".repeat(MAX_CLIP_UNITS + 1),
                "💚".repeat(MAX_CLIP_UNITS / 2 + 1),
                value.into(),
                value.into(),
            ],
            ClipState::Ready,
        );
        assert_eq!(e.menu.len(), 1);
        assert!(!e.menu[0].text.chars().any(char::is_control));
        assert_eq!(press(&mut e, 9), value);
        assert!(!e.open());
        open(&mut e, 1);
        let samples = (0..50).map(|i| format!("Example {i}")).collect();
        e.provide_clips(samples, ClipState::Ready);
        assert_eq!(e.menu.len(), MAX_CLIPS);
        press(&mut e, 34);
        assert_eq!(press(&mut e, 0x32), "Example 9");
        open(&mut e, 1);
        assert!(e.menu.is_empty());
        e.provide_clips(vec![value.into()], ClipState::Ready);
        press(&mut e, 0x08);
        assert_eq!(e.tool(), Some(Tool::Home));
        press(&mut e, 0x31);
        assert!(e.menu.is_empty());
        e.clear();
        e.provide_clips(vec![value.into()], ClipState::Ready);
        assert!(!e.open());
    }
}

#[test]
fn phrase_editor_and_symbols() {
    for (mode, first) in [(0, "唔該晒！"), (1, "Thanks so much!"), (2, "唔该晒！")] {
        let mut e = Engine::new(0, mode);
        open(&mut e, 2);
        assert_eq!(e.menu.len(), 32);
        assert_eq!(press(&mut e, 9), first);
        open(&mut e, 2);
        e.provide_phrases("  計劃 A \r\n計劃 A\r\nHello Hong Kong!\n\t\nbad\tphrase\n");
        assert_eq!(e.menu.len(), 34);
        assert_eq!(e.menu[0].text, "計劃 A");
        search(&mut e, "hong");
        assert_eq!(press(&mut e, 13), "Hello Hong Kong!");
        open(&mut e, 2);
        search(&mut e, "check");
        assert!(!e.menu.is_empty());
        press(&mut e, 27);
        open(&mut e, 4);
        assert_eq!(e.menu.len(), 64);
        assert_eq!(press(&mut e, 0x35), "「」");
        open(&mut e, 5);
        assert_eq!(e.menu.len(), 10);
        let iso = press(&mut e, 9);
        assert_eq!(iso.len(), 10);
        assert_eq!(&iso[4..5], "-");
    }
}
#[test]
fn emoji_catalogue_queries_tones_and_groups() {
    let mut e = Engine::default();
    open(&mut e, 3);
    assert_eq!(e.menu.len(), 24);
    assert_eq!(e.menu[0].text, "😂");
    let mut seen = HashSet::new();
    for _ in 0..9 {
        press(&mut e, 0x27);
        for choice in &e.menu {
            assert!(seen.insert(choice.text.clone()));
        }
    }
    assert_eq!(seen.len(), 1923);
    press(&mut e, 0x27);
    assert_eq!(e.menu.len(), 24);
    press(&mut e, 27);
    for (q, glyph) in [
        ("hk", "🇭🇰"),
        ("love", "❤️"),
        ("heart", "❤️"),
        ("lol", "😂"),
        ("like", "👍"),
        ("smile", "😊"),
    ] {
        open(&mut e, 3);
        search(&mut e, q);
        assert_eq!(press(&mut e, 9), glyph);
    }
    open(&mut e, 3);
    search(&mut e, "thumbsup");
    for glyph in ["👍🏻", "👍🏼", "👍🏽", "👍🏾", "👍🏿", "👍"] {
        press(&mut e, 0xbe);
        assert_eq!(e.menu[0].text, glyph);
    }
    press(&mut e, 0xbe);
    assert_eq!(press(&mut e, 0x31), "👍🏻");
    assert_eq!(e.mode, 0);
}
