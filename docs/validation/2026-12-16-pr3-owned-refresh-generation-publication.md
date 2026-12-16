# Extension-owned refresh publication generation fence — 2026-12-16

A refresh result could pass the account snapshot comparison after its encrypted input had been replaced under the same refresh handle. The PostgreSQL Auth owner now checks the recorded source scope/handle and authenticated generation while holding the existing SecretStore writer lock through the account/receipt commit.

The returned issuer outcome is recorded before publication. A changed or missing source refuses publication and keeps that original outcome for reconciliation; it never creates another issuer dispatch. An explicitly changed account still follows the existing Superseded path. This change applies to ExtensionOwned accounts and does not add installation lineage, issuer revocation, complete public uninstall or broader host-instance refresh support.

## Validation

- Native macOS R1413: strict Secrets and Composition all-target/all-feature Clippy succeeds for the corrected fixture source.
- Linux R1415: six distinct actual PostgreSQL cases pass, zero failed/ignored, followed by strict Secrets and Composition all-target/all-feature Clippy. The actual all-feature library discovers 1,612 cases. Program SHA-256: `9ae287cc79e7f93255af4d91637b25a0508f68a318500d78fd73a49ff40de857`; profile retains opt-level 1, debug information 1, debug/overflow checks and unwind tables. The complete executable archive and original raw logs are independently verified.
- Architecture R1411: all 33 actual source-boundary cases pass using unchanged, hash-verified programs. The later fixture requester correction changes only the already test-gated module; production/API inputs remain identical.
- The final source epoch contains 10,359 captured entries. Complete source maps, actual program/profile, raw results, original failed runs and owned-process cleanup remain retained. All qualification is development evidence; no installed requalification or component activation is claimed.

The six real PostgreSQL cases cover changed input with a durably retained Returned outcome, replacement with identical plaintext as a different encrypted generation, existing Superseded reconciliation after revocation, an actual concurrent secret writer blocked until publication commit, original single-dispatch/restart custody, failed account publication reconciliation, unknown/stale results and reauthorization after an unknown cleanup acknowledgement. Each selected case passes once without failures or ignored cases; observations inside a case are not added into a separate test total.

R1410 compiled successfully and discovered 1,612 library cases, but its first selected case failed because the new fixture omitted the extension requester from an account lookup. The corrected fixture supplies that context; production refusal is preserved. R1414 stopped at resource preflight before Cargo or a new fixture started. Its completed preceding fixture resources were removed only after confirming process/postmaster exit. The successful successor retains these failed results rather than rewriting them.
