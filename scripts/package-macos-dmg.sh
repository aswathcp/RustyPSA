#!/usr/bin/env bash
set -euo pipefail

# Packages a compiled RustyPSA macOS binary into a RustyPSA.app bundle
# and a drag-to-Applications .dmg disk image.
# Usage: scripts/package-macos-dmg.sh <binary_path> <output_dmg_path> <version>

BIN_PATH="${1:?Usage: $0 <binary_path> <output_dmg_path> <version>}"
OUT_DMG="${2:?Usage: $0 <binary_path> <output_dmg_path> <version>}"
VERSION="${3:-1.5.1}"

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ICON_PNG="${REPO_ROOT}/assets/icon.png"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "${WORK_DIR}"' EXIT

APP_DIR="${WORK_DIR}/dmg-root/RustyPSA.app"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

# 1. Copy binary
cp "${BIN_PATH}" "${APP_DIR}/Contents/MacOS/rustypsa"
chmod +x "${APP_DIR}/Contents/MacOS/rustypsa"

# 2. Generate .icns icon from assets/icon.png
ICONSET="${WORK_DIR}/icon.iconset"
mkdir -p "${ICONSET}"
for sz in 16 32 128 256 512; do
  sips -z "${sz}" "${sz}" "${ICON_PNG}" --out "${ICONSET}/icon_${sz}x${sz}.png" >/dev/null
  sz2=$((sz * 2))
  sips -z "${sz2}" "${sz2}" "${ICON_PNG}" --out "${ICONSET}/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "${ICONSET}" -o "${APP_DIR}/Contents/Resources/icon.icns"

# 3. Write Info.plist
cat > "${APP_DIR}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>RustyPSA</string>
  <key>CFBundleDisplayName</key>
  <string>RustyPSA</string>
  <key>CFBundleIdentifier</key>
  <string>io.github.aswathcp.rustypsa</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleExecutable</key>
  <string>rustypsa</string>
  <key>CFBundleIconFile</key>
  <string>icon.icns</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.utilities</string>
</dict>
</plist>
EOF

# 4. Ad-hoc codesign so Gatekeeper/macOS doesn't reject modified/lipo'd binary
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "${APP_DIR}" >/dev/null 2>&1 || true
fi

# 5. Add /Applications symlink for drag-and-drop install
ln -s /Applications "${WORK_DIR}/dmg-root/Applications"

# 6. Create compressed DMG
mkdir -p "$(dirname "${OUT_DMG}")"
rm -f "${OUT_DMG}"
hdiutil create \
  -volname "RustyPSA ${VERSION}" \
  -srcfolder "${WORK_DIR}/dmg-root" \
  -ov \
  -format UDZO \
  "${OUT_DMG}" >/dev/null

echo "Created ${OUT_DMG}"
