#!/usr/bin/env bash
# Dependency and feature inventory only; no builds or changes to Cargo.lock.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
host="$(rustc -vV | sed -n 's/^host: //p')"
[[ "$host" == *-windows-* ]] || { echo "Expected Windows Rust host, got: $host" >&2; exit 2; }
printf 'Windows dependency audit: %s\n' "$host"
for package in rufin cli xtask; do
  printf '\n--- %s (normal + build dependencies) ---\n' "$package"
  # xtask is build tooling, not a shipped runtime module. Keep it separate.
  # --locked ensures the audit never changes Cargo.lock.
  tree="$(cargo tree --locked --target "$host" --package "$package" --edges normal,build --prefix none --format '{p}')"
  printf '%s\n' "$tree"
  # Count distinct labels, not compilation units or shared DLLs.
  printf 'Distinct resolved package labels: '
  printf '%s\n' "$tree" | sed 's/ (\*)$//' | grep -E ' v[0-9]' | sort -u | wc -l
done


# The ordinary executable needs only the dependency-free restart handshake.
# Check the resolved graph, not just the manifest declarations. The optional
# backend is allowed only for an explicitly requested development build.
default_tree="$(cargo tree --locked --target "$host" --package rufin --edges normal,build --prefix none --format '{p} [{f}]')"
candidate_tree="$(cargo tree --locked --target "$host" --package rufin --features windows-update-candidate --edges normal,build --prefix none --format '{p} [{f}]')"
default_updater="$(grep -E '^windows-updater v' <<< "$default_tree" || true)"
candidate_updater="$(grep -E '^windows-updater v' <<< "$candidate_tree" || true)"
printf '\n--- Resolved updater features, default then candidate ---\n%s\n%s\n' "$default_updater" "$candidate_updater"
if [[ -z "$default_updater" || "$default_updater" == *windows-update-candidate* ]]; then
  echo 'Default executable must contain the handshake without the update candidate.' >&2
  exit 3
fi
if [[ "$candidate_updater" != *windows-update-candidate* ]]; then
  echo 'Explicit candidate build did not resolve the update backend.' >&2
  exit 3
fi
handshake_tree="$(cargo tree --locked --target "$host" --package windows-updater --no-default-features --edges normal,build --prefix none --format '{p}')"
if [[ "$(grep -Ec ' v[0-9]' <<< "$handshake_tree")" != 1 ]] || ! grep -qE '^windows-updater v' <<< "$handshake_tree"; then
  echo 'Default restart handshake unexpectedly has normal/build dependencies.' >&2
  printf '%s\n' "$handshake_tree" >&2
  exit 3
fi
echo 'Update backend is excluded from the default resolved feature graph.'
