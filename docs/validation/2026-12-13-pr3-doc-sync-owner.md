# PR 3: configured Doc-sync ownership and shutdown

The current Doc-sync event/scope/drain change has passing native Apple and Linux
qualification (R1062/R1060). Catalogue private completion remains a separate open
gate. The initial focused Linux qualification is the failed R1034 packet on
`53d153e38a57bbb49ca7cf17bef0e9034179556a`.

Each WebUI composition previously created detached Doc-sync watchers with a new
cancellation token that no runtime retained. The PostgreSQL listener also chose
its endpoint from ambient environment or the default localhost port, independently
of the runtime's actual configured pool. Completed CI logs show those listeners
reconnecting to an unavailable endpoint. This is a concrete ownership/endpoint
bug; it is not yet established as the cause of the separate Monty shutdown error.

The candidate retains the actual `RebornStorageInput::Postgres` secret endpoint
beside its existing pool inside one runtime-owned Doc-sync owner. Repeated UI
composition reuses the same explicitly owned user/agent/project subscription set.
A changed scope or closed owner refuses startup. Ownerless infrastructure scopes
do not start user event producers. No environment/default database lookup or extra
pool is introduced. Existing `run doc-sync` Recipes and event coalescing remain.

Acknowledged runtime shutdown first closes Doc-sync producers and joins their
filesystem/listener tasks, then drains the existing Trigger poller and other
runtime owners. The listener also joins its dedicated connection task. Connect
and subscription startup observe cancellation; notification reconnection remains
read-only subscription work. A task join failure remains failed on repeated
shutdown. Dropping an abandoned owner only requests cancellation and does not
claim acknowledged settlement.

The native candidate test starts only its own bundled PostgreSQL instance. It
checks that two starts produce one actual dedicated idle listener, rejects a
foreign tenant, observes both real PostgreSQL and filesystem events in the
selected tenant, then checks actual listener disappearance, unchanged originals
and refusal to restart after acknowledged shutdown. R1034 also runs the existing
Sempai startup and authored Catalogue publication cases with their original
assertions and deadlines, followed by strict library Clippy.

R1034 compiles and strict library Clippy passes. Sempai startup (159.05 seconds)
and authored Catalogue activation (42.25 seconds) pass, but the new native event
case fails after 3.99 seconds: its actual PostgreSQL reader rejects the reserved
System creator ID used by the old producer. The packet is red. All process groups
and temporary PostgreSQL instances settle; final notification is accepted and
actually received, and the Screen socket ends. Artifact 16754992760 is retained
on GitHub, 234,508,844 bytes, GitHub ZIP digest
`e7977301adbed87da946ebb73f7f4a46def804c7d808d7d4202d9ff9d62ca194`.
Only small result/case members were fetched with HTTP ranges and CRC checked;
the whole ZIP was not downloaded or independently hashed locally.

The successor producer uses the existing runtime thread scope's explicit user,
agent and project, and the same ordinary Trigger creator-pairing hook before
persistence. It neither accepts the System sentinel at a public/DB reader nor
invents a new system actor. A refused pairing leaves no due record. The native
case retains all original listener/event/drain assertions and adds exact creator,
agent/project and ownerless-refusal checks. Existing event/coalescing cases and a
pairing-refusal case are included in the successor packet.

R1039 was rejected at workflow dispatch (HTTP 422) because the private workflow
contained a duplicate `if` key; no remote build started. R1040 removes that one
line, validates duplicate-free YAML mappings locally, and qualifies the exact
same candidate source on private head
`734faef67f691d9f50076fd4c1e8ac977e8551cb`.
The fresh default-profile R1040 Linux build passes all four Doc-sync units,
the actual dedicated listener/file event/creator-scope/drain case (4.66 seconds)
and Sempai startup (148.89 seconds). Strict library Clippy passes. The unchanged
authored Catalogue case fails after 41.49 seconds while waiting for the private
completion of the deliberately blocked Prefix build at
`catalogue_publication_tests.rs:390`; this is not a failure of the new Doc-sync
case, and the seven-case packet remains red. All process groups and private
PostgreSQL instances settle. The final notification is accepted and actually
received, and the Screen socket ends.

