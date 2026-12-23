#!/usr/bin/env sh
set -eu
ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
GAP="${GAP_ROOT:-$ROOT/../GraphProtocol}"
test -d "$GAP/.git" || { echo "missing GraphProtocol at $GAP"; exit 1; }
head="$(git -C "$GAP" rev-parse HEAD)"
git -C "$GAP" fetch -q origin
origin="$(git -C "$GAP" rev-parse origin/main)"
echo "HEAD=$head"
echo "origin/main=$origin"
test "$head" = "$origin" || { echo "GraphProtocol behind origin/main; update required"; exit 1; }
test -z "$(git -C "$GAP" status --short)" || { echo "warning: GraphProtocol working tree is dirty"; }
echo "ok: GraphProtocol is at latest origin/main"
