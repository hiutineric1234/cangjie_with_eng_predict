# Cangjie Flow · 倉頡

**Windows 11 x64 · v0.1.0 Preview**  |  [繁體中文](docs/zh-Hant.md)  |  [Build and test](docs/build.md)

Type Traditional or Simplified Chinese with Cangjie 3, Cangjie 5 or Quick (速成). Tap **Shift** for English suggestions. The keyboard and dictionaries run locally, with a standalone settings app and a Windows installer. No Weasel installation is required.

**[Download CangjieFlow-Setup.exe · 21.1 MiB](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.1.0-preview/CangjieFlow-Setup.exe)**  ·  [SHA-256](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.1.0-preview/SHA256SUMS.txt)  ·  [Preview checks and limits](docs/validation.md)

![Cangjie Flow settings with language, input method and character set controls](docs/screens/settings.png)

## Get started

1. The preview targets Windows 11 x64 and includes keyboard libraries for 64-bit and 32-bit applications. The tested configuration has **Chinese (Traditional, Hong Kong SAR)** in Windows language settings.
2. Review the source and [check the file hash](docs/build.md#check-a-download). This build is **unsigned**. Windows may show an unknown publisher. Setup needs administrator approval to register a text service.
3. Run **CangjieFlow-Setup.exe** and choose **Install**. Setup adds Flow to the current user's keyboard list. Other keyboards, including any existing Weasel installation, can stay installed.
4. Press **Win + Space**, then choose **Cangjie Flow · 倉頡**. Open a text field. Tap **Shift** by itself to switch between **中**, **简** and **EN** as appropriate.
5. Find **Cangjie Flow Settings** in Start. Choose **Try typing** to practice privately, or **Typing** to change the keyboard. Settings save automatically and reload when you return to an input field.

If the keyboard isn't listed, check your Traditional Chinese language options, then reopen the app. Some apps need to be restarted after installing or updating an input method.

## Try it

| Goal | What to type | Result with default preferences |
| --- | --- | --- |
| Complete a code | `on` | Find 你 with the missing radical ～火. Full codes keep priority. |
| Continue a phrase | `onf`, Space, Tab, Tab | 你好嗎 |
| Cantonese | `rmmr`, Space, Tab, Tab | 唔該晒 |
| Change script | Ctrl + Shift + 4, then `oiar`, Space, `grmbc`, Space | 仓颉. Repeat the shortcut for 倉頡. |
| Translate in Chinese mode | `apple`, Space | 蘋果. Prefix with a backtick for translation only. |
| Try Quick | Select Quick, type `of`, Space | 你 |
| Keep an English word | Switch to EN, type `git`, Enter | The app receives Enter. The word stays `git` with no added space. |
| Select an English correction | `simlar`, Tab | `similar` followed by one space |
| Predict the next word | `good`, Space, Tab | `good morning` followed by one space |

![Partial code on with the remaining Cangjie radicals](docs/screens/cangjie.png)
![English suggestion for simlar](docs/screens/english.png)

## Everyday controls

| Key | Action |
| --- | --- |
| **Shift** | Toggle languages on release. Holding Shift for a capital, selection or shortcut keeps your language. |
| **Ctrl + Shift + 4** | Switch between Traditional and Simplified Chinese. |
| **Tab** | Choose the first item on the current page when a menu is visible. |
| **1–8** or click | Choose a particular suggestion. |
| **↑ / ↓** and **PgUp / PgDn** | Move the highlight or change pages. |
| **Space** | In Chinese, accept the highlight. In English, keep your spelling and insert a space. |
| **Enter** | Finish the literal input and pass Enter through to the app. |
| **Esc** | Cancel a composition or dismiss suggestions. |
| **Win + V** | Open Windows clipboard history if enabled. Flow does not read the clipboard. |

English word choices normally add one trailing space. Chinese choices add none. In **English**, turn off suggestions for direct English input. In **Appearance**, choose light or dark colors, size, code hints and the frosted-glass finish. The badge confirms language changes immediately and normally closes after about 650 ms. There is no wait before the next key.

## Compatibility

**Automatic** uses standard Windows composition in most apps. For the League of Legends game executable, or an editor that rejects starting a composition but accepts inserted text, Flow can keep unfinished Chinese codes in its candidate window and insert only your selected text. English keys then pass straight through. Use **Compatibility** to choose a different behavior.

The host must allow Windows text services. If a game blocks third-party keyboards entirely, the fallback cannot run. In-game League chat is **unverified**. Flow does not change game files or Vanguard. It does not install global hooks or simulate key presses.

<details>
<summary>View compatibility settings</summary>

![Compatibility page with automatic, in-field and candidate-window choices](docs/screens/compatibility.png)

</details>

## Privacy, updates and removal

The Rust keyboard is an in-process Windows Text Services Framework (TSF) component. It has no background server, online dictionary, account, telemetry or automatic updater. Its short prediction context is cleared when you leave a field. It passes through input when the host marks a context as secure, disabled, read-only or a supported password/PIN scope.

Flow stores preferences, language mode and interface language under `HKCU\Software\CangjieFlow`. It does not save typed words, copy existing personal dictionaries or upload your input. The preview uses a dictionary-based Simplified Chinese mapping, so some context-dependent conversions can differ from the intended spelling.

Run the installer again to update. For removal, switch to another keyboard first, then choose **Windows Settings → Apps → Installed apps → Cangjie Flow → Uninstall**. Open apps may retain the old DLL until you close them or restart Windows. Preferences are kept for reinstalling.

## Project

- [Rust engine and Windows integration](native) · [Settings and installer](app) · [Build scripts](scripts)
- [Dictionary sources and licenses](notices/Sources.txt) · [Cantonese and English prediction credits](data/attribution.txt)
- [Previous Weasel version](https://github.com/hiutineric1234/cangjie_with_eng_predict/tree/legacy-weasel) · [Earlier floating-bar utility](floating-bar)

The standalone keyboard replaces the Weasel project on this branch. Its installer does not remove other input methods. The floating-bar utility is separate and is excluded from the build.
