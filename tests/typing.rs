use flow::engine::*;
use std::time::Instant;

fn type_keys(e: &mut Engine, keys: &str) -> String {
    let mut s = String::new();
    for c in keys.chars() {
        let vk = match c {
            '\n' => 13,
            '\t' => 9,
            '`' => 192,
            '\'' => 222,
            _ => c.to_ascii_uppercase() as u32,
        };
        let flags = if c.is_ascii_uppercase() { SHIFT } else { 0 };
        let r = e.step(vk, flags);
        s.push_str(&r.commit);
        if !r.eaten && c != '\n' {
            s.push(c);
        }
        e.step(vk, flags | UP);
    }
    s
}
fn tap(e: &mut Engine, k: u32) -> Action {
    e.step(k, 0);
    e.step(k, UP)
}
fn menu(e: &Engine) -> Vec<&str> {
    e.menu.iter().map(|i| i.text.as_str()).collect()
}
#[test]
fn chinese() {
    for edition in [0, 1] {
        let mut e = Engine::new(edition, 0);
        for (s, w) in [
            ("oiar grmbc ", "倉頡"),
            ("onf 11", "你好嗎"),
            ("onf\t\t\t", "你好嗎"),
            ("rmmr 11", "唔該晒"),
            ("vn\t", "好"),
            ("oia2", "倉"),
            ("hoam ", "得"),
            ("hqi ", "我"),
            ("apple ", "蘋果"),
            ("`computer ", "電腦"),
        ] {
            e.clear();
            assert_eq!(type_keys(&mut e, s), w, "{s} {edition}");
        }
        e.clear();
        type_keys(&mut e, "on");
        assert_eq!(menu(&e)[0], "乞");
        let index = menu(&e).iter().position(|s| *s == "你").unwrap();
        assert_eq!(e.menu[index].detail, "～火");
        assert_eq!(e.choose(index).commit, "你");
        assert_eq!(menu(&e)[0], "好");
        e.step(27, 0);
        assert!(!e.open());
        type_keys(&mut e, "a");
        assert_eq!(menu(&e)[0], "日");
        e.step(40, 0);
        assert_eq!(e.step(9, 0).commit, "日");
    }
}
#[test]
fn script_and_quick() {
    let mut e = Engine::new(0, 0);
    type_keys(&mut e, "oiar");
    assert!(e.step(52, CTRL | SHIFT).changed_mode);
    assert_eq!(type_keys(&mut e, " grmbc 1"), "仓颉输入法");
    assert_eq!(e.badge(), "简");
    e.clear();
    assert_eq!(type_keys(&mut e, "onf 11"), "你好吗");
    e.clear();
    assert_eq!(type_keys(&mut e, "ohvf 1"), "系咪");
    e.clear();
    assert_eq!(type_keys(&mut e, "hvif 1"), "系统");
    e.config(2, 0);
    assert_eq!(type_keys(&mut e, "of "), "你");
    type_keys(&mut e, "of");
    assert!(e.menu.len() > PAGE);
    let wanted = e.menu[8].text.clone();
    e.step(34, 0);
    e.step(40, 0);
    assert_eq!(e.step(9, 0).commit, wanted);
    e.config(3, 2);
    assert_eq!(type_keys(&mut e, "computer "), "电脑");
}
#[test]
fn english_typing() {
    let mut e = Engine::new(0, 1);
    for (s, out) in [
        ("git\n", "git"),
        ("Git\n", "Git"),
        ("simlar\n", "simlar"),
        ("how111", "how are you "),
        ("teh ", "teh "),
        ("hellp1", "hello "),
        ("helo1", "hello "),
        ("simlar\t", "similar "),
        ("teh1", "the "),
        ("recieve1", "receive "),
        ("tommorow1", "tomorrow "),
        ("frend1", "friend "),
        ("xeyboard1", "keyboard "),
        ("wrold1", "world "),
        ("good 1", "good morning "),
        ("Hello,", "Hello,"),
    ] {
        e.clear();
        let got = type_keys(&mut e, s);
        assert_eq!(got, out, "{s}");
    }
    e.clear();
    type_keys(&mut e, "git");
    assert_eq!(menu(&e)[0], "git");
    assert!(menu(&e).contains(&"got"));
    e.step(40, 0);
    let enter = e.step(13, 0);
    assert_eq!(enter.commit, "git");
    assert!(!enter.eaten);
    assert!(!e.step(9, 0).eaten);
    type_keys(&mut e, "hel");
    let index = menu(&e).iter().position(|s| *s == "hello").unwrap();
    assert_eq!(e.choose(index).commit, "hello ");
    assert_eq!(e.choose(0).commit, "world ");
}
#[test]
fn english_address_punctuation_is_one_edit() {
    let mut e = Engine::new(0, LANG_EN);
    assert!(!e.preflight(0xbe, 0));
    assert!(!e.step(0xbe, 0).eaten);
    for (s, vk, f, expected) in [
        ("google", 0xbe, 0, "google."),
        ("git", 0xbe, 0, "git."),
        ("google", 0x6e, 0, "google."),
        ("hello", 0xbc, 0, "hello,"),
        ("abc", 0xbf, 0, "abc/"),
        ("account", 0x32, SHIFT, "account@"),
        ("https", 0xba, SHIFT, "https:"),
    ] {
        assert_eq!(type_keys(&mut e, s), "");
        if !e.menu.is_empty() {
            e.step(40, 0);
        }
        assert!(e.preflight(vk, f));
        assert_eq!(e.raw, s);
        let a = e.step(vk, f);
        assert!(a.eaten);
        assert_eq!(a.commit, expected);
        assert!(!e.open());
        assert!(!e.step(vk, f | UP).eaten);
    }
    for m in [CTRL, ALT, WIN, CTRL | ALT | ALT_GRAPH] {
        type_keys(&mut e, "google");
        assert!(!e.preflight(0xbe, m));
        let a = e.step(0xbe, m);
        assert!(!a.eaten);
        assert_eq!(a.commit, "google");
    }
    e.config(DIRECT_EN, LANG_EN);
    assert_eq!(type_keys(&mut e, "google"), "google");
    assert!(!e.preflight(0xbe, 0));
    e.config(0, 0);
    type_keys(&mut e, "onf");
    assert!(!e.preflight(0xbe, 0));
    assert_eq!(e.step(0xbe, 0).commit, "onf");
    e.config(WIDE_PUNCT, 0);
    type_keys(&mut e, "onf");
    assert_eq!(e.step(0xbe, 0).commit, "你。");
}
#[test]
fn immediate_shift() {
    let mut e = Engine::default();
    for n in 0..1000 {
        let k = if n % 2 == 0 { 0xa0 } else { 0xa1 };
        assert!(tap(&mut e, k).changed_mode);
        assert_eq!(e.badge(), "EN");
        assert_eq!(type_keys(&mut e, "git\n"), "git");
        assert!(tap(&mut e, k).changed_mode);
        assert_eq!(e.badge(), "中");
        assert_eq!(type_keys(&mut e, "onf "), "你");
    }
    e.clear();
    e.step(16, 0);
    e.step(65, SHIFT);
    e.step(16, UP);
    assert!(!e.english());
    tap(&mut e, 16);
    e.step(16, 0);
    assert_eq!(type_keys(&mut e, "H"), "");
    assert!(!e.step(16, UP).changed_mode);
    assert_eq!(type_keys(&mut e, "ello "), "Hello ");
    e.step(16, 0);
    e.step(37, SHIFT);
    assert!(!e.step(16, UP).changed_mode);
    e.step(16, CTRL);
    assert!(!e.step(16, UP).changed_mode);
    assert_eq!(type_keys(&mut e, "git"), "");
    assert_eq!(tap(&mut e, 16).commit, "git");
    assert_eq!(type_keys(&mut e, "onf"), "");
    assert_eq!(tap(&mut e, 16).commit, "onf");
}
#[test]
fn switch_keeps_typed_letters_in_every_method() {
    for method in 0..=3 {
        for script in [0, SIMPLIFIED] {
            let mut e = Engine::new(method, script);
            assert_eq!(type_keys(&mut e, "you"), "");
            if method == 0 {
                assert_ne!(e.menu.first().unwrap().text, "you");
                e.step(40, 0);
            }
            let result = tap(&mut e, 0xa0);
            assert_eq!(result.commit, "you");
            assert!(result.changed_mode && result.eaten);
            assert_eq!(e.mode, script | LANG_EN);
            assert!(!e.open());
            assert_eq!(type_keys(&mut e, "Tube\n"), "Tube");
            assert_eq!(tap(&mut e, 0xa1).commit, "");
            assert_eq!(e.mode, script);
            assert_eq!(type_keys(&mut e, "hello"), "");
            assert_eq!(e.switch().commit, "hello");
        }
    }
    let mut e = Engine::default();
    assert_eq!(type_keys(&mut e, "onf "), "你");
    assert!(!e.menu.is_empty());
    assert!(tap(&mut e, 16).commit.is_empty());
    assert!(!e.open());
}
#[test]
fn preferences() {
    let mut e = Engine::new(NO_PREVIEW | NO_FOLLOW | NO_TRANSLATE, 0);
    type_keys(&mut e, "on");
    assert!(!menu(&e).contains(&"你"));
    assert_eq!(type_keys(&mut e, "f "), "你");
    assert!(!e.open());
    type_keys(&mut e, "apple");
    assert!(!menu(&e).contains(&"蘋果"));
    e.clear();
    assert_eq!(type_keys(&mut e, "`apple "), "蘋果");
    e.config(NO_SPACE, 1);
    assert_eq!(type_keys(&mut e, "how111"), "how are you");
    e.clear();
    assert_eq!(type_keys(&mut e, "simlar\t"), "similar");
    e.clear();
    assert_eq!(type_keys(&mut e, "how1 1"), "how are");
    e.config(DIRECT_EN, 1);
    assert_eq!(type_keys(&mut e, "git"), "git");
    e.config(NO_SHIFT, 0);
    assert!(!tap(&mut e, 16).changed_mode);
    e.config(WIDE_PUNCT, 0);
    assert_eq!(e.step(188, 0).commit, "，");
    e.config(SHOW_CODE, 0);
    assert_eq!(type_keys(&mut e, "oia2"), "倉（人戈日口）");
}
#[test]
fn timing() {
    let mut e = Engine::default();
    let mut shifts = vec![];
    let mut first = vec![];
    for i in 0..5000 {
        e.step(16, 0);
        let t = Instant::now();
        let a = e.step(16, UP);
        assert!(a.changed_mode);
        shifts.push(t.elapsed().as_nanos());
        let t = Instant::now();
        std::hint::black_box(e.step(65 + (i % 26), 0));
        first.push(t.elapsed().as_nanos());
        e.clear();
    }
    shifts.sort_unstable();
    first.sort_unstable();
    println!("5000 samples, engine only. Shift release p50 / p95 / p99 = {} / {} / {} ns. First letter p50 / p95 / p99 = {} / {} / {} ns.",shifts[2500],shifts[4750],shifts[4950],first[2500],first[4750],first[4950]);
}
