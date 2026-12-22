//! `style="name: value; ..."` declaration-list helpers.
//!
//! The composer used to rewrite only presentation *attributes*, but both dialects
//! we consume put scale-relevant lengths inside the inline `style="..."` attribute:
//! matplotlib writes `font-size`/`stroke-width` there (`style="... stroke-width: 0.8; ..."`)
//! and svglite writes `font-size` there (`style="font-size: 8.8px;"`). These helpers
//! read and rewrite a single numeric *length* declaration in place.
//!
//! The XML parser has already resolved the attribute's own quoting (a source
//! `style='...'` and `style="..."` both arrive here as the same inner string), so
//! only the declaration list itself is handled here.

/// Rewrite the value(s) of the property `prop` inside a CSS declaration list by
/// multiplying every numeric token by `factor`, keeping each token's unit suffix
/// verbatim (`10px` → `20px`, `8.8px` → `17.6px`, `0.8` → `1.6`, `4 2` → `8 4`).
///
/// Properties of the contract:
/// * declarations are separated by `;`, each is `name : value`;
/// * **only** the targeted declaration is touched — every other declaration, the
///   declaration order and all surrounding whitespace are preserved byte-for-byte;
/// * tokens whose leading number cannot be parsed (`none`, `middle`, `url(#grad)`)
///   are left as they are, so an unparseable value is never corrupted;
/// * returns `None` when the property is not declared, or when none of its tokens
///   yielded a parseable number (the input is then left completely unchanged).
///
/// The tokens that could not be rewritten that were deliberately left verbatim because
/// their value (or product with `factor`) is not finite. The transform path turns
/// each into warning W7; the normalization path records them the same way, so a
/// `style="stroke-width:inf"` speaks exactly like `stroke-width="inf"`.
pub(crate) fn scale_length_report(
    style: &str,
    prop: &str,
    factor: f32,
) -> (Option<String>, Vec<String>) {
    let mut kept = Vec::new();
    let scaled = scale_length_inner(style, prop, Some(factor), &mut kept, false);
    (scaled, kept)
}

/// Like [`scale_length_report`], but for `font-size` (round-data/R71): relative
/// units (`em`, `%`, …) are left verbatim because they are already relative to the
/// parent font size — multiplying `120%` by the panel factor would double-scale.
/// Absolute units (bare/`px`/`pt`/`pc`/`cm`/`mm`/`in`) are multiplied, keeping the
/// suffix verbatim (R72: `12pt` → `24pt` under factor 2).
pub(crate) fn scale_font_length_report(
    style: &str,
    prop: &str,
    factor: f32,
) -> (Option<String>, Vec<String>) {
    let mut kept = Vec::new();
    let scaled = scale_length_inner(style, prop, Some(factor), &mut kept, true);
    (scaled, kept)
}

/// Scan `font-size` declarations for non-finite tokens without rewriting any
/// value (R73 P2-1: a `position`/`none` definition body keeps its text
/// verbatim but must still record W7 for `font-size: nan` / `inf`).
pub(crate) fn scan_font_length_report(style: &str, prop: &str) -> Vec<String> {
    let mut kept = Vec::new();
    let _ = scale_length_inner(style, prop, None, &mut kept, true);
    kept
}

/// Text-related lengths accept the CSS absolute units we can multiply safely.
/// Other suffixes (`em`, `%`, `ex`, `rem`, …) are relative to an ancestor font
/// size and stay verbatim (see [`scale_token`] and `transform::text`).
pub(crate) fn is_absolute_font_unit(suffix: &str) -> bool {
    matches!(suffix, "" | "px" | "pt" | "pc" | "cm" | "mm" | "in")
}

fn scale_length_inner(
    style: &str,
    prop: &str,
    factor: Option<f32>,
    kept: &mut Vec<String>,
    absolute_only: bool,
) -> Option<String> {
    let mut out = String::with_capacity(style.len() + 8);
    let mut changed = false;
    let mut rest = style;

    loop {
        let (declaration, remainder) = match rest.split_once(';') {
            Some((declaration, remainder)) => (declaration, Some(remainder)),
            None => (rest, None),
        };
        match rewrite_declaration(declaration, prop, factor, kept, absolute_only) {
            Some(rewritten) => {
                out.push_str(&rewritten);
                changed = true;
            }
            None => out.push_str(declaration),
        }
        match remainder {
            Some(remainder) => {
                out.push(';');
                rest = remainder;
            }
            None => break,
        }
    }

    if changed {
        Some(out)
    } else {
        None
    }
}

/// Rewrite one `name: value` declaration when `name` (trimmed) equals `prop`.
///
/// Leading CSS comments are skipped when matching the property name and kept
/// verbatim in the rewritten declaration (`/* c */ font-size: 12px` →
/// `/* c */ font-size: 24px`); all other text around the value is preserved.
fn rewrite_declaration(
    declaration: &str,
    prop: &str,
    factor: Option<f32>,
    kept: &mut Vec<String>,
    absolute_only: bool,
) -> Option<String> {
    let (prefix, body) = split_leading_comments(declaration);
    let (name, value) = body.split_once(':')?;
    if name.trim() != prop {
        return None;
    }
    let value = scale_value(value, factor, kept, absolute_only)?;
    Some(format!("{prefix}{name}:{value}"))
}

