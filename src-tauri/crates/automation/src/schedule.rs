use crate::model::{Audience, LOOPS_MAX, ScheduleSpec, Source, Timing, check_name};
use angonan_core::{AppError, AppResult};
use chrono::{DateTime, Local, TimeZone};
use croner::Cron;
use std::str::FromStr;

/// A start later than this after its time counts as missed.
pub const GRACE_MS: f64 = 60_000.0;

pub fn validate(spec: &ScheduleSpec) -> AppResult<()> {
    check_name(&spec.name)?;
    if !(1..=LOOPS_MAX).contains(&spec.loops) {
        return Err(AppError::validation("loops", &format!("1..{LOOPS_MAX}")));
    }
    if matches!(spec.source, Source::Code { .. }) {
        return Err(AppError::validation("source", "macro or saved script"));
    }
    if matches!(&spec.audience, Audience::Devices { ids } if ids.is_empty()) {
        return Err(AppError::validation("audience", "empty"));
    }
    match &spec.timing {
        Timing::Once { at } if !at.is_finite() || *at <= 0.0 => Err(AppError::validation("at", "time")),
        Timing::Once { .. } => Ok(()),
        Timing::Cron { expression } => cron(expression).map(drop),
    }
}

fn cron(expression: &str) -> AppResult<Cron> {
    let bad = || AppError::validation("cron", "m h d m w");
    // Seconds would allow starting every second.
    if expression.split_whitespace().count() != 5 {
        return Err(bad());
    }
    Cron::from_str(expression).map_err(|_| bad())
}

/// Next start strictly after `now`, in milliseconds since 1970.
pub fn next(spec: &ScheduleSpec, now: f64, done: bool) -> Option<f64> {
    if !spec.enabled {
        return None;
    }
    match &spec.timing {
        // Due one-time schedules stay due until they were handled.
        Timing::Once { at } => (!done).then_some(*at),
        Timing::Cron { expression } => {
            let now: DateTime<Local> = Local.timestamp_millis_opt(now as i64).single()?;
            let next = cron(expression).ok()?.find_next_occurrence(&now, false).ok()?;
            Some(next.timestamp_millis() as f64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(timing: Timing) -> ScheduleSpec {
        ScheduleSpec {
            name: "n".into(),
            enabled: true,
            source: Source::Macro { id: 1 },
            audience: Audience::Group { id: 1 },
            timing,
            loops: 1,
        }
    }
    fn cron_spec(e: &str) -> ScheduleSpec {
        spec(Timing::Cron { expression: e.into() })
    }
    fn at(h: u32, m: u32) -> f64 {
        Local.with_ymd_and_hms(2026, 3, 2, h, m, 0).unwrap().timestamp_millis() as f64
    }

    #[test]
    fn cron_is_in_local_time_and_strictly_later() {
        assert_eq!(next(&cron_spec("30 9 * * *"), at(8, 0), false), Some(at(9, 30)));
        assert_eq!(next(&cron_spec("*/15 * * * *"), at(8, 15), false), Some(at(8, 30)));
        // 2 March 2026 is a Monday.
        assert_eq!(next(&cron_spec("0 10 * * 1"), at(8, 0), false), Some(at(10, 0)));
    }

    #[test]
    fn validates() {
        for bad in ["", "* * * *", "61 * * * *", "* * * * * *", "x"] {
            assert!(validate(&cron_spec(bad)).is_err(), "{bad}");
        }
        validate(&cron_spec("0 9 * * 1-5")).unwrap();
        let mut s = cron_spec("0 9 * * *");
        s.source = Source::Code { code: "x".into() };
        assert!(validate(&s).is_err());
        let mut s = cron_spec("0 9 * * *");
        s.audience = Audience::Devices { ids: vec![] };
        assert!(validate(&s).is_err());
        assert!(validate(&spec(Timing::Once { at: f64::NAN })).is_err());
    }

    #[test]
    fn one_time_runs_once_and_disabled_never() {
        let mut s = spec(Timing::Once { at: at(9, 0) });
        assert_eq!(next(&s, at(8, 0), false), Some(at(9, 0)));
        assert_eq!(next(&s, at(12, 0), false), Some(at(9, 0)));
        assert_eq!(next(&s, at(12, 0), true), None);
        s.enabled = false;
        assert_eq!(next(&s, at(8, 0), false), None);
    }
}
