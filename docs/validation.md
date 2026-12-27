# v0.1.0 Preview checks

The preview was tested on Windows 11 x64, build 26300, with a Traditional Chinese (Hong Kong) language profile. These are local measurements from a single computer.

## What passed

| Area | Check |
| --- | --- |
| Dictionary | Exported and repacked 1,088,714 records. The SHA-256 matched the shipped dictionary. |
| Cangjie | Third and fifth generation, Quick, incomplete codes, Cantonese and Mandarin follow-ups, hints and Simplified Chinese output. |
| English | Literal Enter and Space, Tab, numbers, corrections, capital letters, next words and trailing spaces. |
| Switching | 1,000 Chinese–English round trips with an immediate first word. Held Shift and shortcut combinations did not toggle the language. |
| Focus | Two private Windows text stores exchanged focus. Text stayed in its original document, and the mode followed the next field. |
| Compatibility | A private TSF host rejected inline composition. Automatic mode then buffered Chinese, inserted final choices and released English keys. The test also rejected insertion and checked that Flow released the key. |
| Packaging | Both DLLs loaded, created and released the COM object, exposed the expected interfaces, loaded all four icons and typed sample text. A clean installer extraction passed the settings app's engine checks. |
| Windows | Registered 32-bit and 64-bit text services both typed 你好嗎 and preserved git on Enter through the Windows keystroke manager in a private foreground test window. |
| Independence | After Weasel was removed from the test PC, Flow remained enabled and passed the installed foreground typing, language icon and badge tests. |

## Timing

With the installed 64-bit service, six consecutive language changes took **5.0–7.2 ms** from the test's Shift event through checking the updated text, tooltip, icon and visible popup. The badge closed after **658–681 ms**. This is a display duration. The next key can be pressed immediately. These measurements include the test's own checks and exclude monitor scan-out and third-party app delays.

One earlier run exceeded the popup dismissal check during setup of the test host. The standalone check and repeated foreground runs passed. If a badge stays visible, report the Windows build, app, active input mode and the sequence of keys. Do not include personal text.

## Reproduce

Run the [build script](build.md) for the default tests, or use `cargo test --locked` for the Rust tests. The following tests are opt-in, open temporary windows and should be run from an interactive desktop.

```powershell
cargo test --locked --lib flash_timer -- --ignored --nocapture
$env:FLOW_TEST_POPUP = '1'
cargo test --locked --lib registered_windows_keyboard -- --ignored --nocapture
Remove-Item Env:\FLOW_TEST_POPUP
```

The second test requires Flow to be installed and enabled. Give its private test window focus and leave it there until the test closes. It uses a process-scoped TSF activation and its own in-memory documents. The full key sequence uses default Flow settings in Traditional Chinese mode and switches back to Chinese on success. With personal settings present it checks activation only.

## Still to verify in real applications

- Try **git + Enter** in the browser address bar. The Windows test preserves the typed spelling and passes Enter through. Browser autocompletion can separately control navigation.
- Try switching between a browser field and another app with an unfinished word. Host-specific composition handling can differ.
- In League of Legends, use **Automatic** and try an ordinary chat field. There is no verified in-game result or Riot approval for this preview. A host that declines to load the IME cannot use its compatibility mode.
- Windows elevation prompts, corporate application restrictions, ARM64 and all possible third-party editors are outside the compatibility checks. Setup and uninstall of future updates need separate testing.
