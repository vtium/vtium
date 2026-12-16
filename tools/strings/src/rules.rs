//! The rules the check applies to a literal's text: whether it reads as
//! words, whether it holds an unnamed placeholder, and whether it holds a
//! word the words rule forbids.
//!
//! References:
//! - ADR-1514 D5, items 1, 4 and 7: what reads as words, the unnamed
//!   placeholders, and the forbidden words matched whole in any case.

/// Whether `text`, a literal's text with its escape sequences taken out,
/// reads as words: it holds two words with blanks between them, and at
/// least one of the two holds two letters in a row. A word is a run of
/// letters or a `{…}` placeholder, and punctuation may end the first word,
/// as the comma of "on, off" does. So "{n} settings" reads as words, while
/// "font-size", "HDMI-A-1", "/usr/bin/vtium-config" and "{a} · {b}" do not.
pub fn reads_as_words(text: &str) -> bool {
    let words = words(text);
    words.windows(2).any(|pair| match pair {
        [first, second] => {
            (first.letters || second.letters)
                && joined(text.get(first.end..second.start).unwrap_or(""))
        }
        _ => false,
    })
}

/// A word of a text: where it starts and ends, and whether it holds two
/// letters in a row, which a placeholder never does.
struct Word {
    start: usize,
    end: usize,
    letters: bool,
}

/// The text's words in order: its runs of letters and its placeholders.
/// `{{` is a brace, not the start of a placeholder.
fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if c.is_alphabetic() {
            let mut end = start + c.len_utf8();
            let mut count = 1;
            while let Some(&(i, c)) = chars.peek() {
                if !c.is_alphabetic() {
                    break;
                }
                count += 1;
                end = i + c.len_utf8();
                chars.next();
            }
            out.push(Word {
                start,
                end,
                letters: count >= 2,
            });
        } else if c == '{' && chars.peek().is_some_and(|&(_, c)| c == '{') {
            chars.next();
        } else if c == '{' {
            let mut end = text.len();
            for (i, c) in chars.by_ref() {
                if c == '}' {
                    end = i + 1;
                    break;
                }
            }
            out.push(Word {
                start,
                end,
                letters: false,
            });
        }
    }
    out
}

/// Whether the text between two words joins them into a phrase:
/// punctuation, if any, right after the first word, then blanks and
/// nothing else. A digit, a brace or a symbol after the blanks keeps them
/// apart, as the `·` of "{a} · {b}" does.
fn joined(between: &str) -> bool {
    let blanks = between.trim_start_matches(|c: char| !c.is_whitespace());
    let punct = between.get(..between.len() - blanks.len()).unwrap_or("");
    !blanks.is_empty()
        && blanks.chars().all(char::is_whitespace)
        && punct
            .chars()
            .all(|c| !c.is_alphanumeric() && c != '{' && c != '}')
}

/// The first unnamed placeholder in a format string, such as `{}`, `{:?}`
/// or `{0}`, where one is: a placeholder whose argument is empty or a
/// number. `{{` and `}}` are braces, not placeholders.
pub fn unnamed_placeholder(text: &str) -> Option<String> {
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if c != '{' {
            continue;
        }
        if chars.peek().is_some_and(|&(_, c)| c == '{') {
            chars.next();
            continue;
        }
        let mut arg = String::new();
        let mut end = text.len();
        for (i, c) in chars.by_ref() {
            if c == '}' {
                end = i + 1;
                break;
            }
            arg.push(c);
        }
        let name = arg.split(':').next().unwrap_or("");
        if name.trim().chars().all(|c| c.is_ascii_digit()) {
            return Some(text.get(at..end).unwrap_or("{}").to_owned());
        }
    }
    None
}

/// One row of `forbidden.tsv`: a word or phrase, what to write instead,
/// and where the rule comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forbidden {
    pub word: String,
    pub instead: String,
    pub source: String,
}

