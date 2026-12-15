#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
mkdir "$d/out"
python3 Shortcuts/web.py "$d/OneHealth Web.shortcut"
shortcuts sign -m anyone -i "$d/OneHealth Web.shortcut" -o "$d/out/OneHealth Web.shortcut"
cp "$d/out/OneHealth Web.shortcut" resources/
