#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
destination=${1:?usage: bash add-probe.sh INITIALIZED_FIXTURE}
git -C "$destination" apply "$here/reference.patch"
cp "$here/probe.rs" "$destination/src/mcp/tools/probe.rs"
mkdir -p "$destination/tests/support"
cp "$here/mcp_process.rs" "$destination/tests/support/mcp_process.rs"
cp "$here/context_test.rs" "$destination/tests/mcp_context.rs"
cp "$here/runtime_test.rs" "$destination/tests/mcp_runtime.rs"
python3 - "$destination/src/app.rs" <<'PY'
import sys
from pathlib import Path
path = Path(sys.argv[1])
source = path.read_text()
anchor = "        .with_migrations(migrations())"
assert source.count(anchor) == 1
path.write_text(source.replace(anchor, '''        .with_services(|services| {
            services.singleton(|_| async { Ok(crate::mcp::FixtureService(42)) });
        })
''' + anchor))
PY
printf '\npub(crate) use tools::FixtureService;\n' >>"$destination/src/mcp/mod.rs"
printf '\npub(crate) use probe::FixtureService;\n' >>"$destination/src/mcp/tools/mod.rs"
cp "$here/auth.rs" "$destination/src/mcp/auth.rs"
