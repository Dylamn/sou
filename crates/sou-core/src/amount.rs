use std::cmp::Ordering;
use std::fmt::{Display, Formatter};
use std::num::IntErrorKind;
use std::str::FromStr;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum AmountError {
    /// Value being parsed is not a valid numeric value.
    InvalidFormat,
    /// Value being parsed is negative.
    Negative,
    /// Integer is too large to store.
    TooLarge,
    /// More than two decimal digits (no rounding is done).
    TooManyDecimals,
    /// Amount is zero (0, 0.00, 00,0…); an Amount must be positive.
    Zero,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Amount(i64);

impl Amount {
    /// Get the number of cents of the `Amount`.
    pub fn cents(&self) -> i64 {
        self.0
    }

    /// Creates an `Amount` instance using cents.
    pub fn from_cents(value: i64) -> Result<Amount, AmountError> {
        match value.cmp(&0i64) {
            Ordering::Less => Err(AmountError::Negative),
            Ordering::Equal => Err(AmountError::Zero),
            Ordering::Greater => Ok(Amount(value)),
        }
    }
}

impl FromStr for Amount {
    type Err = AmountError;

    fn from_str(input_str: &str) -> Result<Self, Self::Err> {
        let input_str = input_str.trim();

        // Remember a single leading minus, but validate the rest first so that
        // malformed input like "-abc" is reported as such, not as `Negative`.
        let (is_negative, unsigned_str) = match input_str.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, input_str),
        };

        let formatted_str = unsigned_str.replacen(',', ".", 1);

        let (whole, decimals) = formatted_str
            .split_once('.')
            .unwrap_or((&formatted_str, "0"));

        if !is_ascii_numeric(whole) || !is_ascii_numeric(decimals) {
            return Err(AmountError::InvalidFormat);
        }

        if is_negative {
            return Err(AmountError::Negative);
        }

        let whole = parse_number(whole)?;
        let decimals = parse_decimals(decimals)?;

        let total = whole
            .checked_mul(100)
            .ok_or(AmountError::TooLarge)?
            .checked_add(decimals)
            .ok_or(AmountError::TooLarge)?;

        Amount::from_cents(total)
    }
}

impl Display for Amount {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let whole = self.cents() / 100;
        let decimals = self.cents() % 100;

        write!(f, "{}.{:02} €", whole, decimals)
    }
}

/// Returns `true` if every character of `input` is an ASCII digit (`0`-`9`).
///
/// Signs, whitespace, separators and non-ASCII digits are all rejected.
/// An empty string returns `false`, so a missing whole or fractional part
/// (as in `"12."` or `".50"`) is rejected without any extra check.
fn is_ascii_numeric(input: &str) -> bool {
    !input.is_empty() && input.as_bytes().iter().all(u8::is_ascii_digit)
}

/// Parses the fractional part of an amount (the digits after the separator)
/// into cents.
///
/// A single digit means tenths of a euro, so `"5"` gives `50`. Two digits
/// are read as cents, so `"05"` gives `5`.
///
/// # Errors
///
/// - [`AmountError::InvalidFormat`] if `input_str` is empty or not numeric.
/// - [`AmountError::TooManyDecimals`] if `input_str` has more than two digits.
fn parse_decimals(input_str: &str) -> Result<i64, AmountError> {
    let input_str = match input_str.len() {
        0 => Err(AmountError::InvalidFormat),
        1 => Ok(input_str.to_string() + "0"), // .5 becomes .50
        2 => Ok(input_str.to_string()),
        _ => Err(AmountError::TooManyDecimals),
    }?;

    parse_number(input_str.as_str())
}

