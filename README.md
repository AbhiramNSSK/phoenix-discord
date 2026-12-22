# Phoenix Discord (Open Source) · v0.3.0

Ultra-lightweight native **Rust** desktop shell for **Discord** using the OS's built-in WebView (**WebView2** on Windows, **WKWebView** on macOS) — zero Electron, zero bundled Chromium, 100% official Discord login.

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
  - **Windows:** frameless Opera GX / Discord / Google-style native Rust installer (`dist/phoenix-discord-setup.exe`, no admin UAC prompt, Desktop/Start Menu/startup toggles, uninstaller registered in Apps & Features).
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
