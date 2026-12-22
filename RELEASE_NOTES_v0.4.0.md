Fixes macOS Finder/Dock/DMG icons and adds an instant Phoenix logo loading screen on both macOS and Windows.

- **macOS icons fixed:** Added `CFBundleIconFile`/`CFBundleIconName` in `Info.plist`, Apple HIG squircle-padded `PhoenixDiscord.icns`, custom `.VolumeIcon.icns`, ad-hoc `codesign`, and `create-dmg` Retina Finder layout.
- **Instant Phoenix splash screen:** Embedded crisp Phoenix logo + Google-style shimmer loading bar appears immediately while `discord.com/app` loads in parallel.
- **Windows installer:** `phoenix-discord-setup.exe` (1.51 MB)
- **Windows portable:** `phoenix-discord.exe` (0.76 MB)
- **macOS universal DMG:** `Phoenix-Discord-0.4.0-universal.dmg`
