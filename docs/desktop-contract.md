# Desktop host contract — 0.1 experimental

The [v0.2 direct embedding continuation](desktop-embedding.md) extends the
private transport and compiler execution path without changing either wire
protocol. This document retains the predecessor design and provenance.

## Decision and authority

The standalone desktop host owns system windows, WebView containment, private
transport and local capability admission. NuLang Core remains authoritative for
compiler semantics, bytecode, effects, runtime behavior and the existing
`nulang-ui/1` and `nulang-ui-msg/1` wire contracts. No change to Core is required.

Core main reviewed: `2f72f2c31e823a6785bb52fceeadfd6ff43e2cc3`.
Pinned protocol dependency: security-refresh PR #2920 head
`8e25bc0e2d320a8110f60128121ce99caea56bfe`.
This is an experimental dependency pin, not an approved upstream release.

Core inspection:
- [DR-001](https://github.com/nulang-org/nulang/blob/2f72f2c31e823a6785bb52fceeadfd6ff43e2cc3/docs/DECISIONS.md)
  accepts system WebViews and rejects a custom renderer.
- [Core admission](https://github.com/nulang-org/nulang/blob/2f72f2c31e823a6785bb52fceeadfd6ff43e2cc3/CONTRIBUTING.md)
  prefers capability packages and libraries.
- [Semantic stabilization](https://github.com/nulang-org/nulang/blob/2f72f2c31e823a6785bb52fceeadfd6ff43e2cc3/docs/SEMANTIC_STABILIZATION_CONTRACT.md)
  prioritizes exact executable evidence and behavioral parity.
- [Public embedding modules](https://github.com/nulang-org/nulang/blob/2f72f2c31e823a6785bb52fceeadfd6ff43e2cc3/src/lib.rs)
  expose VM, CoreVM and host effect ABI; public visibility alone is not an
  embedding stability promise.
- [Web action dispatch](https://github.com/nulang-org/nulang/blob/2f72f2c31e823a6785bb52fceeadfd6ff43e2cc3/src/web/action_dispatch.rs)
  resolves zero-argument compiler metadata but the examined main implementation
  does not itself enforce trusted document identity. Do not expose it directly
  to untrusted IPC. [#1408](https://github.com/nulang-org/nulang/pull/1408),
  [#1662](https://github.com/nulang-org/nulang/pull/1662),
  [#1663](https://github.com/nulang-org/nulang/pull/1663) and
  [#2394](https://github.com/nulang-org/nulang/pull/2394) are relevant authority work.
- [#2369](https://github.com/nulang-org/nulang/pull/2369),
  [#2587](https://github.com/nulang-org/nulang/pull/2587),
  [#2591](https://github.com/nulang-org/nulang/pull/2591) and
  [#2600](https://github.com/nulang-org/nulang/pull/2600) are existing semantic UI
  and compiler-backed session/conformance work; preserve their ancestry.
- [#210](https://github.com/nulang-org/nulang/pull/210) provides a mobile action
  precedent; [#2290](https://github.com/nulang-org/nulang/pull/2290) covers
  ownership boundaries; [#2926](https://github.com/nulang-org/nulang/pull/2926)
  continues Core stabilization. Do not merge or duplicate these lineages.

## Private one-shot process transport

Version 0.1 is an implementation contract, not a new serialized wire protocol.
A trusted launcher passes the admitted absolute runtime path and a fresh
window/document identity to the private Rust broker. The broker emits exactly
one newline-delimited canonical snapshot (revision 1), receives at most one
canonical action line (4096 bytes, UTF-8, no additional message), then emits
exactly one patch (revision 2) on success and exits. Denial exits nonzero
without a patch. The launcher bounds startup and action deadlines to ten seconds
and cleans up its private process group and temporary working directory.
Host and runtime are separate processes; this is intentional until embedding
interfaces and authority are qualified.

Admission requires the actual document ID and current revision, the single
registered server-placement `compute` action, null payload, bounded ASCII
correlation and idempotency identifiers, and an unconsumed trusted grant.
No user-controlled expression or argument reaches the runtime. The grant is
consumed before execution, including on failure; replay or retry is denied.
No general durable idempotency or exactly-once guarantee is claimed.

The canonical upstream Rust types validate the snapshot, action and patch.
Unknown envelope fields are rejected by comparing the parsed value with the
canonical typed serialization. The broker applies the patch atomically to its
authoritative document. The narrow bundled page stages and validates the
fixture's exact patch operations before updating textContent and disabled state.
Its JS does not implement a general protocol parser, compiler, or renderer.

## Extension gates

1. Replace the CLI proof with an audited, supported embedding path that uses
   compiler-owned action binding and document/session authority.
2. Reuse the accepted upstream web renderer and protocol conformance harness.
3. Add multi-action sessions, authenticated identity, bounded queues, recovery
   and idempotency receipts only against a reviewed versioned contract.
4. Qualify platform-specific isolation and packaging on Linux, Windows and macOS.
5. No production releases before independent review, exact head, security
   qualification, and applicable repository checks pass.
