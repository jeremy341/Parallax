#!/bin/sh
set -eu
cd "$(dirname "$0")"
rm -rf dist
PYTHON=${PYTHON:-python3}
if ! command -v "$PYTHON" >/dev/null 2>&1 || ! "$PYTHON" --version >/dev/null 2>&1; then
  PYTHON=python
fi
for target in chrome firefox; do
  "$PYTHON" tools/package.py "$target"
done
ls dist/*.zip