/// Parses `input_str` as an `i64` and turns parse failures into [`AmountError`]s.
///
/// This relies on [`str::parse`], which also accepts a leading `+` or `-`.
/// Callers that only want plain digits should check with [`is_ascii_numeric`] first.
///
/// # Errors
///
/// - [`AmountError::TooLarge`] if the value does not fit in an `i64`.
/// - [`AmountError::InvalidFormat`] for any other parse failure, such as an
///   empty string or non-digit characters.
fn parse_number(input_str: &str) -> Result<i64, AmountError> {
    input_str.parse::<i64>().map_err(|err| {
        if err.kind() == &IntErrorKind::PosOverflow {
            AmountError::TooLarge
        } else {
            AmountError::InvalidFormat
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_holds_the_expected_value() {
        assert_eq!(Amount::from_cents(100).unwrap().cents(), 100);
    }

    mod from_str {
        use super::*;

        #[test]
        fn whole_number_is_plain_euro() {
            assert_eq!(Amount::from_str("100").unwrap(), Amount(10_000));
            assert_eq!(Amount::from_str("42").unwrap(), Amount(4200));
        }

        #[test]
        fn a_leading_zero_in_decimals_is_kept() {
            assert_eq!(Amount::from_str("1.09").unwrap(), Amount(109));
            assert_eq!(Amount::from_str("15.05").unwrap(), Amount(1505));
        }

        #[test]
        fn comma_as_a_decimal_separator() {
            assert_eq!(Amount::from_str("10,01").unwrap(), Amount(1001));
            assert_eq!(Amount::from_str("20,00").unwrap(), Amount(2000));
        }

        #[test]
        fn one_decimal_digit_is_tenths_of_an_euro() {
            assert_eq!(Amount::from_str("12.5").unwrap(), Amount(1250));
            assert_eq!(Amount::from_str("0.5").unwrap(), Amount(50));
        }

        #[test]
        fn two_decimal_digits_are_cents() {
            assert_eq!(Amount::from_str("12.50").unwrap(), Amount(1250));
            assert_eq!(Amount::from_str("99.99").unwrap(), Amount(9999));
        }

        #[test]
        fn more_than_two_decimal_digits_is_rejected() {
            assert_eq!(
                Amount::from_str("12.505").unwrap_err(),
                AmountError::TooManyDecimals
            );
            assert_eq!(
                Amount::from_str("9.000").unwrap_err(),
                AmountError::TooManyDecimals
            );
            assert_eq!(
                Amount::from_str("1.1234").unwrap_err(),
                AmountError::TooManyDecimals
            );
        }

        #[test]
        fn zero_value_is_rejected() {
            assert_eq!(Amount::from_str("0").unwrap_err(), AmountError::Zero);
        }

        #[test]
        fn zero_with_decimals_is_rejected() {
            for input in ["0.00", "0.0", "0,00"] {
                assert_eq!(
                    Amount::from_str(input).unwrap_err(),
                    AmountError::Zero,
                    "input: {input:?}"
                );
            }
        }

        #[test]
        fn zero_with_leading_zeros_is_rejected() {
            for input in ["00", "000", "00.00", "000.0", "00,0", " 00 "] {
                assert_eq!(
                    Amount::from_str(input).unwrap_err(),
                    AmountError::Zero,
                    "input: {input:?}"
                );
            }
        }

        #[test]
        fn one_cent_is_the_smallest_amount() {
            assert_eq!(Amount::from_str("0.01").unwrap(), Amount(1));
            assert_eq!(Amount::from_str("0,05").unwrap(), Amount(5));
        }

        #[test]
        fn negative_value_is_rejected() {
            for input in ["-0", "-10", "-1.50"] {
                assert_eq!(
                    Amount::from_str(input).unwrap_err(),
                    AmountError::Negative,
                    "input: {input:?}"
                );
            }
        }

        #[test]
        fn negative_value_with_decimals_is_rejected() {
            for input in ["-1.50", "-0.50", "-0,01", "-0.00"] {
                assert_eq!(
                    Amount::from_str(input).unwrap_err(),
                    AmountError::Negative,
                    "input: {input:?}"
                );
            }
        }

        #[test]
        fn explicit_plus_sign_is_rejected() {
            assert_eq!(
                Amount::from_str("+5").unwrap_err(),
                AmountError::InvalidFormat
            );
        }

        #[test]
        fn malformed_input_is_rejected() {
            for input in [
                "", "abc", "12.", ".50", "1.2.3", "12,5.0", "12.5,0", "-", ".",
            ] {
                assert_eq!(
                    Amount::from_str(input).unwrap_err(),
                    AmountError::InvalidFormat,
                    "input: {input:?}"
                );
            }
        }

        #[test]
        fn malformed_input_with_a_leading_minus_is_rejected_as_invalid_format() {
            for input in ["-abc", "--1", "-1.2.3", "-12.", "-.50", "-+1", "- 1"] {
                assert_eq!(
                    Amount::from_str(input).unwrap_err(),
                    AmountError::InvalidFormat,
                    "input: {input:?}"
                );
            }
        }

        #[test]
        fn thousands_separators_and_currency_symbols_are_rejected() {
            for input in ["1 000", "1,000.50", "1.000,50", "12 €", "€12", "12€"] {
                assert_eq!(
                    Amount::from_str(input).unwrap_err(),
                    AmountError::InvalidFormat,
                    "input: {input:?}"
                );
            }
        }

        #[test]
        fn surrounding_whitespace_is_trimmed() {
            assert_eq!(Amount::from_str(" 12.50 ").unwrap(), Amount(1250));
            assert_eq!(Amount::from_str("\t7\n").unwrap(), Amount(700));
        }

        #[test]
        fn value_too_large_for_the_cents_is_rejected_without_panicking() {
            for input in [
                "92233720368547758.08", // one cent above i64::MAX
                "92233720368547759",    // whole euros whose cents overflow
                "99999999999999999999999",
            ] {
                assert_eq!(
                    Amount::from_str(input).unwrap_err(),
                    AmountError::TooLarge,
                    "input: {input:?}"
                );
            }
        }

        #[test]
        fn largest_representable_amount_is_accepted() {
            assert_eq!(
                Amount::from_str("92233720368547758.07").unwrap(),
                Amount(i64::MAX)
            );
        }
    }

    mod from_cents {
        use super::*;

        #[test]
        fn positive_cents_are_accepted() {
            assert_eq!(Amount::from_cents(1).unwrap(), Amount(1));
            assert_eq!(Amount::from_cents(i64::MAX).unwrap(), Amount(i64::MAX));
        }

        #[test]
        fn zero_cents_is_rejected() {
            assert_eq!(Amount::from_cents(0).unwrap_err(), AmountError::Zero);
        }

        #[test]
        fn negative_cents_are_rejected() {
            for cents in [-1, -1250, i64::MIN] {
                assert_eq!(
                    Amount::from_cents(cents).unwrap_err(),
                    AmountError::Negative,
                    "cents: {cents}"
                );
            }
        }
    }

    mod display {
        use super::*;

        #[test]
        fn amount_is_displayed_in_euros_with_two_decimals() {
            for (cents, expected) in [
                (1250, "12.50 €"),
                (1200, "12.00 €"),
                (5, "0.05 €"),
                (1, "0.01 €"),
                (99, "0.99 €"),
                (100_000, "1000.00 €"),
            ] {
                assert_eq!(
                    Amount::from_cents(cents).unwrap().to_string(),
                    expected,
                    "cents: {cents}"
                );
            }
        }

        #[test]
        fn largest_amount_is_displayed_without_overflow() {
            assert_eq!(
                Amount::from_cents(i64::MAX).unwrap().to_string(),
                "92233720368547758.07 €"
            );
        }

        #[test]
        fn displayed_amount_parses_back_once_the_symbol_is_removed() {
            let amount = Amount::from_cents(123_456).unwrap();
            let text = amount.to_string();
            let without_symbol = text.trim_end_matches(" €");
            assert_eq!(Amount::from_str(without_symbol).unwrap(), amount);
        }
    }
}