/// The rows of `forbidden.tsv`: a header line, then one row a line with
/// its three columns separated by tabs. Lines that start with `#` and blank
/// lines are left out.
pub fn read_forbidden(tsv: &str) -> Result<Vec<Forbidden>, String> {
    let mut rows = Vec::new();
    let mut header = true;
    for (n, line) in tsv.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if header {
            header = false;
            if cols != ["word", "instead", "source"] {
                return Err(format!(
                    "line {}: the header must be the columns word, instead and source",
                    n + 1
                ));
            }
            continue;
        }
        match cols.as_slice() {
            [word, instead, source] if !word.trim().is_empty() => rows.push(Forbidden {
                word: word.trim().to_owned(),
                instead: instead.trim().to_owned(),
                source: source.trim().to_owned(),
            }),
            _ => {
                return Err(format!(
                    "line {}: a row has three columns separated by tabs: word, instead and source",
                    n + 1
                ));
            }
        }
    }
    Ok(rows)
}

/// Whether `text` holds `phrase` as whole words, in any case: no letter
/// or digit right before or after it, and any blanks inside the phrase
/// matching any run of blanks. A name in the text, such as the command
/// `new-frit`, the option `--frit` or the file `NAME.frits/`, is not a
/// word, because a text names a command, an option or a file as it is
/// written (ADR-1514 D3). A `{name}` placeholder is not a word either,
/// because the screen shows what goes there, and not the placeholder's
/// name. A literal brace, written `{{` or `}}`, is shown as written.
pub fn holds_phrase(text: &str, phrase: &str) -> bool {
    let words: Vec<String> = text
        .split_whitespace()
        .flat_map(|token| {
            if is_name(token) {
                // Stands in for the name, and matches no word.
                vec![String::from(NOT_A_WORD)]
            } else {
                token_words(token)
            }
        })
        .collect();
    let wanted: Vec<String> = phrase.split_whitespace().map(str::to_lowercase).collect();
    if wanted.is_empty() {
        return false;
    }
    let bare = |w: &str| {
        w.trim_end_matches("'s")
            .trim_end_matches("’s")
            .trim_matches(['\'', '’'])
            .to_owned()
    };
    words.windows(wanted.len()).any(|window| {
        window
            .iter()
            .zip(&wanted)
            .enumerate()
            .all(|(i, (got, want))| {
                // The last word of the phrase may carry a possessive, as
                // "the helper's", and still match.
                got == want || (i + 1 == wanted.len() && bare(got) == *want)
            })
    })
}

/// What stands in for a name or a placeholder among a text's words. It
/// matches no word of a phrase.
const NOT_A_WORD: &str = "\0";

/// The words of a blank-separated `token` of a text, in lower case: runs
/// of letters, digits and apostrophes. Each `{name}` placeholder gives
/// [`NOT_A_WORD`], and `{{` and `}}` are marks between words.
fn token_words(token: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut chars = token.chars().peekable();
    let flush = |word: &mut String, words: &mut Vec<String>| {
        if !word.is_empty() {
            words.push(word.to_lowercase());
            word.clear();
        }
    };
    while let Some(c) = chars.next() {
        if c == '{' && chars.peek() == Some(&'{') {
            chars.next();
            flush(&mut word, &mut words);
        } else if c == '{' {
            flush(&mut word, &mut words);
            for inner in chars.by_ref() {
                if inner == '}' {
                    break;
                }
            }
            words.push(String::from(NOT_A_WORD));
        } else if c.is_alphanumeric() || c == '\'' || c == '’' {
            word.push(c);
        } else {
            flush(&mut word, &mut words);
        }
    }
    flush(&mut word, &mut words);
    words
}

