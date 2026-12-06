# Canonical ingress convergence (experimental)

Desktop #1 and #2 remain immutable predecessors. The new Core pin is review-only
[Core #2940](https://github.com/nulang-org/nulang/pull/2940), exact
`ef3261246b303c9fd5538ea43eee7a5ca5d6107b`, tree
`718078adcfa111244fafbffe1a3c37f628d9f209`. Its ordered convergence commit
`b733115e87766faa06bb3bfa48d546ff3b5c2209` preserves #2920 and #2931 as parents.
The original legacy CLI executable remains admitted by the original hash;
it is not claimed to have been rebuilt from the new source pin.

The public canonical decoder now validates ingress. Exact #2931 golden fixtures
are copied verbatim as test data with provenance and hashes. The old pin accepted
the duplicate-event fixture (RED); the new pin denies it (GREEN). Both wire
versions remain unchanged. No Desktop fork of protocol validation exists.

The experimental read-only `DesktopReplica` consumes canonical snapshots
and patches, rejects non-round-trippable fields instead of silently discarding
them, and delegates atomic revision checking and graph changes to Core. The
exact compiler-generated transcript from #2600, commit
`17d14aadd8e067d1a89f51a6a27192d39f745747`, is copied verbatim from
`crates/nulang-ui-protocol/browser/live-session-fixture.json`.
Keyed snapshot/reorder/add replay succeeds without constructing a document in
Desktop. The form acknowledgement patch is explicitly rejected with no state
change: `acknowledged_inputs` is absent from the current canonical type.
This is a transcript compatibility proof, not native rendering of general
compiler output or execution of a multi-action application.

## Required authority convergence before live execution

- Core #2600 / #2591 / #2394 owns compiler-generated UI templates and the
  authorization/revocation/commit lifecycle. Its convergence onto the new
  audited Core tree conflicts in .cargo/audit.toml, Cargo.toml, Cargo.lock,
  protocol lib, persistence and sqlite_compat. Preserve the patched dependency
  baseline and reconcile semantics with the upstream owners; do not resolve
  these files by blanket ours/theirs.
- #1408 / #1662 / #1663 owns authoritative action document binding, scalar
  prebinding and session replay admission. #1663's admission registry is
  crate-private; #1662's binder deliberately does not execute parameterized
  handlers. Its merge conflicts in reactivity.rs where later fixes use
  null-prototype signal maps and submit-only form handling. Retain both
  security fixes during client-runtime extraction. Do not invent metadata
  from browser payloads or expose the registry without an audited Core API.
- Full multi-action desktop execution requires a trusted scope, per-action
  compiler-derived binding plans, bounded idempotency reservations, revocation
  checks at commit, input acknowledgement parity, and actual native tests.
  Until qualified, keep the one-shot broker and no arbitrary code/effects.

The Core maintenance candidate uses rustls's own maintained PEM decoder, removes
rustls-pemfile from the lockfiles, and preserves other versions. Local focused
source-level tests cover PEM decoding; real Core TCP/mTLS integration and
independent review remain separate required gates.
