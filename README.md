# NuLang Desktop

Experimental Linux system-WebView host for NuLang applications. Apache-2.0.

This repository is deliberately a **proof of a desktop boundary**, not a production
desktop framework or a replacement for NuLang Web. It preserves [DR-001][dr] and
uses the upstream renderer-neutral protocol crate without copying it.

## What the proof does

- Runs a native GTK 3 / WebKitGTK 4.1 window with immutable bundled HTML.
- Uses a Rust one-shot, session-scoped IPC broker and upstream canonical
  snapshot/action/patch types, validators, and atomic patch application.
- Executes the fixed pure expression `40 + 2` in the real, checksum-pinned NuLang
  bytecode CLI; the Rust broker translates its result into a semantic UI patch.
- Accepts no arbitrary code, OS capability, payload, shell command, remote
  navigation, remote content, or retry. No daemon or external network is needed.

The host constructs the fixture snapshot and patch. The separate
`embedding/` proof links the actual minimal-feature Core VM and executes a
compiler-produced fixed function through Core's compiler-backed zero-argument
action dispatcher. It is **not** yet a compiler-generated desktop UI,
general renderer or arbitrary-program embedding API. See the
[direct embedding continuation](docs/desktop-embedding.md).
Read [the contract](docs/desktop-contract.md) and [the security limits](SECURITY.md).

## Local qualification

Requirements: Linux, Rust 1.97.1 (qualification version), Python 3 with PyGObject,
GTK 3, WebKitGTK 4.1, Xvfb, and an explicitly admitted NuLang runtime.
No system packages are installed by the tests.

```sh
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
# Obtain the precise upstream CI artifact documented in docs/qualification.md.
# Run from a fresh checkout with an absolute target path:
export CARGO_TARGET_DIR="$PWD/target"
cargo build --locked
DESKTOP_HOST="$CARGO_TARGET_DIR/debug/nulang-desktop-proof" \
NULANG_RUNTIME=/absolute/path/to/verified/nulang \
  xvfb-run -a python3 tests/test_native.py -v
```

For an interactive local window, pass those paths to
`python3 native/linux.py --host ... --runtime ...`.
The launcher rejects other runtime hashes. The upstream CI artifact is
experimental and may expire; do not substitute an unrelated binary.

The direct embedding and bounded-transport regression commands are documented in [desktop embedding](docs/desktop-embedding.md).

No installer, update channel, cloud service, platform SDK, release or production
readiness claim is included. Independent review and exact-head qualification
are required before any merge.

[dr]: https://github.com/nulang-org/nulang/blob/2f72f2c31e823a6785bb52fceeadfd6ff43e2cc3/docs/DECISIONS.md

For the review-only Core protocol convergence, compiler transcript compatibility, and authority blockers, see [canonical ingress](docs/canonical-ingress.md).
