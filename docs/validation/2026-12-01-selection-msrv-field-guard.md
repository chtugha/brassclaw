# Retained selection field guard on Rust 1.96

Base `694dd4f33`, branch `codex/b1-catalogue-qualified-phase`.
Actual [Ubuntu CI failure](https://github.com/chtugha/brassclaw/actions/runs/46623828850/job/142560425396):
Rust 1.96 Clippy rejects `nonminimal_bool` in the shared Skills selection reader.
Its expression rejected keys outside the base fields, common optional fields
and the `/3`-only functional approvals field.

The guard now rejects the negation of that same positive union. De Morgan's law
preserves the accepted set and the short-circuit evaluation order of the same
side-effect-free checks. No parser field, format, quota, serialized byte, checksum,
approval requirement, dependency or lint policy changes. In particular `/1`
still cannot acquire `/3` functional pins, unknown fields still fail, and the
historical reserved `/2` path is not reinterpreted.

Screen `b1-selection-msrv-20261201-r35` ran the actual installed Rust 1.96.0
through the serialized native launcher, using the existing canonical target:

- `cargo +1.96.0 clippy --locked -p brassclaw_skills --all-targets -- -D warnings`:
  exit 0, 15.693 seconds.
- `cargo +1.96.0 test --locked -p brassclaw_skills --lib selection_contract_tests`:
  14 passed, 0 failed/ignored, 19.377 seconds including compilation. The existing
  cases cover original-byte/optional-field preservation, closed old/new fields,
  malformed references/edges, exact functional pins/exports, duplicate keys,
  captured limits and reserved historical profiles. No PostgreSQL case was
  selected or counted as passed.
- Formatting and whitespace checks passed.

Source/artifact identities, commands and complete logs are retained at
`target/validation/b1-selection-msrv-20261201-r35/`. The retained actual Skills
test binary SHA-256 is
`20b6f859aed9ea5be196257d77d43a6f3a819b39d4c92094f57460a9df5d3283`.
Source hashes agree before/after both commands. The final message was accepted
and actually received; the Screen socket directory was empty afterward.

This establishes the owning reader's MSRV lint and contracts, not a rerun of the
whole Engine/GitHub matrix. The previous Catalogue native/product evidence
retains its stated scope; no duplicate qualification or product build was run
for this logically equivalent predicate. The temporal dependency migration and
the separately observed macOS PostgreSQL-download failure remain open.
