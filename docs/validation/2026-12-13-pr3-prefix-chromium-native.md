# PR #3: complete native Prefix and Chromium caller

The complete existing native case
`runtime::tests::authored_catalogue_tests::component_deployment_tests::native_component_deployment_preserves_recipes_and_pins_review_subjects`
passed on 2026-12-13, including both real Chromium checks:
`native-prefix-history-browser: passed` and
`native-prefix-design-view-browser: passed`.

## Exact source and artifacts

R826 reused the verified collected R818 native libtest and worker, Modal job
`4a65599e-f71a-4b31-b440-11f9e9d49485`, manifest
`6cb2d479d2042eca10dca4ba6c555e498d540bd4ad4fcb1f44e174c672afe55d`.
The libtest SHA-256 is
`a3851fe6747987f7a3e3632fe99f1c531665f9b8e37cb3ab5206505668859702`;
the worker SHA-256 is
`3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.
These are actual native aarch64-apple-darwin artifacts built with Rust 1.98.1,
not a successful cross-compilation being reported as native execution.

The capture retained baseline Git head `5bd6f70ad` plus its exact working-tree
inputs. R826 separately verified reviewed head `66812145e` and exact membership,
bytes and modes of every captured runtime/build/asset/test input before and after
execution. Only narrative validation receipts and the three unrelated local
Finder/operator files were excluded. The build's original Git head and receipts
were preserved; this is not a claim that the captured head changed.

## Native execution and limits

The actual existing Component/Prefix owner qualified its contained checking
functions and exercised retained selections, source jobs, model/Prefix pair
construction, offline token measurement and the original API/browser flows.
The declared release source job processed 328 sources in five native calls.
Both browser probes used real Chromium and actual product responses.

The six retained model/tokenizer files and pinned offline Hugging Face Python
oracle were verified before and after execution. R825 restored the required
`transformers==5.22.1`, `Jinja2==3.1.6`, `torch==2.15.0` environment; it downloaded
no model weights. The native caller still uses its explicitly controlled model
gateway. This proves neither live external-provider acceptance nor a full-v3
cutover, and does not add component qualification to ordinary installed startup.

R826 executed one selected test: one passed, zero failed, zero ignored, in
866.38 seconds. Native log SHA-256:
`d38bd11504b6a1779e773d2bb4bca06a32336ac6fdf4ca0d5232841a44365aaf`.
The dedicated PostgreSQL fixture and inherited worker process group were empty
after normal cleanup. The Screen helper exited, its final notification was
accepted and received, and its socket ended.

## Remaining qualification investigation

The earlier hosted failure on `5bd6f70ad` occurred before its browser stage:
`expected Python failure was not actual export invocation`. R826 passed without
reproducing that failure. It does not certify the separate proposed correction
for a Python exception following a control yield. That change requires its own
actual yielded-invocation regression, negative evidence checks and affected
caller acceptance. No scheduler limits, exception expectations or CI gates were
relaxed for this successful R826 invocation.

Local evidence: `target/validation/pr3-prefix-history-native-r826/result.json`
and `case-0.log`; the original failed hosted job remains
[151116237529](https://github.com/chtugha/brassclaw/actions/runs/49125444066/job/151116237529).
