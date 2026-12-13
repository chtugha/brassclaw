# PR 3: label event admission and heavy integration compilation

## Label workflows

The previous label runs had `startup_failure` before any job existed. GitHub's
run page identified the public-repository default restriction on
`pull_request_target`; this was not a failing classifier script. See the
[GitHub event security policy](https://gh.io/securely-using-pull_request_target#default-policy-for-pull_request_target).
No repository policy, branch protection, credentials or required checks changed.

The two existing label workflows now admit direct `pull_request` jobs only for
same-repository heads. A trusted default-branch `workflow_run` of the read-only
Regression Test Check selects current open PRs by exact head SHA and repository
for fork handling. The selector has read permissions and consumes no checkout or
artifact. Write jobs check out trusted base scripts/configuration, with persisted
credentials disabled; the pinned labeler supports its explicit `pr-number` input.
The scope writer preserves existing label metadata and resolves a failed create
acknowledgement by readback, without repeating creation. Invalid metadata or an
API error fails closed. Jobs have separate source/PR concurrency and ten-minute
limits.

Fifteen local regressions execute the actual inline selector from both workflows
and the actual scope shell step. Controlled CLI responses cover pagination,
current/stale heads, fork isolation, malformed identifiers and label data, API
failure, optimized Python validation, existing metadata, and uncertain creation.
All fifteen passed. The ten existing classifier regressions also passed.
`actionlint` accepted all four changed workflows, and `git diff --check` passed.
The selector regression is wired into the existing Regression Test Check job.
Hosted execution remains required after publication; fork `workflow_run`
activation additionally requires the workflow on the default branch. The local
tests do not establish that default-branch uptake.

## Heavy integration job

Job 151098819209 on the previously published PR head exited 124 during the cold
root compilation, before a test executable started. The job now separates a
25-minute locked `--no-run` build from the existing 15-minute execution limit.
Both commands retain `--no-default-features --features postgres,libsql,integration`
and the same target selection. The enclosing job allows 45 minutes for compilation,
execution and setup; Ubuntu 24.04, cache policy, risk selection and matrix gates
are unchanged. Parsed workflow inspection verified the matching feature graph;
actionlint passed. The hosted compilation and actual integration execution must
still succeed; this change does not declare either green in advance.
