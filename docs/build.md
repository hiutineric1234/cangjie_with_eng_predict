# Build and inspect Cangjie Flow

## Check a download

The v0.1.0 preview is an unsigned local Windows build. The [installer](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.1.0-preview/CangjieFlow-Setup.exe) and the [digest](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.1.0-preview/SHA256SUMS.txt) are stored together on the [downloads branch](https://github.com/hiutineric1234/cangjie_with_eng_predict/tree/downloads). For this preview, the expected SHA-256 is

```text
63eb897a2df735c8f40f2576190f0a19b5516802002580ba2d3105bf7aae6e68
```

In PowerShell, from the download folder, run

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\CangjieFlow-Setup.exe
```

Matching this digest checks the file against this preview. It does not establish a verified publisher. Review the source before installing. A local rebuild may have a different hash due to the compiler, linker, dependencies, timestamps or license bundle.

## Dependencies

- Windows 11 x64 and 64-bit PowerShell. The settings and installer projects use the .NET Framework 4.8 compiler and WPF included with the tested system. No separate .NET SDK is used.
- Rust and Cargo. The preview was compiled with Rust 1.101.0, the `x86_64-pc-windows-gnu` host and `i686-pc-windows-gnullvm` target libraries. The project pins dependencies with Cargo.lock.
- LLVM-MinGW with `x86_64-w64-mingw32-gcc`, `i686-w64-mingw32-clang` and the corresponding `windres` commands on PATH. The preview used LLVM-MinGW 23.1.8. The alternative MSVC path in build.rs requires the Windows SDK, Visual Studio build tools and `rc.exe` in a developer prompt. Only the GNU/LLVM combination has been verified here.
- Python 3.10 or newer is optional and is used only for data tools.

The binary dictionary and icon resources are included. The normal build needs no Android source files, Weasel installation, Rime service or online dictionary access.

## Build the preview

From the repository root in a **non-elevated** x64 PowerShell session with the Rust GNU toolchain selected and LLVM-MinGW available, run

```powershell
rustup target add i686-pc-windows-gnullvm
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = 'x86_64-w64-mingw32-gcc.exe'
$env:CARGO_TARGET_I686_PC_WINDOWS_GNULLVM_LINKER = 'i686-w64-mingw32-clang.exe'
.\scripts\build.ps1 -Screenshots
```

If using a separately provisioned x86 Rust sysroot, pass its root directory with `-X86Sysroot`. Use `-Offline` once the locked crates are cached. The script checks the dictionary, runs native tests, builds both DLLs, checks COM lifetimes and icons, compiles the UI, packages the payload and tests a fresh extraction. It does not install or register the keyboard.

| File | Purpose |
| --- | --- |
| `dist\CangjieFlow-Setup.exe` | Self-contained installer, update and uninstall UI |
| `dist\SHA256SUMS.txt` | Digest for your build |
| `work\stage\CangjieFlow.Settings.exe` | Settings and practice app. Keep Flow64.dll next to it. |
| `work\screens\` | Off-screen UI and native rendering checks when requested |
| `work\Check-x86.exe` and `work\Check-x64.exe` | Local factory and registration smoke tests |

## Architecture

- [engine.rs](../native/engine.rs) processes virtual key transitions. [lexicon.rs](../native/lexicon.rs) reads a sorted, immutable byte index compiled into each native library. The loader pages dictionary data as needed.
- [service.rs](../native/service.rs) owns one TSF session per activation. [edit.rs](../native/edit.rs) changes text under a TSF edit lock. [compat.rs](../native/compat.rs) selects an input strategy for the calling host. If a host cannot accept an insertion, Flow releases the key to the app.
- [candidates.rs](../native/candidates.rs) exposes the candidate list to a host that supplies its own UI. [panel.rs](../native/panel.rs) renders a non-activating GDI popup when permitted. The glass finish here uses local gradient drawing. [langbar.rs](../native/langbar.rs) reports the current mode to Windows.
- [bridge.rs](../native/bridge.rs) exposes a private instance of the same engine for the [practice area](../app/Practice.cs). The [settings app](../app/Settings.cs) uses WPF and a Windows backdrop where available. Settings are per user.
- [Package.cs](../app/Package.cs) loads a fixed set of compressed resources, verifies their lengths and hashes, and installs them under a unique versioned folder in Program Files. It registers both DLLs through Windows, installs a Start shortcut and enables the input profile for the invoking user. The normal settings application runs without elevation.

The system profile uses language ID `0x0404`, class `{7D7E374D-6D9E-40FB-ADAF-CCD3D1606213}`, and profile `{43F31F03-4F25-4BEF-A9BE-AF79EDCD7458}`. See Microsoft's [IME requirements](https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements) and [profile installation API](https://learn.microsoft.com/en-us/windows/win32/tsf/installlayoutortip).

## Inspect or edit the dictionary

```powershell
py -3 scripts/lexicon.py check
py -3 scripts/lexicon.py export --tsv work/records.tsv
py -3 scripts/lexicon.py pack --tsv work/records.tsv --binary work/repacked.bin
Get-FileHash -LiteralPath data/lexicon.bin,work/repacked.bin
```

The file contains an eight-byte CJFL and record-count header, little-endian 32-bit offsets, then UTF-8 key/value records separated by one NUL. The TSV uses the same sorted key order. The export and pack commands create new files and refuse to overwrite existing ones. After editing, update the dictionary and its manifest together.

[scripts/make_data.py](../scripts/make_data.py) is a separate import tool for maintainers with the Android v5 dictionary and earlier Windows translation sources. It is optional. Check the [data-specific credits and licenses](../notices/Sources.txt) before redistributing changes.
