# Explicit Google test-module boundary

Source parent: `be6efcaec9c5b1031f0547c5fda0aca525c5fdb7`.

The [published Panic job](https://github.com/chtugha/brassclaw/actions/runs/49718930920/job/153157581335)
reports 27 helper `unwrap` calls in `pg_auth_oauth_installation_tests.rs`.
Its parent already includes that entire file only under `#[cfg(test)]`, but the
file-based scanner cannot infer an out-of-line parent's condition. Individual
test bodies are recognized; their shared fixture helpers need the file guard.

Add `#![cfg(test)]`, following the adjacent managed Manual fixture. Production
exclusion is unchanged: both the original and updated module require `test`.
Removing exactly this inner attribute and its blank line reproduces the
previously accepted file bytes. Every fixture, test, assertion and production
source remains unchanged. The scanner, production rules and suppressions are
unchanged.

The actual local check with the same base `86ee91b3`, head `be6efcaec` and
merge-base comparison reproduces all 27 findings before the edit and reports
zero afterward. The existing scanner's eleven self-tests pass, including
inner-test guards and production/literal controls. Rustfmt and whitespace
checks pass. The scanner intentionally reads current working files for paths
selected by that Git comparison; this is local corrected-source evidence, not
a successful hosted check for the unchanged published head.

No Cargo rerun is needed for a duplicate of the existing test-only condition.
The [Google acceptance](2026-12-16-pr3-installed-google-originals.md) retains its
actual prior program/log attribution with this exact applicability proof; no
new native execution or strict-lint execution is claimed here. The original
hosted attempt remains failed and is retained for complete matrix collection.
