# PR #3: actual invocation origin after a control yield

## Correction and evidence boundary

The checker previously accepted an expected native Python stop only when the
terminal actor command was `RecipeCommand::Start`. A genuine invocation can
yield and report that same exception on `ResumeControl`. The retained runner
now captures bounded source/input fingerprints, request/context identities and
the aliases-empty property from the actual acknowledged Start receipt, only
when behavioral observation is enabled. It retains no additional source/input
payload or caller-authored success flag.

The checker keeps the actual terminal command. A resumed Python stop requires
the actual Start origin in the same context, the exact selected invocation and
original typed inputs, its expected terminal exception, settlement and the
existing no-host-dispatch/resource checks. Missing/foreign origins, preload,
unrelated exceptions and worker death cannot qualify. This adds no retry,
fallback VM, replay, approval authority or resource-policy exemption.

Old immediate-Start observations preserve their existing shape and checks; the
new optional origin is serialized only for resumed failures. The unchanged
historical-shape case passed in R833/case0. This is backward read compatibility,
not a claim that older readers accept the new optional field.

The original hosted failure at job `151116237529` did not record its exact wire
operation. The new native case reproduces the actual yielded-stop boundary;
it does not retrospectively prove that earlier job failed on ResumeControl.

## Accepted checks

Local all-target strict Clippy for Engine and Composition with
`postgres,skills-db,test-support` passed on the corrected four-file source in
R840; log SHA-256
`fb536e30ea420ec02d387d65a98c876c45ccf903bfddbb1321bd4044d95382d9`.
The 33 unchanged architecture cases reuse R830. Targeted `rustfmt --check
--edition 2024` and `git diff --check` also pass. Local strict checks and the
immutable Modal build ran concurrently.

R842 collected a verified Apple Composition libtest/worker build:

- Job `1d717172-8eb3-4717-9fd5-668492fb66da`, manifest
  `88e7cd4048793d4e8ec38bf8e8beee2208f09bd22b122b510778886f44243051`.
- Libtest SHA-256
  `4a79ea1fe2476979e7823fc582272acbc9060ec69ef85f4b72025eefd05f4a3e`.
- Worker SHA-256
  `3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.

R844 executed three exact native selectors, each **one passed, zero failed or
ignored**, using dedicated PostgreSQL and that actual worker:

| Actual native case | Seconds | Log SHA-256 |
| --- | ---: | --- |
| `native_python_stop_after_control_yield_keeps_actual_start_origin` | 33.83 | `2ccfe07669bec18345c4505ad757a1b70933906e9c99731b5945d31fc9b745b0` |
| `native_structural_checker_worker_death_cannot_satisfy_expected_python_stop` | 85.42 | `a0c920be1c489dc66d3ec1e5a4b2fce9aab607bebe07e96fb13954325c423984` |
| `native_component_deployment_preserves_recipes_and_pins_review_subjects` | 872.35 | `e7742bb699168d27535c19a54385f868ddbf680207aa120b8e466d258699ef0c` |

The first case requires an actual ResumeControl failure and checks missing,
foreign and jointly forged input provenance, aliases, nil request, unrelated
exception and preload negatives. The complete Component/Prefix caller includes
both `native-prefix-history-browser: passed` and
`native-prefix-design-view-browser: passed`, 328 declared release sources and
five native calls. Its frozen offline HF oracle is R825; controlled gateway
responses are not live external-provider or full-v3 acceptance.

R842 captured head `861454305` plus the actual working-tree inputs; R844 records
reviewed head `5b49acf2c` separately and verifies exact runtime/test membership,
bytes, modes and artifact identities before/after execution. Only narrative
validation notes and the three unrelated operator/Finder files are excluded.
No invocation-group process, worker or postmaster remained after orderly cleanup.
The final message was accepted and received, and the Screen socket ended.
Results remain in `target/validation/pr3-yield-fixture-repair-native-r844/`.

R833's initial native fixture failed because its module-level import correctly
violated preload rules. The corrected fixture imports inside its export;
preload policy, yields, limits and failure checks are unchanged. The original
failed packet remains retained and is not reported as native acceptance.
The full-PR production panic guard for the reviewed staged tree is recorded
separately in `target/validation/pr3-yield-origin-panic-r848/` before publication.
