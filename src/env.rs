//! `.env` files, which `std::env` can't read.
//!
//! [`parse`] and [`read`] return the variables as a map. [`load`] also sets them in the
//! process environment, like Node.js's `process.loadEnvFile`: variables that are already set
//! keep their value.
//!
//! The format is the one `dotenv` reads:
//!
//! ```text
//! # A comment
//! PORT=8080
//! export HOST = example.com      # `export ` prefix, spaces around `=`, trailing comment
//! GREETING="hello\nworld"        # double quotes expand \n, \r, \t, \" and \\
//! RAW='no $expansion or \n here' # single quotes and backticks are literal
//! KEY="-----BEGIN KEY-----
//! spans lines
//! -----END KEY-----"
//! ```
//!
//! Unlike `dotenv`, a line it can't read is an error with its line number, not skipped.
//! There's no `${VAR}` expansion.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::Path;

/// The variables of a `.env` file. When a key appears twice, the last value wins.
pub type EnvVars = BTreeMap<String, String>;

/// A line of a `.env` file that isn't valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    line: usize,
    message: &'static str,
}

impl ParseError {
    /// The 1-based line the problem is on. For an unterminated quote, the line it opens on.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Why [`read`] or [`load`] failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The file couldn't be read. `ErrorKind::NotFound` if it doesn't exist.
    Io(io::Error),
    /// The file isn't a valid `.env` file.
    Parse(ParseError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(error) => write!(f, "failed to read the .env file: {error}"),
            Error::Parse(error) => write!(f, "invalid .env file: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(error) => Some(error),
            Error::Parse(error) => Some(error),
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

impl From<ParseError> for Error {
    fn from(error: ParseError) -> Self {
        Error::Parse(error)
    }
}

/// Parses the text of a `.env` file.
///
/// # Errors
///
/// A [`ParseError`] for the first line without `=`, with an invalid key (keys are ASCII
/// letters, digits, `_`, `.` and `-`), with an unterminated quote, with text after a
/// closing quote, or with a NUL character, which no environment variable can hold.
///
/// ```
/// let vars = doublestd::env::parse("PORT=8080\n# comment\nNAME='my app'\n").unwrap();
/// assert_eq!(vars["PORT"], "8080");
/// assert_eq!(vars["NAME"], "my app");
///
/// let error = doublestd::env::parse("PORT=8080\nnot a variable\n").unwrap_err();
/// assert_eq!(error.line(), 2);
/// ```
pub fn parse(text: &str) -> Result<EnvVars, ParseError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = text.lines().collect();
    let mut vars = EnvVars::new();
    let mut index = 0;
    while index < lines.len() {
        let number = index + 1;
        let error = |message| ParseError {
            line: number,
            message,
        };
        let line = lines[index].trim();
        index += 1;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line
            .strip_prefix("export")
            .filter(|rest| rest.starts_with([' ', '\t']))
            .map_or(line, str::trim_start);
        let (key, rest) = line.split_once('=').ok_or(error("expected KEY=VALUE"))?;
        let key = key.trim_end();
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        {
            return Err(error("invalid key"));
        }
        let rest = rest.trim_start();
        let value = match rest.chars().next() {
            Some(quote @ ('"' | '\'' | '`')) => {
                let mut raw = String::from(&rest[1..]);
                let end = loop {
                    if let Some(end) = closing_quote(&raw, quote) {
                        break end;
                    }
                    let next = lines.get(index).ok_or(error("unterminated quoted value"))?;
                    raw.push('\n');
                    raw.push_str(next);
                    index += 1;
                };
                let after = raw[end + 1..].trim_start();
                if !(after.is_empty() || after.starts_with('#')) {
                    return Err(error("unexpected text after the closing quote"));
                }
                raw.truncate(end);
                if quote == '"' { unescape(&raw) } else { raw }
            }
            _ => rest
                .split('#')
                .next()
                .unwrap_or_default()
                .trim_end()
                .to_owned(),
        };
        if value.contains('\0') {
            return Err(error("NUL character in value"));
        }
        vars.insert(key.to_owned(), value);
    }
    Ok(vars)
}

/// The byte index of the quote that closes a value, skipping `\"` inside double quotes.
fn closing_quote(raw: &str, quote: char) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in raw.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quote == '"' => escaped = true,
            c if c == quote => return Some(i),
            _ => {}
        }
    }
    None
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(c @ ('"' | '\\')) => out.push(c),
            // Unknown escapes stay as written, so Windows paths survive.
            Some(c) => {
                out.push('\\');
                out.push(c);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Reads and parses a `.env` file without touching the process environment.
///
/// # Errors
///
/// [`Error::Io`] if the file can't be read, [`Error::Parse`] if it isn't valid.
///
/// ```no_run
/// let vars = doublestd::env::read(".env")?;
/// let port: u16 = vars.get("PORT").map_or(Ok(8080), |port| port.parse())?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn read(path: impl AsRef<Path>) -> Result<EnvVars, Error> {
    Ok(parse(&std::fs::read_to_string(path)?)?)
}

