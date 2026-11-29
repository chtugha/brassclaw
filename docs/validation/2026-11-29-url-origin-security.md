# URL origin security — scoped local acceptance, 2026-11-29

The B1 CI dependency-health subplan's URL repair is accepted locally. Chrono/
Chrono-TZ migration, hosted CI, ordinary Bob completion and production deployment
remain open. No advisory or warning is suppressed.

## Changed boundary

The thirteen first-party URL requirements require `2.5.9` or a compatible
successor. The three selected lockfiles update only URL and the patched release's
required `form_urlencoded 1.2.3`. The registry checksums are respectively
`f00cd2407bb42c0ef17be88d4cf020f5cceffd121665bac9b8b9493a369b3b1a`
and `afa489199eaffb1211795df1c6236ce1ad0d41a6fa45250add73e3b02420f06e`.
The actual downloaded source was inspected. This addresses
[RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592.html);
it does not address the separate temporal advisories.

The existing DCR owner rejects blob-wrapped discovery resources/endpoints before
origin comparison. Real HTTP(S) endpoint origin equality, HTTPS discovery and
the caller's existing TLS/loopback policies remain distinct checks. No provider,
queue, workflow, approval route or URL-length cap is added.

## Exact build and checks

Input basis: local Main `2714d426d` plus the pending URL/Changelog diff; Rust
`1.98.1`, native Apple Silicon, canonical target directory, test profile,
Composition `postgres,skills-db`. The ordinary local launcher serialized Cargo
under its existing lock. The actual worker and Composition library-test artifact
were built once. The source manifest contains 10,003 entries, not a truncated
enumeration. Its SHA-256 is
`d3cf38137ab310f018291c600d99a6f9760f995e9aa48d11f8dba162952cf1c0`.

Retained artifacts under `target/validation/b1-url-build-20261129-r1/`:

| Artifact | SHA-256 |
| --- | --- |
| Companion `monty_worker` | `7dc77d4d0739bf56c7fcf9960482f6b88a6b5af9cd3a250d3af9701560de5d7a` |
| Composition library-test program | `92aba341aed713263ae49edaf06e9c831235154da46f2bb003557e9744060f89` |

All six `oauth_dcr_protocol::tests::` cases ran individually, each 1 passed,
0 failed, 0 ignored, in the retained program. This covers resource-path
preservation, secret-redacted Debug, resource/issuer relationship, endpoint-origin
binding, callback rules and the new blob-wrapper regression. The latter directly
executes `Url::origin` on the upstream 10,000-prefix reproducer, exercises both
production helpers in both argument positions, and preserves legitimate HTTPS
discovery and HTTP loopback origins while rejecting port/scheme mismatches.
No live issuer or database execution is claimed by these pure protocol cases.

Affected strict Clippy completed successfully with no warnings:

```text
cargo clippy --locked -p brassclaw_reborn -p brassclaw_reborn_composition
  -p brassclaw_pg --features
  brassclaw_reborn_composition/postgres,brassclaw_reborn_composition/skills-db
  --all-targets -- -D warnings
```

The retained exact commands, actual runners, logs and results are in the build,
`b1-url-native-20261129-url-r1/` and `b1-url-strict-20261129-r1/` validation
directories. `accepted.json` was written only after checking the results,
retained executable hashes, unchanged captured sources and the **new actual**
compiler depfiles (worker 582, Composition 1,073 dependencies). The reused build
runner's initial compiler-input check refers to baseline paths; the final
acceptance separately checks the newly named Composition artifact's depfile.
Do not confuse a baseline check with this final actual-artifact check.

All owned Screen sessions ended; successful final notifications were actually
received, accepted by the shared daemon and confirmed against the recorded
socket directory. No session is left running for this package.

## Update audit and operational cleanup

The initial Cargo update completed but the audit stopped on additional dependency
edge changes. Its failed audit remains in `b1-url-dependency-update-20261129/`.
The continuation retained exactly the URL dependency closure, checked it against
registry metadata and preserved every unrelated package entry. Locked offline
metadata succeeds for the application, contained-control and upstream-upgrade
manifests; their full standalone test suites were not rerun for this claim.

Before Clippy, the actual disk check exceeded the local usage threshold. Only
two audited old Composition incremental directories were removed under the
canonical Cargo lock, after the build ended. The second was confirmed unchanged
since before this URL build. Artifacts, current caches, source, lock files and
validation evidence were retained. Actual free space rose from 19,456,000,000
to 29,040,640,000 bytes. Per-entry inventories and results remain under
`b1-url-old-incremental-cleanup-20261129{,-r2}/`.

This receipt and the unembedded dependency-subplan status were updated after
acceptance. The compiled Changelog was already part of the accepted build inputs.
