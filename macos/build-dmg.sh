#!/usr/bin/env bash
set -euo pipefail

VERSION="0.4.0"
APP_NAME="Phoenix Discord"
DMG_NAME="Phoenix-Discord-${VERSION}-universal.dmg"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="${ROOT}/dist"
STAGE="${DIST}/dmg-stage"
APP_BUNDLE="${STAGE}/${APP_NAME}.app"
ICONSET="${DIST}/PhoenixDiscord.iconset"
ICNS_PATH="${DIST}/PhoenixDiscord.icns"

mkdir -p "${DIST}"
rm -rf "${STAGE}" "${ICONSET}" "${ICNS_PATH}" "${DIST}/${DMG_NAME}" "${DIST}/rw.dmg"

echo "==> Building universal macOS binary (arm64 + x86_64)..."
cd "${ROOT}"
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

echo "==> Generating HIG-padded PhoenixDiscord.icns..."
mkdir -p "${ICONSET}"
SRC_PNG="${ROOT}/assets/phoenix-macos-1024.png"
if [ ! -f "${SRC_PNG}" ]; then
  SRC_PNG="${ROOT}/assets/phoenix-1024.png"
fi
for sz in 16 32 128 256 512; do
  sips -z "${sz}" "${sz}" "${SRC_PNG}" --out "${ICONSET}/icon_${sz}x${sz}.png" >/dev/null
  dbl=$((sz * 2))
  sips -z "${dbl}" "${dbl}" "${SRC_PNG}" --out "${ICONSET}/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "${ICONSET}" -o "${ICNS_PATH}"
ls -lh "${ICNS_PATH}"

echo "==> Assembling ${APP_NAME}.app bundle..."
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"
lipo -create \
  target/aarch64-apple-darwin/release/phoenix-discord \
  target/x86_64-apple-darwin/release/phoenix-discord \
  -output "${APP_BUNDLE}/Contents/MacOS/phoenix-discord"
chmod +x "${APP_BUNDLE}/Contents/MacOS/phoenix-discord"
printf "APPL????" > "${APP_BUNDLE}/Contents/PkgInfo"
cp "${ROOT}/macos/Info.plist" "${APP_BUNDLE}/Contents/Info.plist"
cp "${ICNS_PATH}" "${APP_BUNDLE}/Contents/Resources/PhoenixDiscord.icns"

# Ensure Finder picks up the custom icon metadata cleanly
touch "${APP_BUNDLE}" "${APP_BUNDLE}/Contents/Info.plist" "${APP_BUNDLE}/Contents/Resources/PhoenixDiscord.icns"
codesign --force --deep --sign - "${APP_BUNDLE}"
codesign --verify --verbose "${APP_BUNDLE}"

echo "==> Building styled Retina DMG (with custom volume icon + background)..."
if command -v create-dmg >/dev/null 2>&1; then
  create-dmg \
    --volname "${APP_NAME}" \
    --volicon "${ICNS_PATH}" \
    --background "${ROOT}/macos/dmg-background@2x.png" \
    --window-pos 200 120 \
    --window-size 660 400 \
    --icon-size 116 \
    --text-size 13 \
    --icon "${APP_NAME}.app" 190 212 \
    --hide-extension "${APP_NAME}.app" \
    --app-drop-link 470 212 \
    --no-internet-enable \
    "${DIST}/${DMG_NAME}" \
    "${STAGE}"
else
  mkdir -p "${STAGE}/.background"
  cp "${ROOT}/macos/dmg-background@2x.png" "${STAGE}/.background/background.png"
  cp "${ICNS_PATH}" "${STAGE}/.VolumeIcon.icns"
  ln -s /Applications "${STAGE}/Applications"
  hdiutil create -volname "${APP_NAME}" -srcfolder "${STAGE}" -ov -format UDRW "${DIST}/rw.dmg"
  MOUNT_DIR="$(hdiutil attach -readwrite -noverify -noautoopen "${DIST}/rw.dmg" | awk -F'\t' '/\/Volumes\// {print $NF; exit}')"
  if command -v SetFile >/dev/null 2>&1; then
    SetFile -c icnC "${MOUNT_DIR}/.VolumeIcon.icns" || true
    SetFile -a C "${MOUNT_DIR}" || true
  fi
  osascript <<EOF || echo "WARN: Finder DMG styling skipped"
tell application "Finder"
  tell disk "${APP_NAME}"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 860, 520}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 116
    set background picture of viewOptions to file ".background:background.png"
    set position of item "${APP_NAME}.app" of container window to {190, 212}
    set position of item "Applications" of container window to {470, 212}
    close
    open
    update without registering applications
    delay 2
  end tell
end tell
EOF
  sync
  hdiutil detach "${MOUNT_DIR}" || hdiutil detach -force "${MOUNT_DIR}"
  hdiutil convert "${DIST}/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "${DIST}/${DMG_NAME}"
  rm -f "${DIST}/rw.dmg"
fi

ls -lh "${DIST}/${DMG_NAME}"
echo "==> Done: ${DIST}/${DMG_NAME}"
