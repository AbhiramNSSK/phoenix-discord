# Phoenix Discord (Open Source) · v0.5.0

Ultra-lightweight native **C++20 / Rust** desktop shell for **Discord** — zero Electron bloat, Gaming Mode RAM trimming, and 100% official Discord login. Part of the [**Hemvar**](https://hemvar.pages.dev) suite.

<p>
  <a href="https://github.com/AbhiramNSSK/phoenix-discord/releases/latest"><img src="https://img.shields.io/github/v/release/AbhiramNSSK/phoenix-discord?style=flat-square&color=2563eb&label=Release" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS-059669?style=flat-square" alt="Platforms" />
  <img src="https://img.shields.io/badge/License-MIT-111625?style=flat-square" alt="MIT License" />
</p>

## Install

### Windows (10 / 11, x64)
Download from [**Releases (`v0.5.0`)**](https://github.com/AbhiramNSSK/phoenix-discord/releases/latest):
- **Installer:** `phoenix-discord-setup.exe`
- **Portable:** `phoenix-discord-win64-portable.zip`

**PowerShell one-line install:**
```powershell
Invoke-WebRequest "https://github.com/AbhiramNSSK/phoenix-discord/releases/latest/download/phoenix-discord-setup.exe" -OutFile "$env:TEMP\phoenix-setup.exe"; Start-Process "$env:TEMP\phoenix-setup.exe"
```

**Command Prompt (CMD):**
```cmd
curl -L -o "%TEMP%\phoenix-setup.exe" "https://github.com/AbhiramNSSK/phoenix-discord/releases/latest/download/phoenix-discord-setup.exe" && start "" "%TEMP%\phoenix-setup.exe"
```

> **Windows SmartScreen note:** Because Phoenix Discord is an independent unsigned open-source build, Windows may show *"Windows protected your PC"*. Click **More info → Run anyway**.

---

### macOS (Apple Silicon + Intel Universal `.dmg`)
Download `Phoenix-Discord-0.5.0-universal.dmg` from [**Releases**](https://github.com/AbhiramNSSK/phoenix-discord/releases/latest), drag **Phoenix Discord** into **Applications**, then run once in Terminal to clear the macOS Gatekeeper quarantine flag:

```bash
# After dragging Phoenix Discord.app into /Applications:
xattr -cr "/Applications/Phoenix Discord.app" && open "/Applications/Phoenix Discord.app"
```

**Full Terminal install (download, mount, install, clear Gatekeeper & launch):**
```bash
curl -fL -o /tmp/Phoenix.dmg "https://github.com/AbhiramNSSK/phoenix-discord/releases/latest/download/Phoenix-Discord-0.5.0-universal.dmg" && hdiutil attach /tmp/Phoenix.dmg -nobrowse -quiet -mountpoint /tmp/phoenix-mnt && cp -R "/tmp/phoenix-mnt/Phoenix Discord.app" /Applications/ && hdiutil detach /tmp/phoenix-mnt -quiet && rm -f /tmp/Phoenix.dmg && xattr -cr "/Applications/Phoenix Discord.app" && open "/Applications/Phoenix Discord.app"
```

---

## Measured Performance (Windows 11, real cold/warm runs)
| Metric | v0.1 | v0.2 | **v0.3** |
| :--- | ---: | ---: | ---: |
| **App executable** | `0.73 MB` | `0.74 MB` | **`0.75 MB`** (`781,312` B) |
| **Windows installer (`.exe`)** | — | `1.49 MB` | **`1.49 MB`** (single file, no UAC) |
| **Native window created** | `32 ms` | `26 ms` | **`24–25 ms`** |
| **WebView2 ready** | `433 ms` | `287 ms` | **`285–294 ms`** |
| **Discord loaded (`discord.com/app`)** | `1,437 ms` | `1,095 ms` | **`880–938 ms`** |
| **Active RAM** *(host + 7 WebView2)* | `718.6 MB` | `694.1 MB` | kept hot for instant reopen |
| **Gaming Trim / Hibernate** | — | `41.0 MB` | manual tray action (no reopen stutter) |

## Features
- **Instant reopen** — saves real `HWND` (`%LOCALAPPDATA%\PhoenixDiscord\instance.hwnd`) so re-launching always restores a hidden-to-tray window regardless of unread-count titles.
- **Balanced Gaming Mode** — soft `MemoryUsageLevel::Low` on minimize/close-to-tray keeps pages hot with zero page-fault stutter; manual **`Gaming Mode: Trim RAM Now`** and **`Gaming Mode: Hibernate (Near-Zero RAM)`** run aggressive trimming (`K32EmptyWorkingSet` / `about:blank`) while preserving your Discord login.
- **Tuned WebView2 flags** — `BackForwardCache`, `ParallelDownloading`, 256 MB disk cache, 1024 MB V8 heap cap (no `--optimize-for-size` slowdown), GPU rasterization, zero-copy, disabled Edge bloat.
- **Sleek Installers**
  - **Windows:** frameless native installer (`phoenix-discord-setup.exe`, no admin UAC prompt, Desktop/Start Menu/startup toggles, uninstaller registered in Apps & Features).
  - **macOS:** Retina universal ARM64 + Intel `.dmg` builder ([macos/build-dmg.sh](macos/build-dmg.sh)) + GitHub Actions CI ([.github/workflows/build.yml](.github/workflows/build.yml)).

## Build
```powershell
# Windows app + installer
cargo build --release
cargo build --release --manifest-path installer/Cargo.toml

# macOS universal DMG (run on macOS or via GitHub Actions)
chmod +x macos/build-dmg.sh && ./macos/build-dmg.sh
```

## License & Note
MIT License — see [LICENSE](LICENSE). Official Discord login runs directly inside your OS WebView (`discord.com/app`); no token scraping, no private API spoofing, and no client patching.
