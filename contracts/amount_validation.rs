// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AmountValidationError {
    NotPositive,
    Negative,
    BelowMinimum,
}

pub fn validate_positive(amount: i128) -> Result<(), AmountValidationError> {
    if amount <= 0 {
        Err(AmountValidationError::NotPositive)
    } else {
        Ok(())
    }
}

pub fn validate_minimum(amount: i128, minimum: i128) -> Result<(), AmountValidationError> {
    if minimum > 0 && amount < minimum {
        Err(AmountValidationError::BelowMinimum)
    } else {
        Ok(())
    }
}

pub fn validate_non_negative(amount: i128) -> Result<(), AmountValidationError> {
    if amount < 0 {
        Err(AmountValidationError::Negative)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_positive_and_non_negative_amounts() {
        assert_eq!(
            validate_positive(0),
            Err(AmountValidationError::NotPositive)
        );
        assert_eq!(
            validate_positive(-1),
            Err(AmountValidationError::NotPositive)
        );
        assert_eq!(validate_positive(1), Ok(()));
        assert_eq!(
            validate_non_negative(-1),
            Err(AmountValidationError::Negative)
        );
        assert_eq!(validate_non_negative(0), Ok(()));
        assert_eq!(validate_non_negative(1), Ok(()));
    }

    #[test]
    fn validates_existing_minimum_at_both_boundaries() {
        assert_eq!(validate_minimum(0, 0), Ok(()));
        assert_eq!(validate_minimum(1, 0), Ok(()));
        assert_eq!(
            validate_minimum(99, 100),
            Err(AmountValidationError::BelowMinimum)
        );
        assert_eq!(validate_minimum(100, 100), Ok(()));
        assert_eq!(validate_minimum(101, 100), Ok(()));
    }
}
