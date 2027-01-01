/// Fixed-point decimal helpers for goal values. Values are stored as i64 in
/// minimal units (value * 10^scale); user-facing JSON carries decimal strings.

pub fn parse_decimal(raw: &str, scale: u32) -> Result<i64, String> {
    if scale > 6 {
        return Err("scale must be between 0 and 6".into());
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("value cannot be empty".into());
    }
    let (negative, digits) = match trimmed.as_bytes()[0] {
        b'-' => (true, &trimmed[1..]),
        b'+' => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    if digits.is_empty() {
        return Err(format!("invalid decimal value '{raw}'"));
    }
    let mut parts = digits.split(['.', ',']);
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next().unwrap_or("");
    if parts.next().is_some() {
        return Err(format!("invalid decimal value '{raw}'"));
    }
    if whole.is_empty() && fraction.is_empty() {
        return Err(format!("invalid decimal value '{raw}'"));
    }
    if !whole.bytes().all(|b| b.is_ascii_digit()) || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid decimal value '{raw}'"));
    }
    if fraction.len() > scale as usize {
        // Reject excess precision instead of silently rounding.
        if fraction[scale as usize..].bytes().any(|b| b != b'0') {
            return Err(format!(
                "value '{raw}' has more than {scale} fractional digit(s)"
            ));
        }
    }
    let fraction_part = if fraction.len() > scale as usize {
        &fraction[..scale as usize]
    } else {
        fraction
    };
    let mut normalized_fraction = fraction_part.to_string();
    while normalized_fraction.len() < scale as usize {
        normalized_fraction.push('0');
    }
    let combined = format!("{whole}{normalized_fraction}");
    let combined = combined.trim_start_matches('0');
    if combined.is_empty() {
        return Ok(0);
    }
    let signed = if negative { format!("-{combined}") } else { combined.to_owned() };
    signed.parse::<i64>().map_err(|_| format!("value '{raw}' is out of range"))
}

pub fn format_decimal(value: i64, scale: u32) -> String {
    let scale = scale.min(6) as usize;
    let negative = value < 0;
    let magnitude = value.unsigned_abs();
    let digits = magnitude.to_string();
    if scale == 0 {
        return if negative {
            format!("-{digits}")
        } else {
            digits
        };
    }
    let padded = if digits.len() <= scale {
        format!("{}{}", "0".repeat(scale + 1 - digits.len()), digits)
    } else {
        digits
    };
    let split = padded.len() - scale;
    let whole = &padded[..split];
    let fraction = &padded[split..];
    let sign = if negative { "-" } else { "" };
    format!("{sign}{whole}.{fraction}")
}

pub fn add_decimal(left: i64, right: i64) -> Result<i64, String> {
    left.checked_add(right)
        .ok_or_else(|| "decimal value overflow".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_exact_fixed_point_values() {
        assert_eq!(parse_decimal("35000.00", 2).unwrap(), 3_500_000);
        assert_eq!(format_decimal(3_500_000, 2), "35000.00");
        assert_eq!(parse_decimal("-1.5", 2).unwrap(), -150);
        assert_eq!(format_decimal(-150, 2), "-1.50");
        assert_eq!(parse_decimal("0", 0).unwrap(), 0);
        assert_eq!(format_decimal(0, 0), "0");
        assert_eq!(parse_decimal("999", 6).unwrap(), 999_000_000);
        assert!(parse_decimal("1.234", 2).is_err());
        assert!(parse_decimal("1e3", 2).is_err());
        assert!(parse_decimal("", 2).is_err());
        assert!(parse_decimal("99999999999999999999", 0).is_err());
    }

    #[test]
    fn accepts_trailing_zero_precision() {
        assert_eq!(parse_decimal("1.2300", 2).unwrap(), 123);
        assert_eq!(parse_decimal("85", 2).unwrap(), 8500);
        assert_eq!(parse_decimal("1,2300", 2).unwrap(), 123);
        assert_eq!(parse_decimal(&format_decimal(i64::MIN, 6), 6).unwrap(), i64::MIN);
        for invalid in ["1.2,3", "1,23,4", "1,234", "0e1", ","] {
            assert!(parse_decimal(invalid, 2).is_err());
        }
    }
}
