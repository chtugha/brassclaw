# Clock test module isolation

Hosted Code Style job `152815817876` on PR head
`3749e8a707b5b906246bcb6fca03ed8fb733ab65` reported 36 panic-style calls in
two newly extracted clock test modules. Both modules already have parent
`#[cfg(test)]` declarations. The file-local scanner does not follow those
out-of-file declarations and therefore treated their fixture helpers as
production code.

Add the same explicit `#![cfg(test)]` boundary inside each module. No test,
production behavior or checker rule is removed or exempted. The actual existing
scanner now passes the complete branch against `origin/main`; its 11 existing
self-tests and rustfmt checks also pass. The previously accepted clock behavior
is unchanged, so it was not rerun solely for these redundant configuration
attributes. On published head `7f0c4a6c4d9dbff8b65e57c07c5fb750e2619221`,
the actual [hosted panic gate](https://github.com/chtugha/brassclaw/actions/runs/49656522332/job/152943471906)
also passes. This establishes that checker result, not full Code Style or CI
success; cargo-deny still rejects Chrono separately.

The exact decoded failed log and its hash are retained in the existing
`pr3-ci-watch-r1259/closed-style-e2e-log-custody.json` evidence. The advisory
and E2E failures are separate and remain open.
