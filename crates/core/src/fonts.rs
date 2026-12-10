//! The fonts the user picks in Configuration › Appearance: the interface
//! font, the code font (monospace text in the interface) and the terminal
//! font. `None` everywhere means "the app's default", so an untouched
//! setting renders exactly as before the choice existed.

use crate::fuzzy::{Needle, fuzzy_score};

/// A family name as stored or typed: trimmed, `None` when blank.
pub fn normalize(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// `choice` as the system spells it, when it is installed (names compare
/// case-insensitively); `None` when it isn't, so the default applies.
pub fn installed<'a>(choice: &str, installed: &'a [String]) -> Option<&'a str> {
    let choice = choice.trim();
    if choice.is_empty() {
        return None;
    }
    installed
        .iter()
        .find(|name| name.eq_ignore_ascii_case(choice))
        .map(String::as_str)
}

/// The default family from `candidates`, in order: the first one installed,
/// as the system spells it (compared like [`installed`]); the first
/// candidate when none is, so nothing changes where none can be found.
pub fn first_installed<'a>(candidates: &[&'a str], installed_names: &'a [String]) -> &'a str {
    candidates
        .iter()
        .find_map(|candidate| installed(candidate, installed_names))
        .or_else(|| candidates.first().copied())
        .unwrap_or_default()
}

/// Size limits of a font slot, in px at 100 % interface zoom.
pub const MIN_SIZE: f32 = 8.;
pub const MAX_SIZE: f32 = 32.;
/// Defaults that reproduce the sizes the app used before they were chosen.
pub const DEFAULT_INTERFACE_SIZE: f32 = 16.;
pub const DEFAULT_CODE_SIZE: f32 = 13.;
pub const DEFAULT_TERMINAL_SIZE: f32 = 13.;

/// A stored size: finite and within limits, rounded to a tenth of a px.
/// Anything else (NaN, zero, negative, out of range) is `None`: the default.
pub fn normalize_size(size: f64) -> Option<f32> {
    if !size.is_finite() || size < f64::from(MIN_SIZE) || size > f64::from(MAX_SIZE) {
        return None;
    }
    Some(((size * 10.).round() / 10.) as f32)
}

/// A size typed or stepped by the user: out-of-range values clamp, NaN is
/// `None` (the default).
pub fn clamp_size(size: f64) -> Option<f32> {
    if size.is_nan() {
        return None;
    }
    normalize_size(size.clamp(f64::from(MIN_SIZE), f64::from(MAX_SIZE)))
}

/// Line height limits of the code and terminal text, as a multiple of the
/// font size.
pub const MIN_LINE_HEIGHT: f32 = 1.;
pub const MAX_LINE_HEIGHT: f32 = 2.5;
/// The terminal's line height before it could be chosen. Code has no single
/// default: each surface (the editor, Markdown code blocks) keeps its own.
pub const DEFAULT_TERMINAL_LINE_HEIGHT: f32 = 1.3;

/// A stored line height: finite and within limits, rounded to a hundredth.
/// Anything else (NaN, zero, negative, out of range) is `None`: the default.
pub fn normalize_line_height(value: f64) -> Option<f32> {
    if !value.is_finite()
        || value < f64::from(MIN_LINE_HEIGHT)
        || value > f64::from(MAX_LINE_HEIGHT)
    {
        return None;
    }
    Some(((value * 100.).round() / 100.) as f32)
}

/// What a line height field's text means.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeightInput {
    Valid(f32),
    /// Blank: back to the default.
    Default,
    /// Still being typed: `1.`.
    Incomplete,
    /// Not a number, or out of range.
    Invalid,
}

/// Read a line height typed by the user: digits with an optional decimal
/// part, within [`MIN_LINE_HEIGHT`]..=[`MAX_LINE_HEIGHT`].
pub fn parse_line_height(text: &str) -> LineHeightInput {
    let text = text.trim();
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if text.is_empty() {
        return LineHeightInput::Default;
    }
    if let Some(whole) = text.strip_suffix('.') {
        return if !whole.is_empty() && digits(whole) {
            LineHeightInput::Incomplete
        } else {
            LineHeightInput::Invalid
        };
    }
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() || !digits(whole) || !digits(fraction) {
        return LineHeightInput::Invalid;
    }
    match text.parse::<f64>().ok().and_then(normalize_line_height) {
        Some(value) => LineHeightInput::Valid(value),
        None => LineHeightInput::Invalid,
    }
}

