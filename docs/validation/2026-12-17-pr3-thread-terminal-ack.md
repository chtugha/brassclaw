# Await the original Run completion before the next test submission

The original e733 Engine job `154081731649` failed the current thread-visibility
case because a finalized assistant reply was visible before its Run reached the
terminal `completed` projection. The next submission received `deferred_busy`.
The fixture now uses the existing correlated `wait_v2_run_completed` SSE helper
before returning from `_publish`. It retains the actual reply, Run identities,
thread listing assertions and two distinct submissions; no sleep, retry or new
submission hides an unknown result. The deep-link case shares this helper; its
rendering logic is unchanged and its preceding successful CI evidence is reused.

The exact candidate passed the real protected HTTP regression
`TestV2ThreadVisibility::test_current_runs_do_not_create_extra_sidebar_threads`
on Linux: one executed case, zero failures/errors/skips, two completed distinct
Runs in one explicit Conversation and no synthetic sidebar Run threads.
It used the actual published e733 product from run `49986329997`, artifact
`17084334561`; the archive SHA-256 was
`d76750be4972dcf43c5eaa638adbd29e4d9782cbc3d36a6edfa8f787adcd3c27`
and executable SHA-256 was
`9522ff2cd74cb781b175d4b1075ec9756cb769b5da6216bcf79cdda31ed2706c`.

The independently verified receipt is
`pr3-thread-terminal-ack-r1616/accepted.json` under the canonical validation target.
Candidate SHA-256:
`a6edcf46054d9e1ff95a941272efc4f4f2bf9f74ce868d7f938741abee64ff73`.
The first attempt R1614 stopped before test/product startup on an overly strict
ZIP entry-order assertion. R1616 accepted exactly the same two expected members
independent of order and reused the same verified download. The dedicated product,
worker and PostgreSQL test processes ended; final notification receipt, acceptance
and Screen termination were checked separately. No existing service or database
was used or stopped.

This is scoped fixture acceptance against the published binary, not a new Rust
build, Chromium rendering run, live-model qualification, acceptance of unpublished
Auth changes or a green complete CI claim. The synthetic model/Prefix setup uses
the existing real operator API fixture unchanged.
