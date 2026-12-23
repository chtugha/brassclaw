# Completed DCR cleanup after native account removal

A completed DCR registration remains available for credential refresh. This change
lets the existing native Auth owner release that retention after the account's
ExtensionOwned material has been revoked for a retained extension removal. The
writer authenticates the actual retained removal, original callback/account,
current revoked account and every selected encrypted cleanup closure in one
transaction. It performs no issuer I/O and grants no dispatch permission.

The existing DCR action retains the removal ID/incarnation, extension, account
revision and cleanup-receipt digest. Removal custody precedes flow, account and
secret observation. Missing or forged account confirmations and suppressed flow
writes fail closed. An unknown COMMIT reply stays an error; subsequent calls read
the exact original disposition before consulting mutable account state. The
completed callback and its original result remain unchanged.

The existing management-dispatch and retirement owners handle the issuer
obligation. Unknown DELETE outcomes stay unresolved without another dispatch.
Local retirement requires its existing authenticated receipt. Historical action
JSON omits the optional new field and keeps its prior meaning. An uninstall
reason without its matching disposition, or a fabricated no-registration
outcome, is rejected; uninstall does not manufacture cancellation or no-effect
provenance. Updated readers are required for new dispositions. Source
qualification does not establish deployed or installed uptake.

Completed Shared and user-reusable DCR registrations/material remain preserved.
System accounts cannot satisfy the extension requirement used by this callback
workflow. An initial combined fixture incorrectly attempted that publication and
received CrossScopeDenied. The final tests exercise the supported completed
Shared workflow and the existing actual all-tenant cleanup/System-preservation
workflow separately, keeping the production denial intact.

## Qualified source and checks

The source is `e3013519172504a7493e233f7dba5e1bdb7b0a1e` plus thirteen reviewed
runtime paths. Final preparation is
`validation/pr3-dcr-shared-preparation-r1729/source.json`, SHA-256
`ec32f97c4ec536760e4dfd5ede682aa3aeb51ec14766279113457ca326f7fe22`.
No dependency, migration, Tool or component-definition changes belong to this
packet. Existing removal/checkpoint migration acceptance retains its own receipt.

- Native Auth: 129 actual cases passed in four unit/integration programs. The
  actual programs and archives were verified. These unchanged Auth inputs are
  reused after the fixture corrections, not counted as new executions.
- Native architecture: 33 actual preceding passes are reused under unchanged
  inputs. Current native formatting and strict Auth/Extensions/Composition Clippy
  pass for all targets/features with warnings denied and zero diagnostics.
  Strict log SHA-256:
  `6630add5f84811a0ccee7edd1f6adac1488743dbb26c0b478978a4f6d6b2c693`.
  The existing panic scanner checks all nine complete changed production files,
  including new modules, without violations; dedicated test modules stay tests.
- Linux DCR: 70 distinct actual cases are qualified: 69 preceding passes are reused after exact production/dependency and unchanged helper/body comparison, and the corrected supported Shared-completed case passes in the final R1731 program. No overlapping batches are added as new executions.
- Provider-original regression: the actual R1712 program passes all five real
  lost-COMMIT-response cuts, original read/retry/reconciliation and later
  independent writers. The fixture authenticates two ordinary System-owned
  targets and their two joint encrypted owner-index records, then preserves
  complete ciphertext equality. It does not merely increase a row-count limit.
  Its exact body and production inputs remain unchanged for final reuse.
- System/tenant preservation: the existing actual all-tenant cleanup regression passes again in R1731, covering all owners and preservation of other material, including System accounts.
- Final Linux strict Auth/Extensions/Composition Clippy passes for all
  targets/features with warnings denied and zero warning/error diagnostics.
  Strict log SHA-256: `f4167a126a9c7a0df12597d4ef9269f6b596b7b31870613d56cc7bf5cd3ddebb`.

The DCR cases cover actual completed-account proof and retirement, user-reusable
and Shared preservation, unknown DELETE non-replay, suppressed-write rollback,
lost COMMIT-response readback, concurrent native writers, missing/forged receipts,
historical action shape and malformed/missing uninstall proof. The concurrency
fixture follows PostgreSQL's actual blocking ancestry: the second writer may
queue behind the first. Both writers must wait, both receive the same original
result, the revision increases once, and no issuer call occurs in preparation.

Linux program SHA-256: `b9ba6b1d96656c97d61db9342eca514144906abea31cce024eb515ca6084d051`. Actual executable, compressed
program and split-debug originals are retained and independently verified. Exact
closed compiler-cache retirement preserves necessary emitted artifacts/debug
evidence; it is not a global clean. Dedicated test PostgreSQL and owned child
processes end before temporary runtime resources are removed. Build outcome,
actual final notification receipt, RPC acceptance and Screen ending are checked
separately. Controlled provider responses do not prove live issuer behavior.

Independent receipts under the canonical target:
`validation/pr3-dcr-shared-native-r1730/accepted.json`,
`validation/pr3-dcr-shared-linux-r1731/accepted.json`, and the separately scoped
preceding actual-pass/source-reuse records. The complete published b30 CI outcome
is recorded separately and remains red.

## Connected work

This is an internal Auth lifecycle prerequisite. It does not wire the public
uninstall route or write `AuthOriginalsSettled`. General private Auth inventory,
callback/refresh destinations outside the eleven DCR registration slots, exact
public removal-intent transport and connected lifecycle/factory/CLI/retained Tool
wiring remain open. Exhausted account pages, a cleanup projection or local
artifact retirement alone does not settle unknown issuer effects or every
private original. Shared/UserReusable/System material stays protected.
