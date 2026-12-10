#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
destination=${1:?usage: bash add-probe.sh INITIALIZED_FIXTURE}
git -C "$destination" apply "$here/reference.patch"
cp "$here/probe.rs" "$destination/src/mcp/tools/probe.rs"
cp "$here/context_test.rs" "$destination/tests/mcp_context.rs"
