use flow::{engine::*, lexicon};
use std::{collections::HashSet, time::Instant};

fn keys(e: &mut Engine, seq: &str) -> String {
    seq.bytes()
        .map(|b| e.step(b.to_ascii_uppercase() as u32, 0).commit)
        .collect()
}
fn next(key: &str) -> Vec<String> {
    lexicon::chinese_next(key, false, true, true)
        .into_iter()
        .map(|c| c.text)
        .collect()
}
#[test]
fn android_and_desktop_continuations() {
    for (key, want) in [
        ("你", "好"),
        ("你好", "嗎"),
        ("係", "咪"),
        ("系", "統"),
        ("唔該", "晒"),
        ("我聽日", "返工"),
        ("香港特別", "行政區"),
        ("香港特別行政區", "政府"),
        ("倉頡輸入法", "設定"),
        ("幫我", "check"),
        ("你幫我", "check"),
        ("幫我check", "下"),
        ("你幫我 CHECK", "下"),
        ("開完會", "follow up"),
        ("開完會follow up", "一下"),
        ("今日放工", "未"),
        ("人工智能", "技術"),
        ("剪貼", "簿"),
        ("謝謝", "你"),
        ("生日快樂", "！"),
    ] {
        let results = next(key);
        assert_eq!(results[0], want, "{key}");
        assert_eq!(results.iter().collect::<HashSet<_>>().len(), results.len());
        assert!(results.len() <= 64);
    }
    for key in [
        "check",
        "都overcheck",
        "abc.hk",
        "我example.com",
        "我sendit",
        "我  send",
        "幫我check!",
    ] {
        assert!(next(key).is_empty(), "{key}");
    }
    assert!(next("香港").len() > 16);
    let mut e = Engine::new(0, 0);
    assert_eq!(keys(&mut e, "gihab hqi 11"), "幫我check下");
    e.clear();
    assert_eq!(keys(&mut e, "anmt jmmu omwa 11"), "開完會follow up一下");
    e.clear();
    assert_eq!(keys(&mut e, "hqi sgjwp a 1"), "我聽日返工");
    e.clear();
    assert_eq!(keys(&mut e, "hda etcu 21"), "香港特別行政區政府");
    e.clear();
    e.config(NO_HK, 0);
    keys(&mut e, "gihab hqi ");
    assert!(!e.menu.iter().any(|c| c.text == "check"));
    e.clear();
    e.config(NO_MIXED, 0);
    keys(&mut e, "gihab hqi ");
    assert_eq!(e.menu[0].text, "睇下");
    assert!(e
        .menu
        .iter()
        .all(|c| !c.text.chars().any(|ch| ch.is_ascii_alphabetic())));
    e.clear();
    e.config(0, SIMPLIFIED);
    assert_eq!(keys(&mut e, "oiar grmbc 11"), "仓颉输入法设定");
    e.clear();
    e.config(NO_FOLLOW, 0);
    keys(&mut e, "hqi sgjwp a ");
    assert!(e.menu.is_empty());
}

#[test]
fn corrections_only_on_explicit_choice() {
    for edition in [0, 1] {
        for mode in [0, SIMPLIFIED] {
            let mut e = Engine::new(edition, mode);
            for (raw, expected) in [
                ("znf", "你"),
                ("omf", "你"),
                ("onr", "你"),
                ("ong", "你"),
                ("hapo", "的"),
                ("yfiki", "就"),
            ] {
                e.clear();
                keys(&mut e, raw);
                let fixes = e.menu.iter().filter(|c| c.correction).collect::<Vec<_>>();
                assert!((1..=4).contains(&fixes.len()), "{edition} {raw}");
                assert_eq!(fixes[0].text, expected, "{edition} {raw}");
                assert!(fixes.iter().all(|c| c.detail.starts_with('≈')));
                assert_eq!(
                    e.menu.len(),
                    e.menu.iter().map(|c| &c.text).collect::<HashSet<_>>().len()
                );
                let index = e.menu.iter().position(|c| c.correction).unwrap();
                assert!(index < PAGE);
                if raw == "omf" {
                    assert_eq!(e.menu[0].text, "伓");
                }
                if raw == "onr" {
                    assert_eq!(e.menu[index].detail, "≈ 人弓火  ONF");
                }
                assert_eq!(e.step(0x31 + index as u32, 0).commit, expected);
            }
            e.clear();
            keys(&mut e, "znf");
            assert!(e.menu[0].correction);
            assert_eq!(e.step(9, 0).commit, "你");
            e.clear();
            keys(&mut e, "znf");
            assert_eq!(e.step(32, 0).commit, "znf");
            keys(&mut e, "znf");
            let enter = e.step(13, 0);
            assert_eq!(enter.commit, "znf");
            assert!(!enter.eaten);
            keys(&mut e, "znf");
            assert_eq!(e.switch().commit, "znf");
            e.config(edition | WIDE_PUNCT, mode);
            keys(&mut e, "znf");
            assert_eq!(e.step(0xbc, 0).commit, "znf，");
            keys(&mut e, "omf");
            e.selected = e.menu.iter().position(|c| c.correction).unwrap();
            assert_eq!(e.step(32, 0).commit, "omf");
            e.config(edition | NO_CORRECTION, mode);
            keys(&mut e, "onr");
            assert!(e.menu.iter().all(|c| !c.correction));
        }
    }
    for (opts, mode) in [(2, 0), (3, 0), (0, 1), (1, 1)] {
        let mut e = Engine::new(opts, mode);
        keys(&mut e, "onr");
        assert!(!e.menu.iter().any(|c| c.correction));
    }
}

#[test]
fn warm_cangjie_latency() {
    let mut e = Engine::default();
    let mut fixes = vec![];
    let mut follows = vec![];
    for i in 0..2000 {
        e.clear();
        e.config(i % 2, if i % 3 == 0 { SIMPLIFIED } else { 0 });
        keys(&mut e, "on");
        let now = Instant::now();
        e.step(82, 0);
        fixes.push(now.elapsed().as_nanos());
        let index = e.menu.iter().position(|c| c.text == "你").unwrap();
        let now = Instant::now();
        assert_eq!(e.choose(index).commit, "你");
        assert_eq!(e.menu[0].text, "好");
        for c in e.menu.iter().take(8) {
            std::hint::black_box(e.detail(c));
        }
        follows.push(now.elapsed().as_nanos());
    }
    for (kind, mut times) in [
        ("3rd-key correction", fixes),
        ("prediction with eight hints", follows),
    ] {
        times.sort_unstable();
        println!(
            "{kind}, 2000 calls. p50 / p95 / p99 = {} / {} / {} ns",
            times[1000], times[1900], times[1980]
        );
    }
}
