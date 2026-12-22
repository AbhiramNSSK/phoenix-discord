#!/usr/bin/env bash
set -euo pipefail

VERSION="0.3.0"
APP_NAME="Phoenix Discord"
DMG_NAME="Phoenix-Discord-${VERSION}-universal.dmg"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="${ROOT}/dist"
STAGE="${DIST}/dmg-stage"
APP_BUNDLE="${STAGE}/${APP_NAME}.app"
ICONSET="${DIST}/PhoenixDiscord.iconset"

mkdir -p "${DIST}"
rm -rf "${STAGE}" "${ICONSET}" "${DIST}/${DMG_NAME}" "${DIST}/rw.dmg"

echo "==> Building universal macOS binary (arm64 + x86_64)..."
cd "${ROOT}"
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"
lipo -create \
  target/aarch64-apple-darwin/release/phoenix-discord \
  target/x86_64-apple-darwin/release/phoenix-discord \
  -output "${APP_BUNDLE}/Contents/MacOS/phoenix-discord"
chmod +x "${APP_BUNDLE}/Contents/MacOS/phoenix-discord"
cp "${ROOT}/macos/Info.plist" "${APP_BUNDLE}/Contents/Info.plist"

echo "==> Generating PhoenixDiscord.icns..."
mkdir -p "${ICONSET}"
SRC_PNG="${ROOT}/assets/phoenix-1024.png"
for sz in 16 32 128 256 512; do
  sips -z "${sz}" "${sz}" "${SRC_PNG}" --out "${ICONSET}/icon_${sz}x${sz}.png" >/dev/null
  dbl=$((sz * 2))
  sips -z "${dbl}" "${dbl}" "${SRC_PNG}" --out "${ICONSET}/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "${ICONSET}" -o "${APP_BUNDLE}/Contents/Resources/PhoenixDiscord.icns"

echo "==> Styling DMG with Retina Opera GX / Discord background..."
mkdir -p "${STAGE}/.background"
cp "${ROOT}/macos/dmg-background@2x.png" "${STAGE}/.background/background.png"
ln -s /Applications "${STAGE}/Applications"

hdiutil create \
  -volname "${APP_NAME}" \
  -srcfolder "${STAGE}" \
  -ov -format UDRW \
  "${DIST}/rw.dmg"

MOUNT_DIR="$(hdiutil attach -readwrite -noverify -noautoopen "${DIST}/rw.dmg" | awk -F'\t' '/\/Volumes\// {print $NF; exit}')"
echo "Mounted at: ${MOUNT_DIR}"
sleep 2

osascript <<EOF || echo "WARN: Finder DMG styling skipped on headless runner"
tell application "Finder"
  tell disk "${APP_NAME}"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 860, 520}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 128
    set background picture of viewOptions to file ".background:background.png"
    set position of item "${APP_NAME}.app" of container window to {190, 215}
    set position of item "Applications" of container window to {470, 215}
    close
    open
    update without registering applications
    delay 2
  end tell
end tell
EOF

sync
if [ -n "${MOUNT_DIR}" ]; then
  hdiutil detach "${MOUNT_DIR}" || hdiutil detach -force "${MOUNT_DIR}"
fi
hdiutil convert "${DIST}/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "${DIST}/${DMG_NAME}"
rm -f "${DIST}/rw.dmg"
echo "==> Done: ${DIST}/${DMG_NAME}"
