//! HTML-to-plain-text conversion and entity decoding.

use std::sync::LazyLock;

use regex::Regex;

static BR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").expect("valid <br> regex"));
static P_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</p>").expect("valid </p> regex"));
static DIV_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)</div>").expect("valid </div> regex"));
static H_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)</h[1-6]>").expect("valid heading regex"));
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").expect("valid tag regex"));
static SPACE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[ \t]+").expect("valid space regex"));
static NEWLINE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\n\s*\n\s*\n+").expect("valid newline regex"));

/// Replaces every case-insensitive occurrence of `needle` in `haystack`.
///
/// This mirrors the global, case-insensitive `String#replace` calls in the
/// TypeScript implementation, including their sequential application.
fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    let lowered_haystack = haystack.to_ascii_lowercase();
    let lowered_needle = needle.to_ascii_lowercase();
    let mut result = String::with_capacity(haystack.len());
    let mut last_index = 0;

    for (index, _) in lowered_haystack.match_indices(&lowered_needle) {
        result.push_str(&haystack[last_index..index]);
        result.push_str(replacement);
        last_index = index + needle.len();
    }

    result.push_str(&haystack[last_index..]);
    result
}

/// Decodes common HTML entities into their plain-text equivalents.
///
/// Replacements are applied in the same order as the TypeScript library, so
/// nested entities such as `&amp;lt;` become `<`.
pub fn decode_html_entities(text: &str) -> String {
    let mut result = text.to_string();
    for (needle, replacement) in [
        ("&nbsp;", " "),
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&copy;", "\u{00a9}"),
        ("&reg;", "\u{00ae}"),
        ("&trade;", "\u{2122}"),
    ] {
        result = replace_case_insensitive(&result, needle, replacement);
    }
    result
}

/// Strips HTML tags and normalizes whitespace into readable plain text.
///
/// `<br>`, `</p>`, `</div>`, and headings become appropriate line breaks.
pub fn html_to_plain_text(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }

    let mut text = BR_RE.replace_all(html, "\n").into_owned();
    text = P_RE.replace_all(&text, "\n\n").into_owned();
    text = DIV_RE.replace_all(&text, "\n").into_owned();
    text = H_RE.replace_all(&text, "\n\n").into_owned();
    text = TAG_RE.replace_all(&text, "").into_owned();
    text = decode_html_entities(&text);
    text = SPACE_RE.replace_all(&text, " ").into_owned();
    text = NEWLINE_RE.replace_all(&text, "\n\n").into_owned();
    text.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_nested_entities_sequentially() {
        assert_eq!(decode_html_entities("&amp;lt;"), "<");
    }

    #[test]
    fn decodes_case_insensitively() {
        assert_eq!(decode_html_entities("&AMP; &Copy;"), "& \u{00a9}");
    }
}