/// The families the picker lists for `query`, in order. Names are deduped
/// (case-insensitively), hidden ones (starting with `.`) dropped and the
/// rest sorted case-insensitively; a query keeps the fuzzy matches, best
/// first. With `mono_first`, monospace families (per `is_mono`, asked only
/// about the names left after the search) come before the others.
pub fn picker_rows(
    names: &[String],
    query: &str,
    mono_first: bool,
    is_mono: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut sorted: Vec<(String, &String)> = names
        .iter()
        .filter(|name| !name.starts_with('.'))
        .map(|name| (name.to_lowercase(), name))
        .collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    sorted.dedup_by(|a, b| a.0 == b.0);
    let needle = Needle::new(query.trim());
    let mut rows: Vec<(bool, usize, String, &String)> = sorted
        .into_iter()
        .filter_map(|(lower, name)| {
            let score = fuzzy_score(&needle.lower, name)?;
            Some((mono_first && !is_mono(name), score, lower, name))
        })
        .collect();
    rows.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    rows.into_iter().map(|(.., name)| name.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn stored_sizes_must_be_finite_and_in_range() {
        assert_eq!(normalize_size(14.), Some(14.));
        assert_eq!(normalize_size(13.04), Some(13.));
        assert_eq!(normalize_size(8.), Some(8.));
        assert_eq!(normalize_size(32.), Some(32.));
        for bad in [0., -3., 7.9, 32.1, f64::NAN, f64::INFINITY] {
            assert_eq!(normalize_size(bad), None, "{bad}");
        }
    }

    #[test]
    fn stored_line_heights_must_be_finite_and_in_range() {
        assert_eq!(normalize_line_height(1.5), Some(1.5));
        assert_eq!(normalize_line_height(1.234), Some(1.23));
        assert_eq!(normalize_line_height(1.), Some(MIN_LINE_HEIGHT));
        assert_eq!(normalize_line_height(2.5), Some(MAX_LINE_HEIGHT));
        for bad in [0., -1.5, 0.99, 2.51, f64::NAN, f64::INFINITY] {
            assert_eq!(normalize_line_height(bad), None, "{bad}");
        }
    }

    #[test]
    fn line_height_text_distinguishes_valid_default_intermediate_and_invalid() {
        assert_eq!(parse_line_height("1.5"), LineHeightInput::Valid(1.5));
        assert_eq!(parse_line_height(" 2 "), LineHeightInput::Valid(2.));
        assert_eq!(parse_line_height("1"), LineHeightInput::Valid(1.));
        assert_eq!(parse_line_height("2.5"), LineHeightInput::Valid(2.5));
        assert_eq!(parse_line_height("1.333"), LineHeightInput::Valid(1.33));
        for blank in ["", "   "] {
            assert_eq!(
                parse_line_height(blank),
                LineHeightInput::Default,
                "{blank:?}"
            );
        }
        assert_eq!(parse_line_height("1."), LineHeightInput::Incomplete);
        for bad in [
            "0", "0.9", "2.6", "3", "abc", "-1.5", "+1.5", ".5", "1.2.3", "NaN", "inf", "1.5x",
        ] {
            assert_eq!(parse_line_height(bad), LineHeightInput::Invalid, "{bad:?}");
        }
    }

    #[test]
    fn typed_sizes_clamp_but_nan_is_the_default() {
        assert_eq!(clamp_size(2.), Some(MIN_SIZE));
        assert_eq!(clamp_size(99.), Some(MAX_SIZE));
        assert_eq!(clamp_size(f64::INFINITY), Some(MAX_SIZE));
        assert_eq!(clamp_size(12.5), Some(12.5));
        assert_eq!(clamp_size(f64::NAN), None);
    }

    #[test]
    fn normalize_trims_and_drops_blank_names() {
        assert_eq!(normalize("  Fira Code "), Some("Fira Code".to_string()));
        assert_eq!(normalize("   "), None);
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn installed_matches_case_insensitively_with_the_system_spelling() {
        let list = names(&["JetBrainsMono Nerd Font", "Menlo"]);
        assert_eq!(
            installed("jetbrainsmono nerd font", &list),
            Some("JetBrainsMono Nerd Font")
        );
        assert_eq!(installed("Menlo", &list), Some("Menlo"));
    }

    const LINUX: &[&str] = &[
        "DejaVu Sans Mono",
        "Noto Sans Mono",
        "Adwaita Mono",
        "Liberation Mono",
    ];

    #[test]
    fn the_default_is_the_first_installed_candidate() {
        let list = names(&["Adwaita Mono", "Noto Sans"]);
        assert_eq!(first_installed(LINUX, &list), "Adwaita Mono");
        let list = names(&["Liberation Mono", "DejaVu Sans Mono"]);
        assert_eq!(first_installed(LINUX, &list), "DejaVu Sans Mono");
        // The candidates' order wins over the system list's order.
        let list = names(&["Liberation Mono", "Adwaita Mono", "Noto Sans Mono"]);
        assert_eq!(first_installed(LINUX, &list), "Noto Sans Mono");
    }

    #[test]
    fn the_default_uses_the_system_spelling() {
        let list = names(&["adwaita mono"]);
        assert_eq!(first_installed(LINUX, &list), "adwaita mono");
    }

    #[test]
    fn with_no_candidate_installed_the_default_is_the_first_one() {
        assert_eq!(
            first_installed(LINUX, &names(&["Noto Sans"])),
            "DejaVu Sans Mono"
        );
        assert_eq!(first_installed(LINUX, &[]), "DejaVu Sans Mono");
        assert_eq!(first_installed(&["Menlo"], &[]), "Menlo");
    }

    #[test]
    fn a_font_that_is_not_installed_falls_back_to_the_default() {
        let list = names(&["Menlo"]);
        assert_eq!(installed("Hack Nerd Font", &list), None);
        assert_eq!(installed("", &list), None);
    }

    fn is_mono(name: &str) -> bool {
        name.contains("Mono") || name == "Menlo"
    }

    #[test]
    fn picker_dedupes_drops_hidden_names_and_sorts_ignoring_case() {
        let list = names(&[
            ".SystemUIFont",
            "zapfino",
            "Menlo",
            "arial",
            "Arial",
            "Zapfino",
            ".Hidden",
        ]);
        assert_eq!(
            picker_rows(&list, "", false, is_mono),
            ["arial", "Menlo", "zapfino"]
        );
    }

    #[test]
    fn picker_searches_fuzzily_best_match_first() {
        let list = names(&["Source Code Pro", "Courier", "Cousine", "Code2000"]);
        assert_eq!(
            picker_rows(&list, "cod", false, is_mono),
            ["Code2000", "Source Code Pro"]
        );
        assert_eq!(picker_rows(&list, "  ", false, is_mono).len(), 4);
        assert!(picker_rows(&list, "zzz", false, is_mono).is_empty());
    }

    #[test]
    fn picker_lists_monospace_first_keeping_each_group_sorted() {
        let list = names(&["Arial", "Menlo", "Baskerville", "Fira Mono", "Courier"]);
        assert_eq!(
            picker_rows(&list, "", true, is_mono),
            ["Fira Mono", "Menlo", "Arial", "Baskerville", "Courier"]
        );
    }

    #[test]
    fn picker_only_asks_about_the_names_the_search_kept() {
        let list = names(&["Arial", "Menlo", "Fira Mono"]);
        let asked = std::cell::RefCell::new(Vec::new());
        let rows = picker_rows(&list, "fira", true, |n| {
            asked.borrow_mut().push(n.to_string());
            true
        });
        assert_eq!(rows, ["Fira Mono"]);
        assert_eq!(*asked.borrow(), ["Fira Mono"]);
        // Without `mono_first` nobody is asked.
        let rows = picker_rows(&list, "", false, |_| panic!("not needed"));
        assert_eq!(rows, ["Arial", "Fira Mono", "Menlo"]);
    }
}
