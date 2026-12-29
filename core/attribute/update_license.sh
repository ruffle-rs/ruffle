#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "$0")/../.." && pwd)"
cd "$repo_root"

temp_dir="$(mktemp -d)"
trap 'rm -rf "$temp_dir"' EXIT

cargo attribution --all-features --output-dir "$temp_dir/attribution"
python3 "$repo_root/core/attribute/render_license.py" "$repo_root/LICENSE.md" "$temp_dir/attribution/dependencies.toml" "$temp_dir/attribution/licenses"
