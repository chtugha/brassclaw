# Original review I/O stage observations

The existing test-only original-I/O observer now retains up to 64 fixed stage
names with elapsed milliseconds and a total marker count. It uses task-local
state and a nonblocking lock; it records no payload, SQL, source or credential.
Production builds contain no stage observations. Captured resource policies,
transaction deadlines, original identities and COMMIT handling are unchanged.

The full Apple library was compiled in Modal job
`47d2be62-1a93-43d4-9fb4-b18cf9dd5b59` and the full default-profile Linux
library in [49265303532](https://github.com/chtugha/brassclaw/actions/runs/49265303532).
The five affected native credential-cleanup cases passed on both platforms.
The two additional Linux queue/L01 cases failed. Queue observation stopped in
binding retention before author COMMIT; L01 authoring committed and its later
Source Work seal hit its separate deadline. These facts distinguish the two
remaining bottlenecks; they do not establish full CI acceptance.

Local strict production-library Clippy passed in R983. Exact scoped receipts,
source hashes and settlement are retained under `target/validation/` and the
remote job artifact. No original query was replayed to collect these timings.
