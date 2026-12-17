#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
FW_DIR="$ROOT/firmware/karhutla_esp32_rs"
APP_DIR="$ROOT/karhutla_app"

echo "=== [1/4] Checking no_std karhutla-core build ==="
(cd "$FW_DIR" && cargo check -p karhutla-core --lib --target x86_64-unknown-linux-gnu)

echo "=== [2/4] Running unit tests + proptest (karhutla-core & karhutla-sim) ==="
(cd "$FW_DIR" && cargo test -p karhutla-core --target x86_64-unknown-linux-gnu)
(cd "$APP_DIR" && cargo test -p karhutla-protocol -p karhutla-sim)

echo "=== [3/4] Running Kani bounded model checking (karhutla-core) ==="
(cd "$FW_DIR" && cargo kani -p karhutla-core --lib)

echo "=== [4/4] Running Verus unbounded SMT verification ==="
verus --crate-type=lib "$FW_DIR/verus/karhutla_proofs.rs"

echo "=== All verification layers passed ==="
