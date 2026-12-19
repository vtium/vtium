//! The CSV file that `vtium-strings export` writes and `vtium-strings
//! import` reads: RFC 4180, UTF-8, a header row, records ended by CRLF.
//! A field that holds a comma, a double quote or a line break is quoted,
//! and a double quote inside it is written twice. The reader also takes
//! records ended by a bare LF and a byte order mark at the start, as a
//! spreadsheet may save them. A spreadsheet in a locale whose decimal mark
//! is a comma saves its CSV files with semicolons between the fields, so
//! the reader takes the separator from the header row: a semicolon when
//! the header holds more semicolons than commas, and a comma otherwise.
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

/// Reads every record of `text`, the header included, with the fields
/// split at the separator that [`separator`] reads from the header. A
/// line that holds nothing is passed over. Fails on a quoted field that
/// never closes, and on text after a quoted field's closing quote, naming
/// the line.
pub fn parse(text: &str) -> Result<Vec<Record>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let sep = separator(text);
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    let mut line: u32 = 1;
    let mut fields: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut start = 1;
    // whether the record so far holds anything, a separator or a quote included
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
                if let Some(&next) = chars.peek()
                    && ![sep, '\r', '\n'].contains(&next)
                {
                    return Err(format!(
                        "line {line}: text follows a quoted field's closing quote"
                    ));
                }
            }
            c if c == sep => {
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

/// The separator of the file `text`: a semicolon when its first line, the
/// header row, holds more semicolons than commas outside quotes, and a
/// comma otherwise.
fn separator(text: &str) -> char {
    let (mut commas, mut semicolons, mut quoted) = (0, 0, false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            '\n' if !quoted => break,
            ',' if !quoted => commas += 1,
            ';' if !quoted => semicolons += 1,
            _ => {}
        }
    }
    if semicolons > commas { ';' } else { ',' }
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
    fn a_header_with_more_semicolons_than_commas_splits_the_file_at_semicolons() {
        let read = parse("a;b\r\n1;\"x;y\"\r\n2,3;z\r\n").expect("the file reads");
        let fields: Vec<Vec<&str>> = read
            .iter()
            .map(|r| r.fields.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(fields, [vec!["a", "b"], vec!["1", "x;y"], vec!["2,3", "z"]]);
    }

    #[test]
    fn a_comma_file_whose_texts_hold_semicolons_still_splits_at_commas() {
        let read = parse("a,b,c\nx;y;z,1;2,3\n").expect("the file reads");
        let fields: Vec<Vec<&str>> = read
            .iter()
            .map(|r| r.fields.iter().map(String::as_str).collect())
            .collect();
        assert_eq!(fields, [vec!["a", "b", "c"], vec!["x;y;z", "1;2", "3"]]);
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