/// Whether a blank-separated `token` of a text is a name rather than a
/// word: an option, which starts with `-`, a file's extension, which
/// starts with `.`, or a command, a key or a path, which joins letters,
/// digits or a `{name}` placeholder with `-`, `.`, `/`, `_`, `=` or `~`,
/// as `{name}.palette` does.
fn is_name(token: &str) -> bool {
    let chars: Vec<char> = token
        .trim_start_matches(['(', '[', '`', '"', '\'', '‘', '“'])
        .chars()
        .collect();
    if chars.first() == Some(&'-') {
        return true;
    }
    if chars.first() == Some(&'.') && chars.get(1).is_some_and(|c| c.is_alphanumeric()) {
        return true;
    }
    chars.windows(3).any(|w| {
        (w[0].is_alphanumeric() || w[0] == '}') && "-./_=~".contains(w[1]) && w[2].is_alphanumeric()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_s_examples_read_as_it_says() {
        for words in [
            "No setting has changed.",
            "on, off",
            "{n} settings",
            "{a}, and {b}",
            "{}, or a file's name",
            "e.g. this",
        ] {
            assert!(reads_as_words(words), "{words:?} reads as words");
        }
        for not in [
            "Display",
            "File",
            "font-size",
            "q.view",
            "HDMI-A-1",
            "NO_COLOR",
            "/usr/bin/vtium-config",
            "{a} · {b}",
            "  {name}{text}{mark}",
            "a b",
            "{name:<8} {value}",
            "font-size = 12",
            "",
            "→ ",
            " · “…{excerpt}…”",
        ] {
            assert!(!reads_as_words(not), "{not:?} does not read as words");
        }
    }

    #[test]
    fn placeholders_without_a_name_are_found() {
        assert_eq!(unnamed_placeholder("{matching} of {}"), Some("{}".into()));
        assert_eq!(unnamed_placeholder("{:?} here"), Some("{:?}".into()));
        assert_eq!(unnamed_placeholder("x {0} y"), Some("{0}".into()));
        assert_eq!(unnamed_placeholder("{:>8}"), Some("{:>8}".into()));
        assert_eq!(unnamed_placeholder("{n} settings"), None);
        assert_eq!(unnamed_placeholder("{name:<w$} {{}} {{literal}}"), None);
    }

    #[test]
    fn forbidden_phrases_match_whole_words_in_any_case() {
        assert!(holds_phrase("Open the Book of fonts", "book"));
        assert!(holds_phrase("a frit, then", "frit"));
        assert!(!holds_phrase("a frits list", "frit"));
        assert!(!holds_phrase("Bookmark", "book"));
        assert!(holds_phrase(
            "cannot start the  helper's process",
            "the helper"
        ));
        assert!(!holds_phrase("the font helper", "the helper"));
        assert!(!holds_phrase("the helpers", "the helper"));
        assert!(holds_phrase("every font set (frit) and", "frit"));
        assert!(holds_phrase("two frits.", "frits"));
    }

    #[test]
    fn a_placeholder_is_not_a_word() {
        assert!(!holds_phrase("the frits of {frit}", "frit"));
        assert!(!holds_phrase("({frit}) and {frit}'s fonts", "frit"));
        assert!(holds_phrase("{name} is a frit", "frit"));
        // A placeholder stands between the words beside it.
        assert!(!holds_phrase("the {n} helper", "the helper"));
    }

    #[test]
    fn a_name_in_a_text_is_not_a_word() {
        for name in [
            "run vtium-config new-frit",
            "look set big --frit F",
            "(--frit)",
            "beside the draft, in NAME.frits/, and",
            "this install changes font-frits",
            "the name before .frit is wrong",
            "{name}.frits is not text",
        ] {
            assert!(!holds_phrase(name, "frit"), "{name:?}");
            assert!(!holds_phrase(name, "frits"), "{name:?}");
        }
    }

    #[test]
    fn a_forbidden_table_has_its_header_and_three_columns() {
        let rows = read_forbidden("# c\nword\tinstead\tsource\nbook\tpage\tthe rule\n").unwrap();
        assert_eq!(rows.len(), 1);
        assert!(read_forbidden("w\ti\ts\n").is_err());
        assert!(read_forbidden("word\tinstead\tsource\nbook\tpage\n").is_err());
    }
}
