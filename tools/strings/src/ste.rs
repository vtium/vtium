//! The rules of ADR-1520 that the check holds, applied to one text: a
//! sentence of more than 25 words, a sentence that opens with "It", or
//! with "This" or "That" before a verb, and a word that vtium's dictionary
//! of terms lists as one not to use.
//!
//! References:
//! - ADR-1520 D4: the hard rules inside a sentence, among them the word
//!   limits, with a `{name}` placeholder and a key in brackets counted as
//!   one word each, and a sentence that never opens with "It".
//! - ADR-1520 D5: what the check holds. It splits a text into sentences at
//!   a ".", "!" or "?" followed by a blank or the end, holds every sentence
//!   to 25 words, and matches the dictionary's `not` words as whole words,
//!   the way it matches forbidden.tsv's rows.
//! - ADR-1520 D2: the dictionary's format, the columns term, meaning, not,
//!   config and code.
//! - ADR-1520 D3: a label is not a sentence.

use crate::rules::holds_phrase;

/// The most words a sentence may hold. D4 allows 20 in an instruction and
/// 25 in a description, and the check cannot tell the two apart without
/// false alarms, so it holds every sentence to 25 (D5).
pub const MOST_WORDS: usize = 25;

/// The verbs that make an opening "This" or "That" a pronoun, as in "This
/// is" or "That means". Each is a form that cannot follow "This" as its
/// noun, so "This terminal is not a vtium console." passes.
const VERBS: &[&str] = &[
    "is", "isn't", "was", "wasn't", "has", "hasn't", "had", "does", "doesn't", "did", "didn't",
    "can", "cannot", "can't", "could", "will", "won't", "would", "should", "may", "might", "must",
    "means", "makes", "lets", "gives", "shows", "needs", "takes", "keeps", "says", "works",
    "happens", "applies", "stops", "starts", "opens", "saves", "writes", "reads", "adds",
    "removes", "moves", "puts", "runs", "changes", "sets", "uses", "goes", "comes", "depends",
    "matters", "helps", "fails", "passes", "holds", "tells", "asks", "allows", "includes",
    "covers", "replaces", "restarts", "reloads", "installs", "happened", "meant", "made",
];

/// The sentences of `text`: the pieces between a ".", "!" or "?" that a
/// blank or the end follows, each with its blanks trimmed, and the empty
/// ones left out. A `{name}` placeholder that a blank and a capital letter
/// follow also ends a piece, because its value is a sentence of its own,
/// as `{why} Run vtium config revert.` shows. A piece with no such mark at
/// its end, such as a label, is a piece all the same, and a label is short.
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let after = i + c.len_utf8();
        let next = chars.peek().map(|&(_, next)| next);
        let ends = match c {
            '.' | '!' | '?' => next.is_none_or(char::is_whitespace),
            '}' => {
                let rest = text.get(after..).unwrap_or("");
                rest.starts_with(char::is_whitespace)
                    && rest.trim_start().starts_with(char::is_uppercase)
            }
            _ => false,
        };
        if ends {
            out.push(&text[start..after]);
            start = after;
        }
    }
    out.push(&text[start..]);
    out.into_iter()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// The most words a label before a colon holds, as `policy open:` or
/// `{path}:` does.
const LABEL_WORDS: usize = 3;

/// The part of a text's first sentence after the label that opens it,
/// where one does: the text before its first ": ", when that holds at most
/// [`LABEL_WORDS`] words. A label is not a sentence (D3), so the words
/// after it are the sentence.
fn after_label(sentence: &str) -> Option<&str> {
    let (label, rest) = sentence.split_once(": ")?;
    (word_count(label) <= LABEL_WORDS).then_some(rest)
}

/// The words of a sentence as D4 counts them. A word is a run of
/// characters between blanks that holds a letter, a digit or a `{name}`
/// placeholder. A key in brackets, such as `[Ctrl+Alt+F1]` or `[Shift
/// Tab]`, is one word, blanks and all. A mark alone, such as "—" or "·",
/// is no word.
pub fn word_count(sentence: &str) -> usize {
    let mut count = 0;
    let mut in_key = false;
    for token in sentence.split_whitespace() {
        if in_key {
            in_key = !token.contains(']');
            continue;
        }
        if token.starts_with('[') {
            in_key = !token.contains(']');
            count += 1;
            continue;
        }
        if token.chars().any(|c| c.is_alphanumeric() || c == '{') {
            count += 1;
        }
    }
    count
}

