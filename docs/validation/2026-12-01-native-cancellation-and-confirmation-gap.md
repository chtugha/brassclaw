# Scoped B1 native checkpoint and newly exposed confirmation gap

The r6 common build passed for the normal Monty worker and the Composition,
Engine and Skills library tests with production postgres/skills-db/db-store
features. Source manifest SHA-256:
`2f4d1db82ade75711a83a46196da45ad295c466edc2651fea235c0f3eff7987e`.
Worker SHA-256: `ca72e0d1612f6d77374c42015df0b391882923ccccecfa49cfa0d98af0bb716c`.
Composition test SHA-256: `e949eb69dd5ae995af1ee13c0a2576c5f21f04a271e4f76fa6a63d026bc6ad90`.

All eleven native original/cancellation/delivery/legacy-Q1/Source/behavior/human
review cases passed. In particular, real blocked native cancellation now settles
without replay and a different Work completes on the same global VM. The real
V207 upgrade, cold process, lost delivery ACK and read-only recovery cases pass.
Four outcome/legacy-profile shape cases pass as shape evidence only.
Local original logs/artifacts and exact command/case records remain under
`target/validation/b1-component-observation-build-20261130-r6/` and
`target/validation/b1-component-observation-accept-20261130-{native,shapes}-r6/`.

The large Source case is **not accepted**. It genuinely settled/delivered, then
original confirmation SQL consumed minutes and over twenty GiB of temporary
files. Read-only metadata identified its confirmation INSERT. At about five GiB
free the dedicated Source PG instance alone was stopped normally with pg_ctl
fast; no immediate stop, process kill or active-file deletion was used. Its failed
case therefore records a deliberate disk-safety interruption, not a spontaneous
new product exception or a native pass. Server exit and disappearance of its
own PID/temp files were confirmed; about thirty GiB became free again.
See local `b1-source-query-observation-20261201-r6.json` and
`b1-source-resource-stop-20261201-r6.json` for exact facts.

A separate dedicated PostgreSQL 16.4 SQL-only experiment preserved five old
formatting shapes exactly. Materializing rule fields and small message/ordinal
rows processed the large SQL fixture in 188.581 ms, reporting 13087 temporary
written blocks. This is formatting/cost evidence, not native execution, full Q1
or approval. That dedicated instance was stopped and removed after process exit.

The r6 all-target lint and independent Root continuation regression are still
pending. New source in subplan 14 must pass connected acceptance before any
complete capacity/confirmation package is claimed. No authored activation or
Bob plan is closed by this checkpoint.
