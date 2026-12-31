//! JSONC (JSON with comments, as in `tsconfig.json` and VS Code settings) to plain JSON.
//!
//! Rust has no JSON in std, and most JSON parsers reject comments. [`strip`] turns JSONC
//! into JSON that any parser, such as `serde_json`, accepts:
//!
//! ```
//! let json = doublestd::jsonc::strip(r#"{
//!     // Line comments
//!     "strict": true, /* block comments */
//!     "paths": ["src",], // and trailing commas
//! }"#).unwrap();
//! # assert!(!json.contains("//") && !json.contains("src\","));
//! // serde_json::from_str::<serde_json::Value>(&json)
//! ```
//!
//! Comments, trailing commas and a leading byte order mark become spaces, byte for byte,
//! so offsets in the output are offsets in the input: a JSON parser's error positions
//! point at the right place in the original text.

use std::fmt;

/// A block comment that is never closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnterminatedComment {
    line: usize,
    column: usize,
}

impl UnterminatedComment {
    /// The 1-based line where the comment starts.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }

    /// The 1-based column, in bytes, where the comment starts.
    #[must_use]
    pub fn column(&self) -> usize {
        self.column
    }
}

impl fmt::Display for UnterminatedComment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unterminated block comment at line {}, column {}",
            self.line, self.column
        )
    }
}

impl std::error::Error for UnterminatedComment {}

/// Converts JSONC to JSON: removes `//` and `/* */` comments, trailing commas before `]`
/// or `}`, and a leading byte order mark.
///
/// Everything else is left for the JSON parser to judge, so invalid JSON stays invalid.
/// A comma with no value before it, as in `[,]` or `[1,,]`, isn't a trailing comma and is
/// kept.
///
/// # Errors
///
/// [`UnterminatedComment`] if a `/*` is never closed. Without this check, the rest of the
/// document would silently disappear.
///
/// ```
/// use doublestd::jsonc::strip;
///
/// assert_eq!(strip("[1, 2,] // end").unwrap(), "[1, 2 ]       ");
/// assert_eq!(strip(r#""// not a comment""#).unwrap(), r#""// not a comment""#);
/// assert_eq!(strip("{} /* open").unwrap_err().line(), 1);
/// ```
#[allow(clippy::missing_panics_doc, reason = "the expect can't fail")]
pub fn strip(text: &str) -> Result<String, UnterminatedComment> {
    let mut out = text.as_bytes().to_vec();
    let mut i = 0;
    if text.starts_with('\u{feff}') {
        out[..3].fill(b' ');
        i = 3;
    }
    // A comma whose previous token is a value, so `]` or `}` right after it makes it trailing.
    let mut trailing_comma = None;
    let mut after_value = false;
    while i < out.len() {
        match out[i] {
            b'"' => {
                i = string_end(&out, i);
                after_value = true;
                trailing_comma = None;
                continue;
            }
            b'/' if out.get(i + 1) == Some(&b'/') => {
                let end = out[i..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(out.len(), |n| i + n);
                blank(&mut out[i..end]);
                i = end;
                continue;
            }
            b'/' if out.get(i + 1) == Some(&b'*') => {
                let Some(len) = out[i + 2..].windows(2).position(|w| w == b"*/") else {
                    return Err(position(text, i));
                };
                let end = i + 2 + len + 2;
                blank(&mut out[i..end]);
                i = end;
                continue;
            }
            b' ' | b'\t' | b'\n' | b'\r' => {}
            b',' => {
                trailing_comma = after_value.then_some(i);
                after_value = false;
            }
            b']' | b'}' => {
                if let Some(comma) = trailing_comma.take() {
                    out[comma] = b' ';
                }
                after_value = true;
            }
            b'[' | b'{' | b':' => {
                after_value = false;
                trailing_comma = None;
            }
            _ => {
                after_value = true;
                trailing_comma = None;
            }
        }
        i += 1;
    }
    // Only whole comments and ASCII bytes were replaced with ASCII spaces.
    Ok(String::from_utf8(out).expect("stripping keeps UTF-8 valid"))
}

/// The index just past the string starting at `start`, or the end of input if unterminated.
fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// Replaces a comment with spaces, keeping its line breaks so line numbers don't shift.
fn blank(comment: &mut [u8]) {
    for byte in comment {
        if *byte != b'\n' && *byte != b'\r' {
            *byte = b' ';
        }
    }
}

fn position(text: &str, offset: usize) -> UnterminatedComment {
    let before = &text[..offset];
    let line_start = before.rfind('\n').map_or(0, |n| n + 1);
    UnterminatedComment {
        line: before.matches('\n').count() + 1,
        column: offset - line_start + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn squash(text: &str) -> String {
        strip(text).unwrap().split_whitespace().collect()
    }

    #[test]
    fn removes_comments() {
        assert_eq!(
            squash("// head\n{\"a\": 1 /* inline */, // tail\n\"b\": 2}"),
            "{\"a\":1,\"b\":2}"
        );
        assert_eq!(squash("1 //"), "1");
        assert_eq!(squash("/**/1/***/"), "1");
    }

    #[test]
    fn removes_trailing_commas() {
        assert_eq!(squash("[1, 2,]"), "[1,2]");
        assert_eq!(
            squash("{\"a\": [1,], \"b\": {\"c\": 1,},}"),
            "{\"a\":[1],\"b\":{\"c\":1}}"
        );
        assert_eq!(squash("[1, // comment\n]"), "[1]");
        assert_eq!(squash("[\"x\" /* c */ , /* c */ ]"), "[\"x\"]");
    }

    #[test]
    fn keeps_commas_that_are_not_trailing() {
        assert_eq!(squash("[,]"), "[,]");
        assert_eq!(squash("[1,,]"), "[1,,]");
        assert_eq!(squash("{,}"), "{,}");
        assert_eq!(squash("{\"a\":,}"), "{\"a\":,}");
    }

    #[test]
    fn leaves_strings_alone() {
        let text = r#"{"url": "https://example.com/*x*/", "q": "say \"// hi\",]", "end": "\\"}"#;
        assert_eq!(strip(text).unwrap(), text);
    }

    #[test]
    fn keeps_offsets_and_line_numbers() {
        let text = "{\n  /* é\n  ü */ \"a\": 1, // ✓\n}";
        let out = strip(text).unwrap();
        assert_eq!(out.len(), text.len());
        assert_eq!(out.lines().count(), text.lines().count());
        assert_eq!(out.find("\"a\""), text.find("\"a\""));
    }

    #[test]
    fn replaces_a_leading_bom() {
        assert_eq!(strip("\u{feff}[1]").unwrap(), "   [1]");
        assert_eq!(strip("[\"\u{feff}\"]").unwrap(), "[\"\u{feff}\"]");
    }

    #[test]
    fn reports_unterminated_block_comments() {
        let error = strip("{\n  \"a\": 1 /* never closed\n}").unwrap_err();
        assert_eq!((error.line(), error.column()), (2, 10));
        assert!(strip("/*").is_err());
        assert!(strip("[1] /* */ /*/").is_err());
    }

    #[test]
    fn leaves_invalid_json_for_the_parser() {
        assert_eq!(strip("\"unterminated").unwrap(), "\"unterminated");
        assert_eq!(strip("[1 / 2]").unwrap(), "[1 / 2]");
        assert_eq!(strip("\"\\").unwrap(), "\"\\");
    }

    #[test]
    fn handles_trailing_comma_input_in_linear_time() {
        let text = "[1".to_owned() + &",[1".repeat(200_000) + &",]".repeat(200_000) + "]";
        let start = std::time::Instant::now();
        strip(&text).unwrap();
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
    }
}