/// Each sentence of `text` over [`MOST_WORDS`], with its count. A label
/// that opens the text, before a colon, does not count.
pub fn long_sentences(text: &str) -> Vec<(&str, usize)> {
    sentences(text)
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let counted = if i == 0 {
                after_label(s).unwrap_or(s)
            } else {
                s
            };
            (s, word_count(counted))
        })
        .filter(|&(_, n)| n > MOST_WORDS)
        .collect()
}

/// The opening of the first sentence of `text` that opens with "It", or
/// with "This" or "That" directly before a verb of [`VERBS`]: "It", or
/// "This" and its verb. A quote or a bracket before the first word is
/// passed over, and so is a label that opens the text, as in "policy
/// open: It types". Only a capital "It" opens a sentence, so a text that
/// carries on a sentence from the code around it, as "it runs" can, is
/// not one.
pub fn pronoun_opening(text: &str) -> Option<String> {
    let sentences = sentences(text);
    let label = sentences.first().and_then(|s| after_label(s));
    label.into_iter().chain(sentences).find_map(|sentence| {
        let mut words = sentence
            .trim_start_matches(['"', '\'', '“', '‘', '('])
            .split_whitespace()
            .map(|w| w.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’'));
        let first = words.next()?;
        if first == "It" || first.starts_with("It'") || first.starts_with("It’") {
            return Some(first.to_owned());
        }
        if first == "This" || first == "That" {
            let verb = words.next()?;
            let bare = verb.to_lowercase().replace('’', "'");
            if VERBS.contains(&bare.as_str()) {
                return Some(format!("{first} {verb}"));
            }
        }
        None
    })
}

/// One row of `dictionary.tsv`: a term, its one meaning on vtium's
/// screens, and the words and phrases not to use for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub term: String,
    pub meaning: String,
    pub not: Vec<String>,
}

/// The rows of `dictionary.tsv`: a header line, then one row a line with
/// its five columns, term, meaning, not, config and code, separated by
/// tabs. The `not` column lists words or phrases separated by ", ", and
/// may be empty. Lines that start with `#` and blank lines are left out.
pub fn read_dictionary(tsv: &str) -> Result<Vec<Term>, String> {
    let mut rows = Vec::new();
    let mut header = true;
    for (n, line) in tsv.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if header {
            header = false;
            if cols != ["term", "meaning", "not", "config", "code"] {
                return Err(format!(
                    "line {}: the header must be the columns term, meaning, not, config and code",
                    n + 1
                ));
            }
            continue;
        }
        match cols.as_slice() {
            [term, meaning, not, _, _] if !term.trim().is_empty() => rows.push(Term {
                term: term.trim().to_owned(),
                meaning: meaning.trim().to_owned(),
                not: not
                    .split(", ")
                    .map(str::trim)
                    .filter(|w| !w.is_empty())
                    .map(str::to_owned)
                    .collect(),
            }),
            _ => {
                return Err(format!(
                    "line {}: a row has five columns separated by tabs: term, meaning, not, config and code",
                    n + 1
                ));
            }
        }
    }
    Ok(rows)
}

