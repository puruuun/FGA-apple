use std::time::Duration;

use crate::automata_error::{AutomataError, AutomataResult};
use crate::kotlin_math::round_to_int;

const NANOS_IN_MILLIS: u128 = 1_000_000;
const MAX_NANOS: u128 = 4_611_686_018_426_999_999;
const MAX_MILLIS: u128 = 4_611_686_018_427_387_903;

fn round_to_long(value: f64) -> i128 {
    if value >= 9_223_372_036_854_775_807.0 {
        return i128::from(i64::MAX);
    }
    if value <= -9_223_372_036_854_775_808.0 {
        return i128::from(i64::MIN);
    }
    let floor = value.floor();
    let rounded = if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    };
    rounded as i128
}

fn of_millis(millis: u128) -> Duration {
    if millis >= MAX_MILLIS {
        return Duration::MAX;
    }
    let nanos = millis * NANOS_IN_MILLIS;
    if nanos <= MAX_NANOS {
        Duration::from_nanos(nanos as u64)
    } else {
        Duration::from_millis(millis as u64)
    }
}

fn of_nanos_normalized(nanos: u128) -> Duration {
    if nanos <= MAX_NANOS {
        Duration::from_nanos(nanos as u64)
    } else {
        of_millis(nanos / NANOS_IN_MILLIS)
    }
}

fn non_negative(value: i128) -> AutomataResult<u128> {
    u128::try_from(value).map_err(|_| AutomataError::InvalidArgument("negative duration"))
}

pub fn times(duration: Duration, scale: f64) -> AutomataResult<Duration> {
    let int_scale = round_to_int(scale)?;
    let in_nanos = duration.as_nanos() <= MAX_NANOS;
    if f64::from(int_scale) == scale {
        if int_scale == 0 || duration.is_zero() {
            return Ok(Duration::ZERO);
        }
        let factor = non_negative(i128::from(int_scale))?;
        return Ok(if in_nanos {
            of_nanos_normalized(duration.as_nanos() * factor)
        } else {
            of_millis(duration.as_millis().saturating_mul(factor))
        });
    }
    if in_nanos {
        let value = duration.as_nanos() as f64 * scale;
        let nanos = non_negative(round_to_long(value))?;
        if nanos <= MAX_NANOS {
            return Ok(Duration::from_nanos(nanos as u64));
        }
        return Ok(of_millis(non_negative(round_to_long(value / 1e6))?));
    }
    let value = duration.as_millis() as f64 * scale;
    Ok(of_millis(non_negative(round_to_long(value))?))
}

pub fn to_delay_millis(duration: Duration) -> u64 {
    if duration.is_zero() {
        return 0;
    }
    let rounded_up = duration.saturating_add(Duration::from_nanos(999_999));
    u64::try_from(rounded_up.as_millis()).unwrap_or(u64::MAX)
}
