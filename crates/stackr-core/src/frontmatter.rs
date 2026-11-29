//! Frontmatter splitting and targeted line edits (§4.1).
//!
//! stackr never re-serializes an app file. It only rewrites (or inserts/removes)
//! the top-level `enabled:` and `pin:` lines inside the frontmatter, so everything
//! else stays byte-for-byte identical.

/// A split app file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split<'a> {
    /// YAML between the `---` fences (without the fences).
    pub yaml: &'a str,
    /// Markdown body after the closing fence.
    pub body: &'a str,
    /// Byte range of `yaml` inside the original text.
    pub yaml_range: std::ops::Range<usize>,
}

/// Iterate lines with their byte start offset, keeping line terminators.
fn lines_with_offsets(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut pos = 0;
    text.split_inclusive('\n').map(move |l| {
        let start = pos;
        pos += l.len();
        (start, l)
    })
}

fn trim_eol(line: &str) -> &str {
    line.trim_end_matches('\n').trim_end_matches('\r')
}

/// Split a file into frontmatter YAML and body.
pub fn split(text: &str) -> Result<Split<'_>, String> {
    let text_nobom = text.strip_prefix('\u{feff}').unwrap_or(text);
    let bom = text.len() - text_nobom.len();
    let mut iter = lines_with_offsets(text_nobom);
    match iter.next() {
        Some((_, first)) if trim_eol(first).trim_end() == "---" => {}
        _ => return Err("file must start with a '---' frontmatter line".into()),
    }
    let yaml_start = text_nobom
        .split_inclusive('\n')
        .next()
        .map(str::len)
        .unwrap_or(0);
    for (off, line) in iter {
        let t = trim_eol(line).trim_end();
        if t == "---" || t == "..." {
            let yaml = &text_nobom[yaml_start..off];
            let body = &text_nobom[off + line.len()..];
            return Ok(Split {
                yaml,
                body,
                yaml_range: (bom + yaml_start)..(bom + off),
            });
        }
    }
    Err("frontmatter is not closed (missing closing '---' line)".into())
}

/// Locate a top-level `key:` line inside the frontmatter. Returns (start, line).
fn find_key<'a>(
    text: &'a str,
    range: &std::ops::Range<usize>,
    key: &str,
) -> Option<(usize, &'a str)> {
    let yaml = &text[range.clone()];
    lines_with_offsets(yaml)
        .find(|(_, l)| is_key_line(l, key))
        .map(|(o, l)| (range.start + o, l))
}

fn is_key_line(line: &str, key: &str) -> bool {
    match line.strip_prefix(key) {
        Some(rest) => {
            let rest = trim_eol(rest);
            rest.starts_with(':') && (rest.len() == 1 || rest[1..].starts_with([' ', '\t']))
        }
        None => false,
    }
}

/// Find the trailing ` # comment` (outside quotes) of a value, returning its byte index.
fn comment_start(value: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    let mut prev_ws = true;
    for (i, c) in value.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                } else if c == '#' && prev_ws {
                    // include preceding whitespace
                    let ws_start = value[..i].trim_end().len();
                    return Some(ws_start);
                }
            }
        }
        prev_ws = c == ' ' || c == '\t';
    }
    None
}