[Run 49298566131](https://github.com/chtugha/brassclaw/actions/runs/49298566131),
program SHA-256
`2507e2944a1c87f2ae56611b71f1e8c86147dc782f727e864cf82e1684cbe68e`,
actual companion worker SHA-256
`fe2b7880724d8294804d639b2d76fa6263155cc34604d1672f472e9c954e5aae`.
Artifact 16763045371 (235,115,891 bytes), GitHub ZIP digest
`a33462657513feff38340a2e00a1392795d8052d196982f89b96e40352487bf1`.
Only bounded result/case members are fetched and CRC checked; the complete
archive is not downloaded or independently hashed locally.
R1049 observes fixed metadata from that exact unchanged Catalogue caller on
its own private PostgreSQL instance; it neither changes policy nor the watchdog.
That independent diagnostic is described below.

The unchanged Sempai startup case separately passes on the exact retained R979
Apple test program and companion worker (R1029, one passed, none failed/ignored,
233.30 seconds). Its own PostgreSQL and process group settle; the completion
notification is accepted and actually received, and the Screen socket ends.
This diagnoses platform behavior; it is not acceptance of the candidate Rust.
R1029 case log SHA-256:
`7b93c2c4129b942d0225da77284ec54d63587e89a9acd10b799ec9b482b759e7`.

The fresh default-profile R1030 Linux build also passes the unchanged Sempai
case (one passed, none failed/ignored, 117.84 seconds), with production behavior
and deadlines unchanged. Its only source delta is the test-only payload-free
shutdown observer. All private PostgreSQL/process resources settle; final
notification is accepted and actually received, and the Screen socket ends.
This isolated pass does not establish a fix for the preceding full-suite failure.
Program SHA-256:
`508e54238ea9832cc4b24240fe2e12ba2e81856e4e89460461ab59425a395c0a`.
Artifact 16753479874 ZIP SHA-256:
`fcbf848fb39671c59ed08b805de3a244ffe21c919cb139f020a8d72f60a5b8b7`.
The 234-MB executable archive remains on GitHub; its full metadata and case result
are retained locally without another large download.

R1044 compiles the combined current native source and runs the four explicit
creator/coalescing/refusal units plus the real listener/event/drain case. Its
native fixture canonicalizes the temporary watched directory so macOS notify
paths and `/var` symlink paths identify the same directory. This fixture-only
change follows R1040's immutable Linux snapshot; production owner/creator source
is unchanged. Native results remain pending.

The current native R1044 compilation passes the four creator/coalescing/refusal
units. R1051 continues the exact program after the resource gate: the native
Doc-sync case fails its unchanged five-second event watchdog, while both queue
cases pass. Strict affected Skills/Composition Clippy pass, and an independent
actual formatter check passes. The later R1053 read-only observation identifies
one actual configured PostgreSQL listener and the `doc-sync::docus-change` row,
but no `doc-sync::file-change` row. Both failed callers' own PostgreSQL/process
resources settle; their final notifications are accepted and actually received,
and their Screen sockets end. This is native evidence of the missing event,
not a claim that the source is accepted on Apple.

Source inspection finds the file watcher installation inside its spawned future,
after the owner can acknowledge start. The next correction registers the actual
OS watcher on a canonical directory before returning its owned task handle;
registration failure propagates while the owner remains Idle. It adds no sleep,
new authority or larger event deadline. The fresh R1054 Linux and R1057 native
builds qualify this correction separately. Their results are pending.

R1049 reuses the exact R1040 caller/worker with read-only fixed metadata from its
own PostgreSQL instance; the unchanged full Catalogue case passes (51.00 seconds).
Metadata observes its private Prefix Work progressing through claimed/reserved,
started and settled with one terminal. All own processes settle. This passing
observation does not repair or explain the intermittent R1040 completion wait.


R1057 confirms the filesystem readiness correction on the actual native default
profile: all five selected Doc-sync cases pass, including the real listener,
filesystem event, creator scope and drain case (3.940 seconds). Strict library
Clippy and the actual formatter check pass. Source is unchanged during the run;
all private PostgreSQL/process resources settle. Final notification is accepted
and actually received, and the Screen socket ends. Its program SHA-256 is
`4ec520d95f56240c841dcd5bf3d6b340995c11d4bf0fe0f7bdf09382f04f3361`;
the lossless archive is recorded in
`/Users/ollama/brassclaw-target/pr3-native-before-scoped-r1061/archives.json`.

The subsequent source review finds a separate same-tenant ownership collision:
the two old fixed event ULIDs allow a second explicit creator to overwrite the
first creator's row through the actual PostgreSQL upsert. The correction derives
a stable, domain-separated event identity from tenant, user, agent, project and
event name. Failed identity construction refuses the event. The native regression
adds a second user through the actual writer and requires three separate records,
with the first two originals byte-for-byte unchanged. No historical row or pinned
artifact is rewritten by this change.

R1062 passes all five corrected Doc-sync cases, including that actual same-tenant
isolation/event/drain case (4.003 seconds). Strict library Clippy and formatting
pass. The complete six-case packet remains failed because its independent
Provider Admin fixture still had the stale alias-deactivation expectation.
That fixture is corrected separately and passes R1065; the R1062 packet is not
retroactively labelled green. All six cases' private resources settle; final
notification is accepted and actually received, and the Screen socket ends.
The Doc-sync program SHA-256 is
`eb418a1895a469b6d53d7ed5a7895b083efa71b095377d5730b4f7e905f2d401`.
Its lossless archive is recorded in
`/Users/ollama/brassclaw-target/pr3-native-before-provider-r1065/archives.json`.
The independent same-source Linux R1060 qualification also passes all five cases,
including actual event/creator isolation and acknowledged drain (3.084 seconds),
with strict affected library Clippy. All private process groups and PostgreSQL
instances settle. Final notification is accepted and actually received, and the
Screen socket ends. [Run 49314482873](https://github.com/chtugha/brassclaw/actions/runs/49314482873)
uses program SHA-256
`1c4fdb285c59b85b6e43411b7b0a6facc163ba42142c86c5ad926de094195fec`.
The seven implementation/test source hashes agree with native R1062. The
verified report is retained at
`target/validation/pr3-doc-sync-scoped-linux-r1060/verified-remote-result.json`.

R1054's larger Linux packet completes with six passing cases: four units, the
actual event/drain case and Sempai startup (158.028 seconds). The Catalogue
negative-Prefix case fails its unchanged ten-second completion watchdog at
`catalogue_publication_tests.rs:390`; its case took 42.990 seconds overall.
Strict library Clippy passes, and all seven cases' own PostgreSQL/process groups
settle. Final failure notification is accepted and actually received, and the
Screen socket ends. This result preserves the Catalogue failure as an independent
open gate; the Doc-sync changes do not claim to repair that completion wait.
[Run 49309503893](https://github.com/chtugha/brassclaw/actions/runs/49309503893)
retains program SHA-256
`8729531fd74f7b225cbe710a44a227a590a274460b6385c466baa3a49fb1dec1`.
R1066 observes that exact archived program and companion worker with fixed,
read-only metadata and monotonic sample times on its own PostgreSQL. It does not
change assertions, deadlines, Tool policy, original effects or production source.
