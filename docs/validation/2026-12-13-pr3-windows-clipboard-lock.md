# PR3 non-yanked Windows clipboard dependency

The lockfile updates `clipboard-win` from 5.4.1 to the non-yanked 5.4.3 patch.
Its dependency list and license remain unchanged. The actual workspace path is
`brassclaw_tui` -> `arboard 3.6.1` -> `clipboard-win`. No TUI source, shortcut,
approval affordance or clipboard feature default changes.

R1143 ran the precise offline update, verified that every other locked package
was unchanged, resolved/fetched the actual registry source with locked metadata,
and ran `cargo deny --workspace --all-features --locked --format json check`.
The yanked-package error is gone. That audit still exits one for the independent
Chrono `RUSTSEC-2026-0543` advisory; it is not a successful whole dependency gate.
`deny.toml` remains unchanged, with no advisory waiver or policy relaxation.
The actual update, metadata and audit outputs are retained under
`/Users/ollama/brassclaw-target/pr3-clipboard-lock-audit-r1143/`.

R1151 [run 49401322319](https://github.com/chtugha/brassclaw/actions/runs/49401322319)
builds the actual default-feature TUI library on hosted Windows, including its
real `arboard` and `clipboard-win` artifacts. A separate bounded test executable
links those exact artifacts and their actual Cargo-provided dependency/native
search paths. **Three tests pass, zero fail and zero are ignored**:

- Actual arboard text roundtrips for ordinary, Unicode and empty text.
- Actual arboard image roundtrip for a two-by-two RGBA image.
- Actual Windows clipboard refusal of an HTML fragment range beyond its stored
  payload, with error 13 and the prior output buffer unchanged; a subsequent
  valid HTML roundtrip still succeeds.

Only the ephemeral Windows runner's clipboard is touched and cleared. This
does not claim TUI key-event acceptance or access to the operator's desktop.

- Exact private qualification head: `62a5d33e03a20e58c4763ea9919f1ae3999b4850`.
- Clipboard artifact SHA-256: `3a7401d4cc76e57cc8f27bc9251740d93deef4c50c24e9a800ee39897be3cff3`.
- Arboard artifact SHA-256: `9fb10d44e88e64e862cca54c519a340ed2ea6ec8c466b5ee642b5350fe7ce87f`.
- TUI artifact SHA-256: `8421e7a29ee85b59dbd9a856b64c7da45aba328a6cb637ba7a7b8cfb2f960bbf`.
- Probe executable SHA-256: `21107ca4587e85614a5849dea35cadc3a9bbf91a4ac34727f4edf73b2c66cdbb`.

The changed external source was inspected: besides documentation/Clippy text,
the patch adjusts clipboard-open retry sleep and checks HTML fragment bounds
before extending the destination buffer. It no longer uses the unchecked
pointer copy for that range. The malformed-HTML probe exercises this actual
patched code, rather than a replacement parser.

Failed private attempts remain red. R1144 refused a Windows checkout whose
automatic CRLF conversion changed canonical file hashes, before compilation.
R1146 preserved exact checkout bytes and built the real TUI, but its standalone
probe omitted the transitive per-package artifact directories. R1147 corrected
those directories but omitted the native Windows import-library search path.
R1151 passes after consuming both kinds of paths from actual Cargo JSON output.
The patch version and product source stayed unchanged throughout these fixes.

Final source verification and diagnostic artifact retention pass. The local
monitor Screen exits zero, its final notification is accepted and actually
received, and its session ends in the recorded socket directory. The private
workflow/helper changes are qualification machinery and do not belong in the PR.
