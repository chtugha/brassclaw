# Linux executable-start cancellation fixture

The original PR #3 job `153676964732` for `d1d19a50294e220b86f4fb571d46a51bd0e89cda` passed 22 library cases and failed `executable_start::tests::write_exclusion::cancellation_does_not_leave_a_detached_start`. Its final positive-control `Command::spawn` returned Linux `ExecutableFileBusy` after the test released its writer.

The control now uses the existing deadline-bounded `executable_start::start`. It still checks that cancellation produced no output and that the subsequent acknowledged child writes exactly one listing. The production starter is byte-identical before its test module.

Observed qualification: Native strict all-target/all-feature lint passed in r1429. The actual Linux library passed all 23 cases with four test threads in r1431. Its three real executable-write-exclusion cases additionally passed twenty rounds with three concurrent test threads, retaining the permanent-writer deadline and OS-error assertions. These are 60 repeated executions of three cases. Strict Linux all-target/all-feature lint passed in r1441 on the unchanged source. The interrupted r1437 lint and r1440 reserve preflight remain failed runs; neither caused any behavioral case to be repeated. The joined result independently verifies the actual programs, exact cases and process end. Workspace formatting and the relevant whitespace check also pass.

The complete original failed log and closed run metadata are retained under `pr3-ci-watch-r1406/monty-d1-archive.json`; scoped source, actual programs and result logs are retained under `pr3-monty-write-exclusion-followup-r1426`, `pr3-monty-write-exclusion-clippy-r1429` and `pr3-events-monty-remaining-linux-r1431` in the canonical validation directory.
