//! The CSV file that `vtium-strings export` writes and `vtium-strings
//! import` reads: RFC 4180, UTF-8, a header row, records ended by CRLF.
//! A field that holds a comma, a double quote or a line break is quoted,
//! and a double quote inside it is written twice. The reader also takes
//! records ended by a bare LF and a byte order mark at the start, as a
//! spreadsheet may save them.
//!
//! References:
//! - RFC 4180, Common Format and MIME Type for Comma-Separated Values
//!   (CSV) Files, section 2: the format.

/// Writes one record of `fields`, ended by CRLF.
pub fn record(out: &mut String, fields: &[&str]) {
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if field.contains([',', '"', '\n', '\r']) {
            out.push('"');
            out.push_str(&field.replace('"', "\"\""));
            out.push('"');
        } else {
            out.push_str(field);
        }
    }
    out.push_str("\r\n");
}

/// One record that `parse` read: the line of the file it starts on,
/// counted from 1, and its fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub line: u32,
    pub fields: Vec<String>,
}

/// Reads every record of `text`, the header included. A line that holds
/// nothing is passed over. Fails on a quoted field that never closes, and
/// on text after a quoted field's closing quote, naming the line.
pub fn parse(text: &str) -> Result<Vec<Record>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    let mut line: u32 = 1;
    let mut fields: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut start = 1;
    // whether the record so far holds anything, a comma or a quote included
    let mut any = false;
    while let Some(c) = chars.next() {
        match c {
            '"' if field.is_empty() => {
                any = true;
                let opened = line;
                loop {
                    match chars.next() {
                        Some('"') if chars.peek() == Some(&'"') => {
                            chars.next();
                            field.push('"');
                        }
                        Some('"') => break,
                        Some(c) => {
                            if c == '\n' {
                                line += 1;
                            }
                            field.push(c);
                        }
                        None => {
                            return Err(format!("line {opened}: a quoted field does not close"));
                        }
                    }
                }
                if !matches!(chars.peek(), None | Some(',' | '\r' | '\n')) {
                    return Err(format!(
                        "line {line}: text follows a quoted field's closing quote"
                    ));
                }
            }
            ',' => {
                any = true;
                fields.push(std::mem::take(&mut field));
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                if any || !field.is_empty() {
                    fields.push(std::mem::take(&mut field));
                    out.push(Record {
                        line: start,
                        fields: std::mem::take(&mut fields),
                    });
                }
                any = false;
                line += 1;
                start = line;
            }
            c => field.push(c),
        }
    }
    if any || !field.is_empty() {
        fields.push(field);
        out.push(Record {
            line: start,
            fields,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_with_a_comma_a_quote_or_a_line_break_is_quoted() {
        let mut out = String::new();
        record(&mut out, &["plain", "a, b", "say \"hi\"", "two\nlines", ""]);
        assert_eq!(out, "plain,\"a, b\",\"say \"\"hi\"\"\",\"two\nlines\",\r\n");
    }

    #[test]
    fn what_record_writes_parse_reads_back() {
        let rows: [&[&str]; 3] = [
            &["identifier", "text", "replacement"],
            &["a::B", "say \"hi\", then go", ""],
            &["a::C#2", "two\r\nlines", "  blanks  "],
        ];
        let mut out = String::new();
        for row in rows {
            record(&mut out, row);
        }
        let read = parse(&out).expect("the file reads");
        let fields: Vec<Vec<&str>> = read
            .iter()
            .map(|r| r.fields.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(fields, rows.map(<[&str]>::to_vec));
        assert_eq!(read.iter().map(|r| r.line).collect::<Vec<_>>(), [1, 2, 3]);
    }

    #[test]
    fn a_spreadsheet_s_lf_endings_byte_order_mark_and_blank_lines_read() {
        let read = parse("\u{feff}a,b\n\n1,\"x\"\n").expect("the file reads");
        assert_eq!(
            read,
            [
                Record {
                    line: 1,
                    fields: vec!["a".into(), "b".into()]
                },
                Record {
                    line: 3,
                    fields: vec!["1".into(), "x".into()]
                },
            ]
        );
    }

    #[test]
    fn a_quoted_field_that_never_closes_names_its_line() {
        assert_eq!(
            parse("a,b\n1,\"open\n"),
            Err("line 2: a quoted field does not close".to_owned())
        );
        assert_eq!(
            parse("a,\"b\"c\n"),
            Err("line 1: text follows a quoted field's closing quote".to_owned())
        );
    }
}
