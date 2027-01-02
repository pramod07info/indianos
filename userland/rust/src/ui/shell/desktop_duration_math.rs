//! Exact, session-local duration arithmetic. Both operands are entered
//! seconds, not timestamps; no clock, calendar, device or filesystem access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DurationOperation {
    Add,
    Subtract,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DurationError {
    Overflow,
    BelowZero,
}
impl DurationOperation {
    pub(super) fn checked(self, base: u32, offset: u32) -> Result<u32, DurationError> {
        match self {
            Self::Add => base.checked_add(offset).ok_or(DurationError::Overflow),
            Self::Subtract => base.checked_sub(offset).ok_or(DurationError::BelowZero),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_wide_reference_checks_every_edge_without_wrapping_or_clamping() {
        let values = [0, 1, 59, 60, 3599, 3600, 86399, 86400, 1 << 31, u32::MAX - 1, u32::MAX];
        for base in values {
            for offset in values {
                for op in [DurationOperation::Add, DurationOperation::Subtract] {
                    let expected = match op {
                        DurationOperation::Add => i64::from(base) + i64::from(offset),
                        DurationOperation::Subtract => i64::from(base) - i64::from(offset),
                    };
                    let expected = if expected < 0 {
                        Err(DurationError::BelowZero)
                    } else if expected > i64::from(u32::MAX) {
                        Err(DurationError::Overflow)
                    } else {
                        Ok(expected as u32)
                    };
                    assert_eq!(op.checked(base, offset), expected);
                }
            }
        }
    }
    #[test]
    fn equality_is_exact_zero_and_unsigned_boundary_is_representable() {
        assert_eq!(DurationOperation::Subtract.checked(u32::MAX,u32::MAX),Ok(0));
        assert_eq!(DurationOperation::Add.checked(u32::MAX-1,1),Ok(u32::MAX));
        assert_eq!(DurationOperation::Add.checked(u32::MAX,1),Err(DurationError::Overflow));
        assert_eq!(DurationOperation::Subtract.checked(0,1),Err(DurationError::BelowZero));
    }
}