/// Split leading whitespace and `/* ... */` comments from a declaration. An
/// unterminated comment is not a comment and stays in the body.
fn split_leading_comments(declaration: &str) -> (&str, &str) {
    let bytes = declaration.as_bytes();
    let mut i = 0;
    loop {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if declaration[i..].starts_with("/*") {
            if let Some(end) = declaration[i + 2..].find("*/") {
                i += 2 + end + 2;
                continue;
            }
        }
        break;
    }
    (&declaration[..i], &declaration[i..])
}

/// Scale every numeric token in a declaration value, preserving the separators
/// (whitespace / commas) verbatim.
fn scale_value(
    value: &str,
    factor: Option<f32>,
    kept: &mut Vec<String>,
    absolute_only: bool,
) -> Option<String> {
    let mut out = String::with_capacity(value.len() + 8);
    let mut changed = false;
    let mut rest = value;

    while !rest.is_empty() {
        let separator_len = rest
            .find(|ch: char| !(ch.is_whitespace() || ch == ','))
            .unwrap_or(rest.len());
        out.push_str(&rest[..separator_len]);
        rest = &rest[separator_len..];
        if rest.is_empty() {
            break;
        }

        let token_len = rest
            .find(|ch: char| ch.is_whitespace() || ch == ',')
            .unwrap_or(rest.len());
        let token = &rest[..token_len];
        match scale_token(token, factor, kept, absolute_only) {
            Some(scaled) => {
                out.push_str(&scaled);
                changed = true;
            }
            None => out.push_str(token),
        }
        rest = &rest[token_len..];
    }

    if changed {
        Some(out)
    } else {
        None
    }
}

/// Multiply the numeric prefix of a length token by `factor`, keeping whatever
/// follows (the unit, or a stray suffix) verbatim. Returns `None` for a token with
/// no parseable numeric prefix.
fn scale_token(
    token: &str,
    factor: Option<f32>,
    kept: &mut Vec<String>,
    absolute_only: bool,
) -> Option<String> {
    // Longest prefix (by character boundary) that parses as a number. `char_indices`
    // never yields `token.len()`, so the full-token case is handled separately.
    let (number_end, value) = match token.parse::<f32>() {
        Ok(value) => (token.len(), value),
        Err(_) => {
            let mut best = None;
            for (index, _) in token.char_indices() {
                if index == 0 {
                    continue;
                }
                if let Ok(value) = token[..index].parse::<f32>() {
                    best = Some((index, value));
                }
            }
            best?
        }
    };
    if !value.is_finite() {
        // A non-finite value is kept verbatim rather than rewritten to `inf`
        // (round-data/R60): the warning promises the original text, and `inf` is not
        // a legal SVG length. Report it so the style path speaks like the attribute
        // path (round-data/R61).
        kept.push(token.to_string());
        return None;
    }
    let suffix = &token[number_end..];
    if absolute_only && !is_absolute_font_unit(suffix) {
        // `em`/`%`/… are relative to the parent font size: leave the token alone.
        return None;
    }
    // `None` is the scan-only path (R73 P2-1): report non-finite tokens above,
    // but never rewrite a finite one.
    let factor = factor?;
    let scaled = value * factor;
    if !scaled.is_finite() {
        kept.push(token.to_string());
        return None;
    }
    Some(format!("{}{}", crate::format_number(scaled), suffix))
}

#[cfg(test)]
mod tests {
    use super::scale_length_report;

    fn scale_length(style: &str, prop: &str, factor: f32) -> Option<String> {
        scale_length_report(style, prop, factor).0
    }

    #[test]
    fn scales_a_single_px_length_keeping_the_unit() {
        assert_eq!(
            scale_length("font-size: 8.8px;", "font-size", 2.0).as_deref(),
            Some("font-size: 17.600px;")
        );
    }

    #[test]
    fn scales_a_unitless_length() {
        assert_eq!(
            scale_length("stroke-width: 0.8", "stroke-width", 3.0).as_deref(),
            Some("stroke-width: 2.400")
        );
    }

    #[test]
    fn keeps_other_declarations_and_order_untouched() {
        let style = "fill: none ; stroke: #b0b0b0; stroke-width: 0.8; stroke-linecap: square";
        assert_eq!(
            scale_length(style, "stroke-width", 2.0).as_deref(),
            Some("fill: none ; stroke: #b0b0b0; stroke-width: 1.600; stroke-linecap: square")
        );
    }

    #[test]
    fn scales_every_token_of_a_dasharray() {
        assert_eq!(
            scale_length("stroke-dasharray: 4, 2 1", "stroke-dasharray", 2.0).as_deref(),
            Some("stroke-dasharray: 8, 4 2")
        );
    }

    #[test]
    fn leaves_unparseable_values_alone() {
        assert_eq!(
            scale_length("stroke-dasharray: none", "stroke-dasharray", 2.0),
            None
        );
        assert_eq!(scale_length("fill: #ffffff", "fill", 4.0), None);
        assert_eq!(scale_length("font-size: 1.5em", "stroke-width", 2.0), None);
    }

    #[test]
    fn only_the_named_property_is_rewritten() {
        // `width` must not be confused with `stroke-width`.
        let style = "width: 5; stroke-width: 2";
        assert_eq!(
            scale_length(style, "stroke-width", 2.0).as_deref(),
            Some("width: 5; stroke-width: 4")
        );
    }

    #[test]
    fn a_missing_property_returns_none() {
        assert_eq!(scale_length("fill: none", "stroke-width", 2.0), None);
    }

    #[test]
    fn empty_style_is_inert() {
        assert_eq!(scale_length("", "font-size", 2.0), None);
    }
}