fn detect_eol(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// Set (`Some`) or remove (`None`) a top-level scalar frontmatter field.
///
/// `value` is the already-formatted YAML scalar (e.g. `true`, `"1.2.3"`).
/// A missing line is inserted right after `label:` (or at the top of the
/// frontmatter if there's no `label:` line). A trailing comment is preserved.
pub fn set_field(text: &str, key: &str, value: Option<&str>) -> Result<String, String> {
    let sp = split(text)?;
    let range = sp.yaml_range.clone();
    let eol = detect_eol(text);
    match (find_key(text, &range, key), value) {
        (Some((start, line)), Some(v)) => {
            let content = trim_eol(line);
            let term = &line[content.len()..];
            let after_colon = &content[key.len() + 1..];
            let comment = comment_start(after_colon)
                .map(|i| &after_colon[i..])
                .unwrap_or("");
            let new_line = format!("{key}: {v}{comment}{term}");
            let mut out = String::with_capacity(text.len() + 16);
            out.push_str(&text[..start]);
            out.push_str(&new_line);
            out.push_str(&text[start + line.len()..]);
            Ok(out)
        }
        (Some((start, line)), None) => {
            let mut out = String::with_capacity(text.len());
            out.push_str(&text[..start]);
            out.push_str(&text[start + line.len()..]);
            Ok(out)
        }
        (None, None) => Ok(text.to_string()),
        (None, Some(v)) => {
            let insert_at = match find_key(text, &range, "label") {
                Some((start, line)) => start + line.len(),
                None => range.start,
            };
            let mut out = String::with_capacity(text.len() + 16);
            out.push_str(&text[..insert_at]);
            out.push_str(&format!("{key}: {v}{eol}"));
            out.push_str(&text[insert_at..]);
            Ok(out)
        }
    }
}

/// Format a string as a double-quoted YAML scalar.
pub fn yaml_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Set the `enabled` line.
pub fn set_enabled(text: &str, enabled: bool) -> Result<String, String> {
    set_field(
        text,
        "enabled",
        Some(if enabled { "true" } else { "false" }),
    )
}

/// Set or remove the `pin` line.
pub fn set_pin(text: &str, pin: Option<&str>) -> Result<String, String> {
    let q = pin.map(yaml_quote);
    set_field(text, "pin", q.as_deref())
}

/// The text with top-level `enabled` and `pin` lines removed, with normalized
/// line endings. Used to compare a user's file against the embedded core version.
pub fn normalize_ignoring_user_fields(text: &str) -> String {
    let mut t = text.replace("\r\n", "\n");
    for key in ["enabled", "pin"] {
        // remove every occurrence of the key line in the frontmatter
        while let Some((start, line)) = split(&t)
            .ok()
            .and_then(|sp| find_key(&t, &sp.yaml_range, key).map(|(s, l)| (s, l.len())))
        {
            t.replace_range(start..start + line, "");
        }
    }
    t
}

/// Read the raw (unparsed) value of a top-level scalar line, without the comment.
pub fn raw_value(text: &str, key: &str) -> Option<String> {
    let sp = split(text).ok()?;
    let (_, line) = find_key(text, &sp.yaml_range, key)?;
    let content = trim_eol(line);
    let after = &content[key.len() + 1..];
    let v = match comment_start(after) {
        Some(i) => &after[..i],
        None => after,
    };
    Some(v.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "---\nschema: 1\nlabel: Demo   # the name\nenabled: false  # flip me\n# a comment\nsource: { type: script }\ninstall: |\n  echo enabled: true\n---\n# Body\nenabled: false in the body\n";

    #[test]
    fn split_basic() {
        let s = split(DOC).unwrap();
        assert!(s.yaml.starts_with("schema: 1\n"));
        assert!(s.yaml.ends_with("echo enabled: true\n"));
        assert_eq!(s.body, "# Body\nenabled: false in the body\n");
        assert_eq!(&DOC[s.yaml_range.clone()], s.yaml);
    }

    #[test]
    fn split_errors() {
        assert!(split("no fm").is_err());
        assert!(split("---\na: 1\n").is_err());
        assert!(split("---\na: 1\n---").is_ok());
    }

    #[test]
    fn set_enabled_only_touches_that_line() {
        let out = set_enabled(DOC, true).unwrap();
        assert_eq!(
            out,
            DOC.replace("enabled: false  # flip me", "enabled: true  # flip me")
        );
        // body and block-scalar content untouched
        assert!(out.contains("echo enabled: true\n"));
        assert!(out.contains("enabled: false in the body"));
        // round trip is byte identical
        assert_eq!(set_enabled(&out, false).unwrap(), DOC);
    }

    #[test]
    fn missing_line_inserted_after_label() {
        let doc = "---\nschema: 1\nlabel: X\ndescription: d\n---\nbody\n";
        let out = set_enabled(doc, true).unwrap();
        assert_eq!(
            out,
            "---\nschema: 1\nlabel: X\nenabled: true\ndescription: d\n---\nbody\n"
        );
        let out = set_pin(&out, Some("1.2.3")).unwrap();
        assert_eq!(
            out,
            "---\nschema: 1\nlabel: X\npin: \"1.2.3\"\nenabled: true\ndescription: d\n---\nbody\n"
        );
        let out = set_pin(&out, None).unwrap();
        assert_eq!(
            out,
            "---\nschema: 1\nlabel: X\nenabled: true\ndescription: d\n---\nbody\n"
        );
    }

    #[test]
    fn no_label_inserts_at_top() {
        let out = set_enabled("---\nschema: 1\n---\n", true).unwrap();
        assert_eq!(out, "---\nenabled: true\nschema: 1\n---\n");
    }

    #[test]
    fn crlf_preserved() {
        let doc = "---\r\nlabel: X\r\nenabled: false\r\n---\r\nbody\r\n";
        let out = set_enabled(doc, true).unwrap();
        assert_eq!(out, "---\r\nlabel: X\r\nenabled: true\r\n---\r\nbody\r\n");
        let out = set_pin(doc, Some("2")).unwrap();
        assert_eq!(
            out,
            "---\r\nlabel: X\r\npin: \"2\"\r\nenabled: false\r\n---\r\nbody\r\n"
        );
    }

    #[test]
    fn indented_or_prefixed_keys_are_not_matched() {
        let doc = "---\nlabel: X\nenabled_extra: 1\nnested:\n  enabled: false\n---\n";
        let out = set_enabled(doc, true).unwrap();
        assert_eq!(
            out,
            "---\nlabel: X\nenabled: true\nenabled_extra: 1\nnested:\n  enabled: false\n---\n"
        );
    }

    #[test]
    fn comment_detection_respects_quotes() {
        let doc = "---\nlabel: X\npin: \"1#2\" # c\n---\n";
        assert_eq!(raw_value(doc, "pin").unwrap(), "\"1#2\"");
        let out = set_pin(doc, Some("3")).unwrap();
        assert_eq!(out, "---\nlabel: X\npin: \"3\" # c\n---\n");
    }

    #[test]
    fn normalize_ignores_enabled_and_pin() {
        let a = "---\nlabel: X\nenabled: true\npin: \"1\"\nx: 1\n---\nb\n";
        let b = "---\nlabel: X\nenabled: false\nx: 1\n---\nb\n";
        let c = "---\nlabel: X\nenabled: false\nx: 2\n---\nb\n";
        assert_eq!(
            normalize_ignoring_user_fields(a),
            normalize_ignoring_user_fields(b)
        );
        assert_ne!(
            normalize_ignoring_user_fields(a),
            normalize_ignoring_user_fields(c)
        );
    }

    #[test]
    fn yaml_quote_escapes() {
        assert_eq!(yaml_quote("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }
}
