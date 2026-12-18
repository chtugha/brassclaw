# Screen heartbeat test synchronization

The original Intel installer job for PR #3 head
`7129534e025f1327705b6643f56effda56f0abfa` fails one of nineteen helper tests:
`test_real_screen_local_heartbeats_and_one_completion` observes two heartbeats
rather than the required three. The fixture slept for a fixed 0.6 seconds while
the actual helper polls every 0.1 seconds; CI scheduling does not guarantee three
persisted observations in that interval. The failure is retained, not rerun or
reclassified as success.

Only that test's build lifetime changes. A private release file keeps its real
build process alive until the parent observes three persisted local heartbeats.
The parent also checks that no chat message was sent before releasing the build.
Both waits are bounded; `finally` releases the child on assertion/start failure
so existing Screen cleanup can observe its end. All existing completion, exit,
notification, singleton-message and no-heartbeat-send assertions remain. The
other eighteen cases retain their existing fixture commands. Production scripts,
the 180-second normal heartbeat, job timeout and notification behavior do not
change.

## Actual validation

On Darwin ARM using the previously built pinned GNU Screen 5.0.3 executable, and
on the authorized Linux host using GNU Screen 4.09.01, a controlled Python-startup
fixture delays one actual private helper-loop sleep by 0.9 seconds. It changes no
production source and uses only each test's private fake daemon. On each host:

- The original fixed-sleep test actually fails its existing heartbeat assertion
  with zero observed heartbeats; its build still exits 0 and delivery succeeds.
- The corrected test actually passes with three observed heartbeats, and its
  build/notification/Screen end is confirmed.
- The complete existing suite then freshly passes all nineteen distinct names,
  with no skipped cases or changed assertions. These repeated focused cases are
  not additional distinct suite cases.

An earlier signal-injection experiment failed in the experiment driver before
reaching the intended assertion: stopping the Screen-controlled helper caused
it to end before resume. Its failed logs remain retained and supply no passing
validation. The corrected interpreter-delay experiment above uses no signals.

Independent post-run readback checks exact current source hashes, both delayed
original/corrected logs, all nineteen actual names on each host, the actual
original hosted failure and final notification/Screen completion. Evidence:
`/Users/ollama/brassclaw-target/validation/pr3-screen-heartbeat-accepted-r2050.json`.
The four production script hashes equal the preceding accepted Screen packet.
Corrected test SHA-256:
`05eecf6df5e03c1d0e77c8219c6fb300a5105e0c0d24bcb3502f7b47fc210f0c`.

Darwin full-suite log SHA-256:
`7f5826aca3291123462ed81b9d1de4d2bda583d89470dc3493ce273dfa911d97`.
Linux full-suite log SHA-256:
`f122fe92f5c918929a752faaf7515941f6744dcad1c4d60ed365ec14fd0fdb1e`.
Original hosted Intel log SHA-256:
`e65369b71f4d4197895cf8c6e728e8d35766052c96e9081ff904e5d68ecea103`.

Hosted Intel execution of the correction remains pending. The local Darwin ARM
result is not an Intel execution claim, and the published head's ongoing complete
CI retains its original results.
