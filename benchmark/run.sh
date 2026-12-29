#!/usr/bin/env bash
set -euo pipefail
base="$(cd "$(dirname "$0")" && pwd)"
tools="$base/../target/bench-tools"
if [[ ! -x "$tools/.venv/bin/python" ]]; then
    uv venv --python 3.12 "$tools/.venv"
fi
uv pip install --quiet --python "$tools/.venv/bin/python" -r "$base/requirements.txt"
exec "$tools/.venv/bin/python" "$base/run.py" "$@"
