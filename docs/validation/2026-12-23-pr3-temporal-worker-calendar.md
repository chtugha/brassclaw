# Maintained calendar and original-worker compatibility: scoped native acceptance

Status: interpreter, legacy dump reader, utility worker and dependency checks
accepted locally on 2026-12-23. **The application-generation and PR merge gates
remain open.** See the [machine-readable receipt](2026-12-23-pr3-temporal-worker-calendar.json).

These runs used the reviewed, uncommitted migration tree above published context
`0a2db49b20d6888159d6066cca47a7d7e4103f8a`. Each retained source manifest and
execution receipt has its own checksum. They are not CI results for that commit.

## Observed behavior

The vendored interpreter now uses maintained `time` calendar/storage/arithmetic
and its narrow existing-wire adapters. Historical leap markers, persisted date
hash inputs and legacy string encodings remain explicit. Immutable expectations
come from the actual previous library/worker, with retained producer provenance;
the candidate never supplies its own expected output.

| Actual native programme | Selected result |
| --- | --- |
| MontyTypes | 4 passed, zero failed/ignored |
| Monty | 57 passed, zero failed/ignored |
| Existing allocator target, old calendar restoration case | 1 passed, zero failed/ignored |
| Existing utility target, immutable worker comparison | 1 passed, zero failed/ignored |

The library fixtures include 4,278 duration, 1,330,560 object-calendar, 5,356 clock,
six system-clock, 5,390 wire, 101,088 arithmetic and 211,596 formatter observations.
These are fixture observations within the selected tests, not additional test
programmes or a claim that every VM target ran.

The real reader loads the preserved old idle and suspended BC05 dumps, retains
calendar dictionary/set keys and accounting state, and continues the suspended
case without replaying its setup effect. Initial dump comparison normalizes only
CBOR map entry order, because restored lookup maps receive fresh hashers; scalar
encodings, map keys/values, array order and tags remain checked. Python dict
insertion order lives in the interpreter Dict entries vector (serialized field
`E`), whose array order is preserved by this comparison. Missing trusted
control attachment still latches the existing refusal. Four unchanged allocator
cases passed in the preceding r2503 run and were intentionally not repeated here.

Both the contained utility target and the actual rebuilt shipped `monty_worker`
preserve all 11 original requests / 3,657 observations, including typed values,
refusals and signed floating zero. The actual original worker is
`08cd5e8592d0068752777ba89c2713ef9c45b6010f5acdff7feed33f277c5196`;
the actual maintained worker is
`b29c026a49234fb1deb03b6de8c5d74a04f89b224be7732ffdf59f833b2c2682`.
Their identity remains distinct.

## Checks and limits

Affected vendor and contained control strict Clippy checks pass. The library/test
profile uses opt-level 1, debug info 1, assertions and overflow checks; the shipped
worker uses its recorded dev opt-level 0 profile. These are native macOS results.

The root and control all-feature, all-target reverse dependency graphs contain
no active Chrono consumer. Optional unused lock nodes and the intentionally
historical upstream comparison workspaces retain their original meaning. Root,
vendor and control formatting and whitespace checks pass. Actual cargo-deny
0.20.2 passes advisories, bans, licenses and sources without a new advisory
exception. Existing duplicate-dependency warnings are not presented as failures
or as a warning-free graph.

This does **not** establish restoration of a different application's Rust native
handlers, old-task/global-VM selection across an application replacement, fatal
recovery, effect reconciliation, installed uptake or green hosted CI. Existing
checksum refusals remain effective. The [connected dependency-health plan](../plans/subplan_step_b1_ci_dependency_health_of_bob1.md)
retains that separate upgrade/continuation prerequisite before Main publication.
