#!/usr/bin/env bash
# Package LiveMix for macOS (Apple Silicon arm64): creates LiveMix.app, .dmg, and .zip.
# Usage:
#   ./scripts/package-macos.sh
#   ./scripts/package-macos.sh --skip-build --version 0.0.1-alpha.9
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SKIP_BUILD=0
VERSION=""
OUT_DIR="${ROOT}/dist"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-build) SKIP_BUILD=1; shift ;;
    --version) VERSION="${2:-}"; shift 2 ;;
    --out-dir) OUT_DIR="${2:-}"; shift 2 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done

if [[ -z "${VERSION}" ]]; then
  VERSION="$(grep -E '^version\s*=' "${ROOT}/app/Cargo.toml" | head -n 1 | sed -E 's/.*"([^"]+)".*/\1/')"
fi

TARGET="aarch64-apple-darwin"
if [[ "${SKIP_BUILD}" -eq 0 ]]; then
  rustup target add "${TARGET}" >/dev/null 2>&1 || true
  cargo build --locked --release --target "${TARGET}" --manifest-path "${ROOT}/app/Cargo.toml"
fi

BIN="${ROOT}/app/target/${TARGET}/release/livemix"
if [[ ! -f "${BIN}" ]]; then
  # Fallback for native single-target build output
  BIN="${ROOT}/app/target/release/livemix"
fi
if [[ ! -f "${BIN}" ]]; then
  echo "Could not find livemix release binary." >&2
  exit 1
fi

APP="${OUT_DIR}/LiveMix.app"
MACOS_DIR="${APP}/Contents/MacOS"
RES_DIR="${APP}/Contents/Resources"
DMG_STAGE="${OUT_DIR}/dmg-stage"
DMG_OUT="${OUT_DIR}/LiveMix-macOS-arm64-${VERSION}.dmg"
ZIP_OUT="${OUT_DIR}/LiveMix-macOS-arm64.zip"

rm -rf "${APP}" "${DMG_STAGE}" "${DMG_OUT}" "${ZIP_OUT}"
mkdir -p "${MACOS_DIR}" "${RES_DIR}"

cp "${BIN}" "${MACOS_DIR}/livemix"
chmod +x "${MACOS_DIR}/livemix"

# Icon & licenses
cp "${ROOT}/app/assets/livemix.icns" "${RES_DIR}/livemix.icns"
cp "${ROOT}/README.md" "${RES_DIR}/README.md"
cp "${ROOT}/CHANGELOG.md" "${RES_DIR}/CHANGELOG.md"
cp "${ROOT}/docs/THIRD-PARTY-MIT.txt" "${RES_DIR}/THIRD-PARTY-MIT.txt"
cp "${ROOT}/docs/NDI-LICENSE.txt" "${RES_DIR}/NDI-LICENSE.txt"

# Info.plist with TCC permissions for capture, audio, screen recording, and LAN discovery
cat > "${APP}/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>LiveMix</string>
  <key>CFBundleExecutable</key>
  <string>livemix</string>
  <key>CFBundleIconFile</key>
  <string>livemix</string>
  <key>CFBundleIdentifier</key>
  <string>com.aliefadityanugraha.livemix</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>LiveMix</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSCameraUsageDescription</key>
  <string>LiveMix uses cameras and capture devices as live video inputs.</string>
  <key>NSMicrophoneUsageDescription</key>
  <string>LiveMix uses microphones and audio interfaces for live mixing and streaming.</string>
  <key>NSScreenCaptureUsageDescription</key>
  <string>LiveMix captures displays and windows for live video switching.</string>
  <key>NSLocalNetworkUsageDescription</key>
  <string>LiveMix uses the local network for NDI, OMT, SRT, Web Controller, and Tally Lights.</string>
</dict>
</plist>
PLIST

# Optional: bundle FFmpeg / FFprobe when static or explicitly provided
FF_SRC="${LIVEMIX_FFMPEG_DIR:-}"
if [[ -n "${FF_SRC}" && -f "${FF_SRC}/ffmpeg" ]]; then
  cp "${FF_SRC}/ffmpeg" "${MACOS_DIR}/ffmpeg"
  chmod +x "${MACOS_DIR}/ffmpeg"
  if [[ -f "${FF_SRC}/ffprobe" ]]; then
    cp "${FF_SRC}/ffprobe" "${MACOS_DIR}/ffprobe"
    chmod +x "${MACOS_DIR}/ffprobe"
  fi
  if [[ -f "${FF_SRC}/LICENSE" ]]; then
    cp "${FF_SRC}/LICENSE" "${RES_DIR}/FFMPEG-LICENSE.txt"
  fi
  echo "Bundled FFmpeg from ${FF_SRC}"
fi

# Optional: bundle NDI runtime dylib if present or URL supplied
NDI_FOUND=0
for dir in \
  "${LIVEMIX_NDI_DIR:-}" \
  "${NDI_RUNTIME_DIR_V6:-}" \
  "${NDI_RUNTIME_DIR_V5:-}" \
  "/Library/NDI SDK for Apple/lib/macOS" \
  "/usr/local/lib"; do
  if [[ -n "${dir}" && -f "${dir}/libndi.dylib" ]]; then
    cp "${dir}/libndi.dylib" "${MACOS_DIR}/libndi.dylib"
    echo "Bundled NDI runtime from ${dir}/libndi.dylib"
    NDI_FOUND=1
    break
  fi
done
if [[ "${NDI_FOUND}" -eq 0 && -n "${NDI_MACOS_DYLIB_URL:-}" ]]; then
  curl -fsSL "${NDI_MACOS_DYLIB_URL}" -o "${MACOS_DIR}/libndi.dylib"
  echo "Bundled NDI runtime from NDI_MACOS_DYLIB_URL"
fi

# Optional: bundle external Title templates (.json / .gtzip)
TITLES_DIR="${MACOS_DIR}/titles"
if [[ -n "${LIVEMIX_TITLES_DIR:-}" && -d "${LIVEMIX_TITLES_DIR}" ]]; then
  mkdir -p "${TITLES_DIR}"
  find "${LIVEMIX_TITLES_DIR}" -type f \( -name '*.json' -o -name '*.gtzip' \) -exec cp -f {} "${TITLES_DIR}/" \;
  echo "Bundled titles from ${LIVEMIX_TITLES_DIR}"
elif [[ -n "${TITLES_BUNDLE_URL:-}" ]]; then
  TMP_ZIP="$(mktemp -t livemix-titles.XXXXXX.zip)"
  TMP_DIR="$(mktemp -d -t livemix-titles.XXXXXX)"
  if curl -fsSL "${TITLES_BUNDLE_URL}" -o "${TMP_ZIP}"; then
    unzip -q -o "${TMP_ZIP}" -d "${TMP_DIR}"
    mkdir -p "${TITLES_DIR}"
    find "${TMP_DIR}" -type f \( -name '*.json' -o -name '*.gtzip' \) -exec cp -f {} "${TITLES_DIR}/" \;
    echo "Bundled titles from ${TITLES_BUNDLE_URL}"
  else
    echo "Warning: could not download titles from ${TITLES_BUNDLE_URL}; continuing."
  fi
  rm -rf "${TMP_ZIP}" "${TMP_DIR}"
fi

# Ad-hoc sign so Apple Silicon permits execution cleanly
codesign --force --deep --sign - "${APP}"

# Build drag-to-Applications .dmg
mkdir -p "${DMG_STAGE}"
cp -R "${APP}" "${DMG_STAGE}/LiveMix.app"
ln -s /Applications "${DMG_STAGE}/Applications"
hdiutil create -volname "LiveMix ${VERSION}" -srcfolder "${DMG_STAGE}" -ov -format UDZO "${DMG_OUT}"
rm -rf "${DMG_STAGE}"

# Build portable .zip
(cd "${OUT_DIR}" && ditto -c -k --sequesterRsrc --keepParent "LiveMix.app" "$(basename "${ZIP_OUT}")")

echo "Created:"
echo "  ${DMG_OUT}"
echo "  ${ZIP_OUT}"
