#!/usr/bin/env bash
# Compile the native application and NSIS package on Windows, using upstream's build system.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
ROOT="$PWD"
if [[ "${MSYSTEM:-}" != UCRT64 && "${MSYSTEM:-}" != CLANGARM64 ]]; then
  echo "Abra o terminal MSYS2 UCRT64 (Windows x64) ou CLANGARM64 (Windows ARM64)." >&2
  exit 2
fi

if [[ "${1:-}" == --install-deps ]]; then
  p="$MINGW_PACKAGE_PREFIX"
  pacman -S --needed base-devel git mingw-w64-ucrt-x86_64-nsis \
    "$p"-{adwaita-icon-theme,cmake,gdk-pixbuf2,gettext-runtime,gettext-tools} \
    "$p"-{gst-libav,gst-plugins-bad,gst-plugins-base,gst-plugins-good} \
    "$p"-{gst-plugins-ugly,gstreamer,gtk4,hicolor-icon-theme,libadwaita} \
    "$p"-{ninja,perl,pkgconf,rust,shared-mime-info,toolchain,wavpack}
  if [[ "$MSYSTEM" == UCRT64 ]]; then pacman -S --needed "$p"-libgfortran; fi
elif [[ $# != 0 ]]; then
  echo "Uso: bash scripts/freequency/build-windows.sh [--install-deps]" >&2
  exit 2
fi
for cmd in cargo rustc cmake ninja pkg-config msgfmt git; do
  command -v "$cmd" >/dev/null || { echo "Dependência ausente: $cmd. Use --install-deps."; exit 3; }
done
rustc --version
pkg-config --atleast-version=4.20 gtk4 || { echo 'GTK >= 4.20 é necessário'; exit 3; }
pkg-config --atleast-version=1.9 libadwaita-1 || { echo 'libadwaita >= 1.9 é necessário'; exit 3; }
pkg-config --atleast-version=1.26 gstreamer-1.0 || { echo 'GStreamer >= 1.26 é necessário'; exit 3; }
# xtask resolves its resources from the Git root. ZIP distributions have no .git.
if [[ ! -d .git && ! -f .git ]]; then git init --quiet; fi
mkdir -p dist
export RUFIN_ARTIFACT_ROOT="$(cygpath -m "$ROOT")/dist"
commit="$(git rev-parse --short HEAD 2>/dev/null || printf source-archive)"
time cmake --preset release-package "-DRUFIN_COMMIT=${commit}-freequency-v0.6.0"
time cmake --build --preset release-package --target rufin-native-package
if [[ "$MSYSTEM" == CLANGARM64 ]]; then
  installer=dist/FREEQUENCY-0.6.0-arm64-setup.exe
else
  installer=dist/FREEQUENCY-0.6.0-setup.exe
fi
[[ -s "$installer" ]] || { echo "Instalador esperado ausente: $installer" >&2; exit 4; }
ls -lh "$installer"
printf '\nInstalador criado em: %s\\dist\n' "$(cygpath -w "$ROOT")"
