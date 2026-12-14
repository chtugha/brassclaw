# PR 3: preserve descriptor-specific body refusals

The complete `4b0ab0964` CI reaches the real gateway Router regression and
returns 413 for a forbidden timeline body, but reports a generic zero-byte cap
instead of the descriptor's NoBody refusal. Composition now retains that
NoBody diagnostic through declared-length, buffered-read and defensive-length
rejections. Finite and acknowledged preparation bounds still report the actual
effective byte limit. Their response also preserves the existing route-limit
sentence, with the numeric cap; no body limit, auth or rate policy changes.

The existing NoBody regression now checks declared and undeclared lengths,
with and without bearer credentials. The existing oversized mutation regression
keeps its 413 and no-facade-call assertions and additionally checks the actual
16,384-byte cap in the response. All other gateway assertions remain.

Native R1091 passes NoBody but exposes the older finite-limit response mismatch:
47 pass, one fails, zero skips; strict integration Clippy and formatting pass.
The connected final correction is freshly built and exercised in R1094:
all 48 actual Router integration cases pass, zero skipped, with strict affected
integration Clippy and repository formatting. Source stays unchanged during the
batch. Actual gateway program SHA-256:
`cbf3266f4e22270bad04bfe9ad2d5a0f4578a188db64d936c4c014856f9315d7`.
Receipt: `target/validation/pr3-nobody-local-r1094/result.json`.

R1095 [Linux qualification](https://github.com/chtugha/brassclaw/actions/runs/49349484738)
passes all 48 actual gateway cases, zero skipped, and strict integration Clippy
on the exact candidate application sources retained at private head
`48360234ab2fcb81d5aa5e230a677ef588cf20b3`. Source and actual program stay
unchanged. Linux executable SHA-256:
`e7e884ad8b9efdd35bc2e389944c9d417f113751ea87615a0d0581b1d4f0d6a0`.
Receipt: `target/validation/pr3-nobody-linux-r1095/verified-remote-result.json`.
Screen completion is accepted, actually received and its socket ends. The earlier
superseded targeted R1092 is explicitly cancelled after the native run identifies
the second diagnostic mismatch; that cancellation is not a successful Linux
result. Neither private qualification workflow enters the PR.

The completed R1089 libtest compiler cache is freed only after its complete
accepted batch, process settlement, open-file checks and an exclusive cache lock;
the actual Source executable and worker stay unchanged. R1091's failed gateway
program is gzip-archived with restored SHA verification before replacement.
Before a later Prefix probe, two closed superseded normal-library/Clippy cache
sessions are removed after the same checks, preserving their newer completed
sessions, every actual program, worker and evidence. These resource actions do
not establish application acceptance.

These checks cover gateway transport and diagnostics. They do not establish
PostgreSQL task execution, OAuth completion or complete PR CI.
