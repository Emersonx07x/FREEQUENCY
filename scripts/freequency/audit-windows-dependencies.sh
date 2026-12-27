#!/usr/bin/env bash
# Dependency inventory only; no builds and no feature removals.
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