/// Each word or phrase of a `not` column that `text` holds, as whole words
/// in any case, with the term to write instead.
pub fn ruled_out<'a>(text: &str, dictionary: &'a [Term]) -> Vec<(&'a str, &'a Term)> {
    dictionary
        .iter()
        .flat_map(|term| term.not.iter().map(move |word| (word.as_str(), term)))
        .filter(|(word, _)| holds_phrase(text, word))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_splits_at_a_mark_that_a_blank_or_the_end_follows() {
        assert_eq!(
            sentences("Save the draft. Then quit! Done? yes"),
            ["Save the draft.", "Then quit!", "Done?", "yes"]
        );
        assert_eq!(
            sentences("Edit vtium.conf, then press [.] to save."),
            ["Edit vtium.conf, then press [.] to save."]
        );
        assert_eq!(sentences("  "), Vec::<&str>::new());
        assert_eq!(
            sentences("No change: {why} Run vtium config revert."),
            ["No change: {why}", "Run vtium config revert."]
        );
        assert_eq!(
            sentences("{n} fonts match {name}"),
            ["{n} fonts match {name}"]
        );
    }

    #[test]
    fn a_placeholder_and_a_key_count_as_one_word_each_and_a_mark_as_none() {
        assert_eq!(word_count("Press [Ctrl+S] to save {name}."), 5);
        assert_eq!(word_count("Press [Shift Tab] to go back."), 5);
        assert_eq!(word_count("{a} · {b} — 3 fonts"), 4);
        assert_eq!(word_count(""), 0);
    }

    #[test]
    fn a_sentence_of_26_words_is_long_and_one_of_25_is_not() {
        let words = |n: usize| vec!["word"; n].join(" ") + ".";
        assert!(long_sentences(&words(25)).is_empty());
        let long = words(26);
        assert_eq!(long_sentences(&long), [(long.as_str(), 26)]);
        let two = format!("{} {}", words(25), words(25));
        assert!(long_sentences(&two).is_empty());
        let labelled = format!("policy open: {}", words(25));
        assert!(long_sentences(&labelled).is_empty());
        let not_a_label = format!("vtium refuses to run: {}", words(22));
        assert_eq!(long_sentences(&not_a_label).len(), 1);
    }

    #[test]
    fn an_opening_it_or_this_before_a_verb_is_found() {
        assert_eq!(pronoun_opening("It quits."), Some("It".into()));
        assert_eq!(pronoun_opening("Saved. It's done."), Some("It's".into()));
        assert_eq!(
            pronoun_opening("This is the draft."),
            Some("This is".into())
        );
        assert_eq!(
            pronoun_opening("(That means no font.)"),
            Some("That means".into())
        );
        assert_eq!(
            pronoun_opening("This terminal is not a vtium console."),
            None
        );
        assert_eq!(pronoun_opening("That font set is gone."), None);
        assert_eq!(pronoun_opening("it runs on each VT"), None);
        assert_eq!(pronoun_opening("Items: 3"), None);
        assert_eq!(pronoun_opening("This"), None);
        assert_eq!(pronoun_opening("policy open: It types."), Some("It".into()));
        assert_eq!(pronoun_opening("{why} It stays."), Some("It".into()));
    }

    #[test]
    fn a_dictionary_has_its_header_and_five_columns() {
        let rows = read_dictionary(
            "# c\nterm\tmeaning\tnot\tconfig\tcode\ndisplay\tA monitor.\tmonitor, monitors\t—\t—\nlook\tA look.\t\tlook\tlook\n",
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].not, ["monitor", "monitors"]);
        assert!(rows[1].not.is_empty());
        assert!(read_dictionary("term\tmeaning\tnot\n").is_err());
        assert!(read_dictionary("term\tmeaning\tnot\tconfig\tcode\nx\ty\n").is_err());
    }

    #[test]
    fn a_ruled_out_word_matches_whole_words_and_passes_over_names() {
        let rows = read_dictionary(
            "term\tmeaning\tnot\tconfig\tcode\nfont set\tA set.\tfrit, frits\t—\t—\neffect\tA filter.\ttakes effect\t—\t—\n",
        )
        .unwrap();
        let found = |text: &str| {
            ruled_out(text, &rows)
                .into_iter()
                .map(|(w, t)| (w.to_owned(), t.term.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            found("Pick a Frit."),
            [("frit".to_owned(), "font set".to_owned())]
        );
        assert_eq!(
            found("The change takes  effect now."),
            [("takes effect".to_owned(), "effect".to_owned())]
        );
        assert!(found("Run vtium-config new-frit, or pass --frits.").is_empty());
        assert!(found("The effect takes a moment.").is_empty());
    }

    #[test]
    fn a_placeholder_is_never_a_ruled_out_word() {
        let rows = read_dictionary(
            "term\tmeaning\tnot\tconfig\tcode\ndisplay group\tOne terminal.\thead\t—\t—\n",
        )
        .unwrap();
        for text in [
            "Show {head} on this display.",
            "{head}: no rule sends a display there",
            "({head}) and {head}'s look",
        ] {
            assert!(ruled_out(text, &rows).is_empty(), "{text:?}");
        }
        for text in ["Pick a head.", "{name} is a head", "{{head}} stays"] {
            assert_eq!(ruled_out(text, &rows).len(), 1, "{text:?}");
        }
    }
}
