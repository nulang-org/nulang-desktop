# Direct embedding continuation — contract v0.2 (experimental)

The existing `nulang-ui/1` and `nulang-ui-msg/1` wire versions are unchanged.
DR-001 still requires a system WebView, and the compiler, VM and shared UI
protocol remain owned by NuLang Core.

## Two explicitly selected execution paths

- Legacy: the original admitted #2920 executable, with unchanged SHA-256
  verification, runs a fixed expression in a bounded child process.
- Embedded: `embedding/` links the actual NuLang crate from source commit
  `8e25bc0e2d320a8110f60128121ce99caea56bfe` with
  `default-features = false`. Its independent committed lockfile resolves the
  minimal dependency graph; it does **not** assert byte-identical linkage or
  dependency versions to the original full CLI artifact. No CLI child is run.
  The native launcher selects the trusted embedded executable with
  `--embedded` instead of `--runtime`.

The embedded broker compiles a fixed, effect-free bundled source fixture
through the upstream lexer, parser, type checker, HIR, MIR and bytecode
compiler. It hands the canonical admitted action to the existing upstream
`web::action_dispatch::invoke_zero_arg_action`, which resolves the function
from compiler-owned metadata and runs the actual VM. The host does not
construct a bytecode program, parse NuLang independently, or synthesize a
return value.

The authoritative local document is validated by the canonical protocol.
Admission checks the trusted capability grant, document identity, revision,
registered action ID and placement, payload and identifiers before the
compiler callback is entered. Even a compiled function that the Core
resolver can resolve is inaccessible unless the document grants it. A
parameterized handler remains unsupported by the upstream zero-argument
resolver. The one-shot grant is consumed before execution; a successful
result commits exactly one validated atomic patch.

This is still a one-window, one-action fixture, not compiler-generated UI,
a multi-action authenticated live session, a generic effect sandbox or a
stable public embedding API. Upstream compiler-owned parameter binding
and session authorization work (#1408, #1662, #1663, #2394, #2591, #2600)
remain separate development lineages. Do not replace their authority
contracts or merge them implicitly.

## Bounded local transport

- Snapshot and patch are each capped at 16 KiB, with bounded reads before
  allocation and strict single-line, UTF-8 JSON object parsing (duplicate
  keys and nonfinite constants denied).
- Stderr is drained concurrently, capped at 16 KiB cumulatively, and never
  retained in memory as a full buffer.
- One action is allowed, capped at 4096 bytes plus its newline. The writer
  closes stdin; the Rust broker requires exactly one complete frame and
  EOF before invoking any runtime action. An extra frame fails closed.
- The launcher supervises the private group with a deadline on each
  exchange, and kills/reaps it on transport failure. It is not an OS sandbox
  against malicious same-user executables or deliberately detached groups.
- Legacy CLI stdout is read through a 65-byte limit and oversized output
  triggers child termination. Legacy CLI stderr is discarded. No new
  runtime grants are introduced. The outer worker enforces the time limit.

## Verification

```sh
cargo test --locked
cargo build --locked
DESKTOP_HOST="$PWD/target/debug/nulang-desktop-proof" python3 tests/test_broker.py -v
python3 tests/test_worker.py -v

cargo test --manifest-path embedding/Cargo.toml --locked
cargo build --manifest-path embedding/Cargo.toml --locked
cargo tree --manifest-path embedding/Cargo.toml --locked -e features -i nulang
DESKTOP_HOST="$PWD/embedding/target/debug/nulang-desktop-embedding" \
DESKTOP_EMBEDDED=1 xvfb-run -a python3 tests/test_native.py -v
```

The legacy native lane still requires the original verified runtime artifact
and runs with `NULANG_RUNTIME` set. Transport-only tests use a fixture
digest when that artifact is not present; they do not claim to execute
NuLang. For interactive embedded usage:

```sh
python3 native/linux.py --host "$PWD/embedding/target/debug/nulang-desktop-embedding" --embedded
```

The new embedding lock audit exits successfully with no reported
vulnerabilities and one upstream unmaintained-dependency warning
(`rustls-pemfile` 2.2.0, RUSTSEC-2025-0134). Do not suppress or reinterpret
that warning as a clean advisory report. Replacing it requires coordinated
upstream Core maintenance; the desktop repository must not silently
fork Core or alter the security baseline.
