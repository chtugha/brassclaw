## Summary

<!-- 2-5 bullet points: what changed and why -->

-

## Change Type

<!-- Check all that apply. Refactor-only PRs are for core team or maintainer-requested work. -->

- [ ] Bug fix
- [ ] New feature
- [ ] Refactor
- [ ] Documentation
- [ ] CI/Infrastructure
- [ ] Security
- [ ] Dependencies

## Linked Issue

<!-- Closes #N, Fixes #N, Related #N, or "None". New feature PRs must link an approved issue. -->

## Validation

<!-- State the changed claim, actual targets/features/backends, applicable reused
evidence and results. Prose-only work needs diff/link/consistency checks; embedded
content, behavior and security/lifecycle changes follow their owning acceptance.
Required CI/release gates remain in force. -->

- Validation performed and result:
- Reused evidence and why it still applies:
- Skipped/unavailable checks and remaining acceptance:
- Connected diff self-review completed:

<!-- No mutating review skill or external posting is required by this template. -->

## Security Impact

<!-- Does this change affect: permissions, network calls, secrets, file access, tool execution, sandbox policy? If yes, describe. If no, write "None". -->

## Reborn Trust-Boundary Checklist

<!-- Required for Reborn/security/runtime/DB changes. Write "N/A" with reason if not relevant. -->

- [ ] Public policy/evidence/trust-bearing types: who can construct them?
- [ ] Untrusted content enters prompts only through an envelope/escaping primitive.
- [ ] Hashes declare purpose; trust/binding/authenticity uses SHA-256/BLAKE3 or separate authenticity check.
- [ ] New/changed status, exit, policy, runtime, or error variants: downstream match sites audited. Command/output:
- [ ] Security/durability `serde(default)` fields fail closed or have migration tests.
- [ ] Queues/maps/buffers/counters have bounds and overflow-safe arithmetic.
- [ ] Driver/operator-visible errors have stable class semantics (`Transient`, `Permanent`, `Misconfigured`, `PolicyDenied` or equivalent).
- [ ] Sandbox/native/host names accurately describe trust boundary.

## Database Impact

<!-- Does this add/modify migrations, change schema, or affect PostgreSQL persistence? If yes, describe. If no, write "None". -->

## Blast Radius

<!-- What subsystems does this touch? What could break? -->

## Rollback Plan

<!-- How to revert if this causes problems? For Track C changes, this is mandatory. -->

## Review Follow-Through

<!-- Review conversations are author-owned. Summarize any known follow-up or areas where reviewer judgment is still needed. -->

---

**Review track**: <!-- A (docs/tests/chore) | B (feature/maintainer-requested refactor) | C (security/runtime/DB/CI) -->
