//! Read exact old idle/suspended states inside the real isolated allocator.
//! No current writer generates the fixtures and no Tool or task is replayed.
use minicbor::{Decoder, data::Type};
use monty::{Dump, ReplProgress, Session, SessionRef, dump};
use monty_types::{
    ExecutionControl, ExecutionControlAction, ExecutionControlError, MontyObject, PrintWriter,
};
use std::{sync::Arc, time::Duration};

// Serde reconstructs lookup maps with fresh hashers, so their entry order is
// not part of the dump contract. Preserve every scalar encoding, array order,
// tag and map entry while normalizing only map ordering in these trusted files.
fn ordered_value(decoder: &mut Decoder<'_>) -> Vec<u8> {
    let start = decoder.position();
    match decoder.datatype().unwrap() {
        Type::Map => {
            let count = decoder.map().unwrap().expect("definite fixture map");
            let mut output = decoder.input()[start..decoder.position()].to_vec();
            let mut entries = Vec::new();
            for _ in 0..count {
                entries.push((ordered_value(decoder), ordered_value(decoder)));
            }
            entries.sort_by(|left, right| left.0.cmp(&right.0));
            for (key, value) in entries {
                output.extend(key);
                output.extend(value);
            }
            output
        }
        Type::Array => {
            let count = decoder.array().unwrap().expect("definite fixture array");
            let mut output = decoder.input()[start..decoder.position()].to_vec();
            for _ in 0..count {
                output.extend(ordered_value(decoder));
            }
            output
        }
        Type::Tag => {
            decoder.tag().unwrap();
            let mut output = decoder.input()[start..decoder.position()].to_vec();
            output.extend(ordered_value(decoder));
            output
        }
        _ => {
            decoder.skip().unwrap();
            decoder.input()[start..decoder.position()].to_vec()
        }
    }
}

fn assert_original_encoding(actual: &[u8], original: &[u8]) {
    assert_eq!(&actual[..8], &original[..8]);
    let normalize = |bytes: &[u8]| {
        let mut decoder = Decoder::new(&bytes[8..]);
        let value = ordered_value(&mut decoder);
        assert_eq!(decoder.position(), bytes.len() - 8);
        value
    };
    assert_eq!(normalize(actual), normalize(original));
}

#[derive(Debug)]
struct ContinuationControl;
impl ExecutionControl for ContinuationControl {
    fn checkpoint(&self, _: Duration) -> Result<ExecutionControlAction, ExecutionControlError> {
        Ok(ExecutionControlAction::Continue)
    }
}

pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    monty_alloc::enable_vm_accounting()?;
    monty_alloc::set_worker_limits(64 * 1024 * 1024, 64 * 1024 * 1024)?;
    let _owned_allocations = monty_alloc::VmAllocationScope::enter()?;
    assert_eq!(monty::DUMP_VERSION, 0xBC05);
    let original = include_bytes!("../tests/fixtures/calendar-idle-original-bc05.cbor");
    let restored = Dump::load(original)?;
    assert_eq!(restored.script_name, "calendar-original.py");
    assert!(restored.type_check.is_none());
    let Session::Idle(mut repl) = restored.state else {
        panic!("retained idle state")
    };
    assert_original_encoding(
        dump("calendar-original.py", None, SessionRef::Idle(&repl))?.as_slice(),
        original.as_slice(),
    );
    let execution = repl.tracker().elapsed();
    let preparation = repl.tracker().preparation_elapsed().unwrap();
    repl.tracker_mut()
        .set_execution_control(Arc::new(ContinuationControl));
    assert_eq!(
        repl.feed_run("verify_calendar_state()", vec![], PrintWriter::Disabled)?,
        MontyObject::string("calendar-state-retained")
    );
    assert!(repl.tracker().elapsed() >= execution);
    assert!(repl.tracker().preparation_elapsed().unwrap() >= preparation);

    // Loading a dump creates no control authority. A missing attachment latches
    // the original accounting failure; attaching after that failure cannot clear it.
    let Session::Idle(mut unattached) = Dump::load(original)?.state else {
        unreachable!()
    };
    let failure = unattached
        .feed_run(
            "acknowledged_markers.append('must-not-run')",
            vec![],
            PrintWriter::Disabled,
        )
        .unwrap_err();
    assert!(failure.to_string().contains("AccountingUnavailable"));
    unattached
        .tracker_mut()
        .set_execution_control(Arc::new(ContinuationControl));
    let failure = unattached
        .feed_run("verify_calendar_state()", vec![], PrintWriter::Disabled)
        .unwrap_err();
    assert!(failure.to_string().contains("AccountingUnavailable"));

    let original = include_bytes!("../tests/fixtures/calendar-suspended-original-bc05.cbor");
    let restored = Dump::load(original)?;
    assert_eq!(restored.script_name, "calendar-original.py");
    let Session::Suspended(progress) = restored.state else {
        panic!("retained suspended state")
    };
    assert_original_encoding(
        dump(
            "calendar-original.py",
            None,
            SessionRef::Suspended(&progress),
        )?
        .as_slice(),
        original.as_slice(),
    );
    let ReplProgress::ControlYield(mut paused) = *progress else {
        panic!("exact control boundary")
    };
    let execution = paused.tracker().elapsed();
    let preparation = paused.tracker().preparation_elapsed().unwrap();
    paused
        .tracker_mut()
        .set_execution_control(Arc::new(ContinuationControl));
    let ReplProgress::Complete { mut repl, value } = paused
        .resume(PrintWriter::Disabled)
        .map_err(|failure| failure.error)?
    else {
        panic!("one exact continuation completes")
    };
    assert_eq!(value, MontyObject::string("calendar-state-retained"));
    assert!(repl.tracker().elapsed() >= execution);
    assert!(repl.tracker().preparation_elapsed().unwrap() >= preparation);
    assert_eq!(
        repl.feed_run("verify_calendar_state()", vec![], PrintWriter::Disabled)?,
        value
    );
    Ok(())
}
