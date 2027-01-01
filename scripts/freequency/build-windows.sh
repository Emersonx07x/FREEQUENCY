#!/usr/bin/env bash
# Compile the native application and NSIS package on Windows, using upstream's build system.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
ROOT="$PWD"
if [[ "${MSYSTEM:-}" != UCRT64 && "${MSYSTEM:-}" != CLANGARM64 ]]; then
  echo "Abra o terminal MSYS2 UCRT64 (Windows x64) ou CLANGARM64 (Windows ARM64)." >&2
  exit 2
fi

install_deps=false
verify=false
for arg in "$@"; do
  case "$arg" in
    --install-deps) install_deps=true ;;
    --verify) verify=true ;;
    *) echo "Uso: bash scripts/freequency/build-windows.sh [--install-deps] [--verify]" >&2; exit 2 ;;
  esac
done
if $install_deps; then
  p="$MINGW_PACKAGE_PREFIX"
  pacman -S --needed base-devel git mingw-w64-ucrt-x86_64-nsis \
    "$p"-{adwaita-icon-theme,cmake,gdk-pixbuf2,gettext-runtime,gettext-tools} \
    "$p"-{gst-libav,gst-plugins-bad,gst-plugins-base,gst-plugins-good} \
    "$p"-{gst-plugins-ugly,gstreamer,gtk4,hicolor-icon-theme,libadwaita} \
    "$p"-{ninja,perl,pkgconf,rust,shared-mime-info,toolchain,wavpack}
  if [[ "$MSYSTEM" == UCRT64 ]]; then pacman -S --needed "$p"-libgfortran; fi
  if $verify; then pacman -S --needed python; fi
fi
for cmd in cargo rustc cmake ninja pkg-config msgfmt git cygpath sha256sum mktemp; do
  command -v "$cmd" >/dev/null || { echo "Dependência ausente: $cmd. Use --install-deps."; exit 3; }
done
rustc --version
pkg-config --atleast-version=4.20 gtk4 || { echo 'GTK >= 4.20 é necessário'; exit 3; }
pkg-config --atleast-version=1.9 libadwaita-1 || { echo 'libadwaita >= 1.9 é necessário'; exit 3; }
pkg-config --atleast-version=1.26 gstreamer-1.0 || { echo 'GStreamer >= 1.26 é necessário'; exit 3; }
# Verified local packages follow the native Windows gate; CI also runs the portable
# SQLite and JavaScript preflight checks. Require a
# clean, committed source tree; plain builds from source archives remain usable.
check_candidate() {
  local status
  status="$(git status --porcelain --untracked-files=normal)" || exit 5
  [[ "$(git rev-parse --verify HEAD 2>/dev/null)" == "$candidate" ]] &&
    [[ -z "$status" ]] || {
      echo 'A revisão ou os arquivos-fonte mudaram; interrompendo a homologação.' >&2
      exit 5
    }
}
if $verify; then
  command -v python3 >/dev/null || { echo 'Python ausente. Use --install-deps.' >&2; exit 3; }
  [[ -e .git ]] && candidate="$(git rev-parse --verify HEAD 2>/dev/null)" || {
    echo 'A homologação requer um checkout Git com commit identificado.' >&2
    exit 5
  }
  check_candidate
  python3 scripts/freequency/validate-source.py
  python3 scripts/freequency/validate-stage-030.py
  python3 scripts/freequency/validate-release-060.py
  msgfmt --check --check-format -o /dev/null locales/pt_BR.po
  bash scripts/freequency/test-release-windows.sh
  bash scripts/freequency/audit-windows-dependencies.sh
  check_candidate
fi
# xtask resolves its resources from the Git root. ZIP distributions have no .git.
if [[ ! -d .git && ! -f .git ]]; then git init --quiet; fi
mkdir -p dist
if [[ "$MSYSTEM" == CLANGARM64 ]]; then
  installer=dist/FREEQUENCY-0.6.1-arm64-setup.exe
else
  installer=dist/FREEQUENCY-0.6.1-setup.exe
fi
# Package into a unique empty directory, not the final destination. An old
# installer cannot satisfy a subsequent build, even with a reused CMake cache.
stage="$(mktemp -d "$ROOT/dist/.build-XXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
export RUFIN_ARTIFACT_ROOT="$(cygpath -m "$stage")"
commit="$(git rev-parse --short HEAD 2>/dev/null || printf source-archive)"
time cmake --preset release-package "-DRUFIN_COMMIT=${commit}-freequency-v0.6.1" "-DRUFIN_ARTIFACT_DIR:PATH=$RUFIN_ARTIFACT_ROOT"
time cmake --build --preset release-package --target rufin-native-package
name="${installer##*/}"
[[ -s "$stage/$name" ]] || { echo "Instalador novo esperado ausente: $name" >&2; exit 4; }
# Produce the checksum before promoting the completed artifact. Preserve a
# previous installer on any failed check, compilation or packaging.
(cd "$stage" && sha256sum "$name" > "$name.sha256" && sha256sum -c "$name.sha256")
if $verify; then check_candidate; fi
mv -f -- "$stage/$name" "$installer"
mv -f -- "$stage/$name.sha256" "$installer.sha256"
ls -lh "$installer"
printf '\nInstalador criado em: %s\\dist\n' "$(cygpath -w "$ROOT")"
if $verify; then
  printf 'Gate de compilação/regressões concluído para %s; testes manuais Windows ainda necessários.\n' "$candidate"
fi
