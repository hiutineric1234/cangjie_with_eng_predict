# v0.2.2 Preview checks

Tested on Windows 11 x64 with a Traditional Chinese (Hong Kong) language profile. The 64-bit and 32-bit release builds each passed 25 automated Rust tests. Three additional desktop checks are opt-in.

## English punctuation and the caret

A classic Windows `EDIT` control reproduced a bug with an unfinished English word. The address field received a period before Windows inserted the pending word. Typing `google.com` produced `.googlecom`. A RichEdit control with text services enabled already handled this sequence correctly.

Flow now inserts the pending word and its punctuation together. The test checks the text and both ends of the selection after each separator and after Enter. In an empty field, `google.` ends at position 7 and `google.com` ends at position 10.

The [control test](../native/field_test.rs) covers 13 scenarios in both `EDIT` and plain-text `RichEdit50W` with `SES_USECTF`. The original nine scenarios passed with both installed DLLs. Four further cases cover a plain word, a subdomain, a path and a trailing period.

### When a host reads the text on Enter

In the classic control, a host that reads the text on Enter can see `google.` while the final `com` is still queued for insertion. Even a posted submit action can run before that insertion. The classic control test checks the complete text once Windows delivers the remaining messages.

In the RichEdit control, the test checks the entire text and caret immediately when Flow releases Enter, again when a posted submit action runs, and once more after dispatching pending messages. One Enter must suffice. The same checks cover insertion in the middle of existing text and replacement of a selection. No network request is made.

The control test calls the key event sink directly with the control's Windows text context. A simulated key sent through the keystroke manager was declined in the classic control. The [separate registration test](../native/host_test.rs) uses the Windows keystroke manager with a private TSF text store. It passed on both architectures with `google.com`, `git`, Enter, `你好嗎`, `you` followed by Shift, a corrected code and mixed-language suggestions.

## Other checks

| Area | What was checked |
| --- | --- |
| Chinese | Cangjie 3 and 5, Quick, partial codes, Simplified output, Cantonese, mixed phrases and one incorrect key. Choosing a marked correction requires an explicit selection. |
| English | Exact spelling on Enter, Space, Tab, punctuation, corrections, follow-up suggestions and optional spacing. |
| Switching | 1,000 round trips with an immediate first word. Holding Shift for a capital or shortcut keeps the language. Tests cover separate processes, focus changes and recovery from a missed mode update. |
| Compatibility | A private editor refused inline composition, then refused insertion. The service used its alternate display where allowed and released keys it could not insert. |
| Tools | Editable shortcuts, duplicate detection, emoji search and tones, personal phrase parsing, exact multi-line insertion, cancellation and private fields. Clipboard checks used samples and an in-memory WinRT object. |
| Data | The base dictionary, additional suggestions and correction ranks were checked against the packaged files. See [how to inspect the data](build.md#inspect-the-extra-suggestions-and-correction-ranks). |
| Packaging | Both COM factories, registration, icons, unloading, settings self-test, installer extraction and installed file hashes. The keyboard remained enabled after the upgrade. |

## Check for an old copy

With a 64-bit PowerShell session in the source folder, run

```powershell
.\scripts\check-loaded.ps1 -App chrome,ChatGPT,Sable
.\scripts\check-loaded.ps1 -App Sable -PerProcess
```

The script checks the installed version and the Flow libraries visible in the named apps. It reads no typed text and closes no apps. If several versions appear, the second command lists process IDs and local start times. Save your work and fully exit and reopen an affected app. A new tab may reuse an old process. If no library appears, select Flow with **Win + Space**, type in that app and check again. Protected processes may hide their modules.

## Reproduce the tests

Use the [build instructions](build.md) for the standard checks. On an interactive desktop with a Traditional Chinese layout available, run the hidden field test in a fresh PowerShell session.

```powershell
cargo test --locked --release --lib field_test::windows_fields -- --ignored --nocapture
```

To check an installed, enabled copy of Flow, select **EN** and use the default English prediction settings. Keep the temporary test windows in focus until they close. Run one test at a time and avoid typing during the tests.

```powershell
$env:FLOW_INSTALLED_FIELDS = '1'
try {
    cargo test --locked --release --lib field_test::windows_fields -- --ignored --nocapture
} finally {
    Remove-Item Env:\FLOW_INSTALLED_FIELDS
}
cargo test --locked --release --lib registered_windows_keyboard -- --ignored --nocapture
```

The registration test temporarily switches the language and restores the initial mode. It checks activation only if it detects personal shortcuts, saved phrases, Simplified Chinese or other non-default options. To check the badge and picker UI as well, set `FLOW_TEST_POPUP=1` for the registration test. To test the badge timer alone, run `cargo test --locked --release --lib flash_timer -- --ignored --nocapture`. For 32-bit checks, add `--target i686-pc-windows-gnullvm` before `--lib` with the target toolchain configured.

### Test a function key for the numbered menu

If the menu works in one app but stays hidden in another, [check the loaded versions](#check-for-an-old-copy) first. Flow 0.1.0 predates Quick tools. Fully quit any affected app that still has that version loaded and reopen it. Starting a new tab or chat may reuse the same process.

For a menu assigned to a single function key, run this optional check with the installed keyboard. Focus the temporary test window. The test checks that the menu appears, presses 3 then 1 to insert an emoji into a private document, reopens the menu and checks Esc. It uses the existing shortcut without changing the keyboard settings or reading clipboard contents.

```powershell
$env:FLOW_TEST_FUNCTION_MENU = '1'
try {
    cargo test --locked --release --lib registered_windows_keyboard -- --ignored --nocapture
} finally {
    Remove-Item Env:\FLOW_TEST_FUNCTION_MENU
}
```

## Limits

- The field tests use fixed samples. A browser can separately complete a URL or navigate on Enter. Try a normal address field and a draft that you can discard when testing an unfamiliar app.
- Access to real Windows clipboard history depends on the desktop and privacy settings. The tests leave the user's clipboard alone.
- League of Legends in-game chat remains unverified. Flow can adjust how it displays text only if the game loads the keyboard and accepts insertion. There is no Riot approval claim.
- ARM64, managed devices and third-party apps with restricted text services were outside this test run.