/// Reads a `.env` file and sets each variable that isn't already set in the process
/// environment, like Node.js's `process.loadEnvFile`. A variable that is set, even to an
/// empty string, keeps its value. Nothing is set if the file is invalid.
///
/// # Safety
///
/// This calls [`std::env::set_var`], so the same rule applies: on platforms other than
/// Windows, no other thread may read or write the environment at the same time. Call it at
/// the start of `main`, before spawning threads or starting an async runtime.
///
/// # Errors
///
/// [`Error::Io`] if the file can't be read, [`Error::Parse`] if it isn't valid.
///
/// ```no_run
/// fn main() -> Result<(), doublestd::env::Error> {
///     // SAFETY: no other thread is running yet.
///     unsafe { doublestd::env::load(".env")? };
///     let port = std::env::var("PORT");
///     # Ok(())
/// }
/// ```
pub unsafe fn load(path: impl AsRef<Path>) -> Result<(), Error> {
    for (key, value) in read(path)? {
        if std::env::var_os(&key).is_none() {
            // SAFETY: the caller guarantees no concurrent environment access, and `parse`
            // rejects keys with `=` or NUL and values with NUL, which would panic.
            unsafe { std::env::set_var(OsStr::new(&key), value) };
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> String {
        let vars = parse(text).unwrap();
        assert_eq!(vars.len(), 1, "{vars:?}");
        vars.into_values().next().unwrap()
    }

    fn line_of_error(text: &str) -> usize {
        parse(text).unwrap_err().line()
    }

    #[test]
    fn parses_plain_values() {
        let vars = parse("A=1\n\n# comment\n  B = two words  \nexport C=3\r\nD=\n").unwrap();
        assert_eq!(vars["A"], "1");
        assert_eq!(vars["B"], "two words");
        assert_eq!(vars["C"], "3");
        assert_eq!(vars["D"], "");
        assert_eq!(vars.len(), 4);
    }

    #[test]
    fn strips_trailing_comments_from_unquoted_values() {
        assert_eq!(one("A=value # note"), "value");
        assert_eq!(one("A=a#b"), "a");
    }

    #[test]
    fn handles_quotes() {
        assert_eq!(one(r#"A="say \"hi\"\n\tok\\""#), "say \"hi\"\n\tok\\");
        assert_eq!(one(r#"A="C:\Users\me""#), r"C:\Users\me");
        assert_eq!(one(r"A='single \n literal'"), r"single \n literal");
        assert_eq!(one("A=`back 'tick' \"q\"`"), "back 'tick' \"q\"");
        assert_eq!(one("A=\"has # hash\" # comment"), "has # hash");
        assert_eq!(one("A=''"), "");
    }

    #[test]
    fn reads_multi_line_values() {
        let vars = parse("KEY=\"line 1\nline 2\nline 3\"\nNEXT=1").unwrap();
        assert_eq!(vars["KEY"], "line 1\nline 2\nline 3");
        assert_eq!(vars["NEXT"], "1");
    }

    #[test]
    fn last_duplicate_wins_and_bom_is_ignored() {
        assert_eq!(one("\u{feff}A=1\nA=2"), "2");
    }

    #[test]
    fn keeps_export_as_a_key_prefix_only_with_whitespace() {
        assert_eq!(parse("exported=1").unwrap()["exported"], "1");
        assert_eq!(parse("export=1").unwrap()["export"], "1");
    }

    #[test]
    fn rejects_lines_without_equals() {
        assert_eq!(line_of_error("A=1\nB"), 2);
        assert_eq!(line_of_error("export"), 1);
    }

    #[test]
    fn rejects_invalid_keys() {
        for text in ["=value", " = value", "MY KEY=1", "A$B=1", "キー=1", "A\0=1"] {
            assert_eq!(line_of_error(text), 1, "{text:?}");
        }
    }

    #[test]
    fn rejects_unterminated_quotes_at_their_opening_line() {
        assert_eq!(line_of_error("A=1\nB=\"open\nstill open"), 2);
        assert_eq!(line_of_error("A='open"), 1);
        assert_eq!(line_of_error(r#"A="escaped \""#), 1);
    }

    #[test]
    fn rejects_text_after_closing_quote() {
        assert_eq!(line_of_error("A=\"x\" y"), 1);
    }

    #[test]
    fn rejects_nul_in_values() {
        assert_eq!(line_of_error("A=a\0b"), 1);
        assert_eq!(line_of_error("A=\"a\0b\""), 1);
    }

    #[test]
    fn error_messages_name_the_line() {
        assert_eq!(
            parse("\n\nnope").unwrap_err().to_string(),
            "line 3: expected KEY=VALUE"
        );
    }

    fn temp_file(name: &str, contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("doublestd-{}-{name}", std::process::id()));
        std::fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn read_returns_io_and_parse_errors() {
        let missing = std::env::temp_dir().join("doublestd-missing.env");
        assert!(matches!(read(&missing), Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound));
        let bad = temp_file("bad.env", "A=1\nbroken");
        assert!(matches!(read(&bad), Err(Error::Parse(e)) if e.line() == 2));
        std::fs::remove_file(bad).unwrap();
    }

    // One test touches the environment, so tests running in parallel never race on it.
    #[test]
    fn load_sets_only_unset_variables() {
        let prefix = format!("DOUBLESTD_TEST_{}", std::process::id());
        let path = temp_file(
            "load.env",
            &format!("{prefix}_NEW=new\n{prefix}_SET=from file\n{prefix}_EMPTY=from file\n"),
        );
        // SAFETY: no other test reads or writes these variables.
        unsafe {
            std::env::set_var(format!("{prefix}_SET"), "kept");
            std::env::set_var(format!("{prefix}_EMPTY"), "");
            load(&path).unwrap();
        }
        assert_eq!(std::env::var(format!("{prefix}_NEW")).unwrap(), "new");
        assert_eq!(std::env::var(format!("{prefix}_SET")).unwrap(), "kept");
        assert_eq!(std::env::var(format!("{prefix}_EMPTY")).unwrap(), "");

        let bad = temp_file("load-bad.env", &format!("{prefix}_PARTIAL=1\nbroken"));
        // SAFETY: as above.
        assert!(matches!(unsafe { load(&bad) }, Err(Error::Parse(_))));
        assert!(std::env::var_os(format!("{prefix}_PARTIAL")).is_none());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(bad).unwrap();
    }
}
