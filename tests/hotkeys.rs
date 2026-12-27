use flow::{
    engine::*,
    hotkeys::{Command, Hotkeys, COMMANDS, DEFAULTS},
    tools::Tool,
};

#[test]
fn shortcut_defaults_and_remapping() {
    assert_eq!(Hotkeys::parse(DEFAULTS), Some(Hotkeys::default()));
    let mut e = Engine::new(0, 0);
    for (key, flags, tool) in [
        (0xba, CTRL, Tool::Home),
        (0xba, CTRL | SHIFT, Tool::Clipboard),
        (0x50, CTRL | ALT, Tool::Phrases),
        (0x45, CTRL | ALT, Tool::Emoji),
        (0x53, CTRL | ALT, Tool::Symbols),
        (0x44, CTRL | ALT, Tool::Date),
    ] {
        assert!(!e.preflight(key, flags | WIN));
        assert!(!e.preflight(key, flags | ALT_GRAPH));
        assert!(e.preflight(key, flags));
        assert_eq!(e.step(key, flags).request, Some(tool));
        assert!(e.step(key, flags | REPEAT).eaten);
        assert_eq!(e.tool(), Some(tool));
        assert!(e.step(key, flags).eaten);
        assert!(!e.open());
    }
    let mut keys = DEFAULTS;
    keys[Command::Language as usize] = 0x24c; // Ctrl+L
    keys[Command::Script as usize] = 0x20 | ((SHIFT as u16) << 8);
    keys[Command::First as usize] = 0x71; // F2
    keys[Command::Menu as usize] = 0;
    keys[Command::Emoji as usize] = 0x74; // F5
    keys[Command::Clipboard as usize] = 0;
    e.hotkeys = Hotkeys::parse(keys).unwrap();
    assert!(!e.preflight(0xba, CTRL));
    assert!(!e.preflight(0xba, CTRL | SHIFT));
    assert!(!e.preflight(0x45, CTRL | ALT));
    assert!(!e.preflight(0x34, CTRL | SHIFT));
    assert!(!e.preflight(0x71, 0));
    assert_eq!(e.step(0x74, 0).request, Some(Tool::Emoji));
    assert!(!e.preflight(9, 0));
    assert_eq!(e.step(0x71, 0).commit, "😂");
    assert!(!e.step(16, 0).eaten);
    assert!(!e.step(16, UP).changed_mode);
    assert!(e.step(0x4c, CTRL).changed_mode);
    assert!(e.english());
    assert!(!e.step(0x4c, CTRL | REPEAT).changed_mode);
    assert!(e.step(0x4c, CTRL).changed_mode);
    assert!(!e.english());
    assert!(e.step(32, SHIFT).changed_mode);
    assert!(e.simple());
    for k in b"OIAR" {
        assert!(e.step(*k as u32, 0).eaten);
    }
    assert!(!e.preflight(9, 0));
    assert_eq!(e.step(0x71, 0).commit, "仓");
    for key in b"YOU" {
        assert!(e.step(*key as u32, 0).eaten);
    }
    let switched = e.step(0x4c, CTRL);
    assert_eq!(switched.commit, "you");
    assert_eq!(e.mode, LANG_EN | SIMPLIFIED);
    assert!(!e.open());
}

#[test]
fn invalid_maps_are_rejected_atomically() {
    let mut keys = DEFAULTS;
    keys[0] = keys[4];
    assert!(Hotkeys::parse(keys).is_none());
    for command in COMMANDS {
        assert!(command.accepts(0));
        assert!(command.accepts(0x77)); // F8
        assert!(command.accepts(0x34a));
        for key in [
            0x41, 0x141, 0x1b, 0x30, 0x0d, 0x20, 0x0a, 0x473, 0x841, 0xfff, 0xefff,
        ] {
            assert!(!command.accepts(key), "{command:?} {key}");
        }
        assert_eq!(command.accepts(16), command == Command::Language);
        assert_eq!(command.accepts(9), command == Command::First);
    }
    assert!(Hotkeys::parse([0; 9]).is_some());
    let mut e = Engine::new(NO_TOOLS, 0);
    for key in b"PESD" {
        assert!(!e.preflight(*key as u32, CTRL | ALT));
    }
    assert!(e.step(0x34, CTRL | SHIFT).changed_mode);
    assert!(!e.preflight(0x56, CTRL | SHIFT));
}
