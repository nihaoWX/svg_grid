//! Pure helpers shared by the CLI parsers (`parse.rs`, `doctor/args.rs`, `style.rs`).
//!
//! Split out of `parse.rs` in R70 so every file stays under the 20 KB gate. None
//! of these functions touches the environment, the file system or the clock.

use super::CliError;

/// Whether a token would be read as a flag rather than a value. A negative number
/// (`--vjust -0.25`) is a value, not a flag.
pub(super) fn is_flag_like(token: &str) -> bool {
    token.starts_with('-') && token.parse::<f64>().is_err()
}

pub(super) fn take_value<'a>(
    rest: &'a [String],
    index: usize,
    flag: &str,
) -> Result<&'a str, CliError> {
    match rest.get(index + 1) {
        Some(next) if !is_flag_like(next) => Ok(next.as_str()),
        _ => Err(CliError::usage(format!("missing value for {flag}"))),
    }
}

pub(super) fn parse_f32(flag: &str, value: &str) -> Result<f32, CliError> {
    let parsed: f32 = value
        .parse()
        .map_err(|_| CliError::usage(format!("{flag} must be a number, got {value:?}")))?;
    if !parsed.is_finite() {
        return Err(CliError::usage(format!(
            "{flag} must be a finite number, got {value:?}"
        )));
    }
    Ok(parsed)
}

pub(super) fn parse_f64(flag: &str, value: &str) -> Result<f64, CliError> {
    let parsed: f64 = value
        .parse()
        .map_err(|_| CliError::usage(format!("{flag} must be a number, got {value:?}")))?;
    if !parsed.is_finite() {
        return Err(CliError::usage(format!(
            "{flag} must be a finite number, got {value:?}"
        )));
    }
    Ok(parsed)
}

pub(super) fn positive_f32(flag: &str, value: f32) -> Result<f32, CliError> {
    if value <= 0.0 {
        return Err(CliError::usage(format!(
            "{flag} must be greater than zero, got {value}"
        )));
    }
    Ok(value)
}

pub(super) fn positive_f64(flag: &str, value: f64) -> Result<f64, CliError> {
    if value <= 0.0 {
        return Err(CliError::usage(format!(
            "{flag} must be greater than zero, got {value}"
        )));
    }
    Ok(value)
}

pub(super) fn non_negative(flag: &str, value: f32) -> Result<f32, CliError> {
    if value < 0.0 {
        return Err(CliError::usage(format!(
            "{flag} must not be negative, got {value}"
        )));
    }
    Ok(value)
}

/// `--nrow` / `--ncol`: a positive integer. Zero is rejected at parse time; the
/// layout would otherwise divide by it (a panic, `rc=101`).
pub(super) fn count(flag: &str, value: &str) -> Result<usize, CliError> {
    let parsed: usize = value.parse().map_err(|_| {
        CliError::usage(format!("{flag} must be a positive integer, got {value:?}"))
    })?;
    if parsed == 0 {
        return Err(CliError::usage(format!(
            "{flag} must be greater than zero, got {value:?}"
        )));
    }
    Ok(parsed)
}

pub(super) fn parse_f32_list(flag: &str, value: &str) -> Result<Vec<f32>, CliError> {
    let values: Result<Vec<f32>, CliError> = value
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| parse_f32(flag, part))
        .collect();
    let values = values?;
    if values.is_empty() {
        return Err(CliError::usage(format!(
            "{flag} must be a comma-separated list containing at least one number"
        )));
    }
    Ok(values)
}

/// Strict sibling of [`parse_f32_list`] for `--plot-margin` (R70b): every
/// comma-separated segment must be a number — an empty segment (leading,
/// trailing, doubled, or whitespace-only) is a usage error naming the flag and
/// the raw list instead of being silently dropped. The old callers keep the
/// lenient [`parse_f32_list`] unchanged.
pub(super) fn parse_f32_list_strict(flag: &str, value: &str) -> Result<Vec<f32>, CliError> {
    if value.trim().is_empty() {
        return Err(CliError::usage(format!(
            "{flag} must be a comma-separated list containing at least one number, got {value:?}"
        )));
    }
    if value.split(',').any(|part| part.trim().is_empty()) {
        return Err(CliError::usage(format!(
            "{flag} must not contain an empty value between commas, got {value:?}"
        )));
    }
    value
        .split(',')
        .map(str::trim)
        .map(|part| parse_f32(flag, part))
        .collect()
}
