use std::sync::{Arc, Mutex};

use brassclaw_host_api::Timestamp;
use brassclaw_host_api::{ResourceEstimate, ResourceScope, ResourceUsage};
use brassclaw_resources::{
    BudgetPeriod, Clock, PeriodUnit, ResourceAccount, ResourceError, ResourceGovernor,
    ResourceLimits,
};

#[derive(Debug, Clone)]
pub(crate) struct CalendarTestClock(Arc<Mutex<Option<Timestamp>>>);

impl CalendarTestClock {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(Some(
            Timestamp::parse_rfc3339("2026-05-21T12:00:00Z").unwrap(),
        ))))
    }

    fn set(&self, value: Timestamp) {
        *self.0.lock().unwrap() = Some(value);
    }
}

impl Clock for CalendarTestClock {
    fn now(&self) -> Result<Timestamp, ResourceError> {
        self.0
            .lock()
            .unwrap()
            .ok_or_else(|| ResourceError::Storage {
                reason: "controlled unavailable clock observation".into(),
            })
    }
}

pub(crate) fn assert_calendar_failure_preserves_ledger(
    governor: &dyn ResourceGovernor,
    clock: &CalendarTestClock,
    scope: ResourceScope,
) {
    assert_failure_preserves_ledger(governor, clock, scope, false);
}

pub(crate) fn assert_clock_failure_preserves_ledger(
    governor: &dyn ResourceGovernor,
    clock: &CalendarTestClock,
    scope: ResourceScope,
) {
    assert_failure_preserves_ledger(governor, clock, scope, true);
}

fn assert_failure_preserves_ledger(
    governor: &dyn ResourceGovernor,
    clock: &CalendarTestClock,
    scope: ResourceScope,
    unavailable: bool,
) {
    let account = ResourceAccount::tenant(scope.tenant_id.clone());
    let period = BudgetPeriod::Calendar {
        tz: brassclaw_common::ValidTimezone::parse("UTC").unwrap(),
        unit: PeriodUnit::Month,
    };
    let limits = |cap| ResourceLimits {
        max_output_bytes: Some(cap),
        period: period.clone(),
        ..Default::default()
    };
    governor.set_limit(account.clone(), limits(10)).unwrap();
    let first = governor
        .reserve(
            scope.clone(),
            ResourceEstimate {
                output_bytes: Some(7),
                ..Default::default()
            },
        )
        .unwrap();
    governor
        .reconcile(
            first.id,
            ResourceUsage {
                output_bytes: 7,
                ..Default::default()
            },
        )
        .unwrap();
    let held = governor
        .reserve(
            scope.clone(),
            ResourceEstimate {
                output_bytes: Some(2),
                ..Default::default()
            },
        )
        .unwrap();
    let instant = clock.now().unwrap();
    let original = governor.account_snapshot(&account).unwrap().unwrap();
    if unavailable {
        *clock.0.lock().unwrap() = None;
    } else {
        clock.set("+262142-12-31T23:59:59.999999999Z".parse().unwrap());
    }

    assert!(matches!(
        governor.set_limit(account.clone(), limits(100)),
        Err(ResourceError::Storage { .. })
    ));
    assert!(matches!(
        governor.account_snapshot(&account),
        Err(ResourceError::Storage { .. })
    ));
    assert!(matches!(
        governor.reserve(scope.clone(), ResourceEstimate::default()),
        Err(ResourceError::Storage { .. })
    ));
    assert!(matches!(
        governor.reconcile(held.id, ResourceUsage::default()),
        Err(ResourceError::Storage { .. })
    ));
    assert!(matches!(
        governor.release(held.id),
        Err(ResourceError::Storage { .. })
    ));

    assert!(matches!(
        governor.reconcile_retained(held.id, ResourceUsage::default()),
        Some(Err(ResourceError::Storage { .. }))
    ));
    clock.set(instant);
    let retained = governor.account_snapshot(&account).unwrap().unwrap();
    assert_eq!(retained.account, original.account);
    assert_eq!(retained.limits, original.limits);
    assert_eq!(
        retained.ledger, original.ledger,
        "failed bounds must retain spent usage, holds and original anchors"
    );
    assert!(matches!(
        governor.reserve(
            scope,
            ResourceEstimate {
                output_bytes: Some(2),
                ..Default::default()
            }
        ),
        Err(ResourceError::LimitExceeded { .. })
    ));
    governor.release(held.id).unwrap();
    let after = governor.account_snapshot(&account).unwrap().unwrap();
    assert_eq!(after.ledger.spent.output_bytes, 7);
    assert_eq!(after.ledger.reserved.output_bytes, 0);
    assert_eq!(after.limits.unwrap().max_output_bytes, Some(10));
}
