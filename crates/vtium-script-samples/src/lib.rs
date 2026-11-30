#![forbid(unsafe_code)]
//! vtium-script-samples: a few short sentences for each script that
//! vtium-config's Fonts tab shows a sample card for.
//!
//! The Fonts tab shows the highlighted font's everyday characters first,
//! then a card for each script beyond Latin, Greek and Cyrillic that the
//! font covers. Each card shows sentences in a language written in that
//! script, drawn in the font one after another as running text until the
//! card is full, so a reader of the language sees whether the font writes
//! it. This crate holds those sentences, in the order a card shows them,
//! keyed by the script names the font helper's description of a font uses,
//! which are the names in Unicode's Scripts.txt. Only vtium-config's
//! previews read it; the console never does.
//!
//! Most sentences come from Tatoeba, a collection of sentences and their
//! translations whose contributors release them under CC BY 2.0 FR. Each
//! one keeps its Tatoeba id and its author, which `NOTICE` lists as the
//! licence asks. A sentence that no source supplied is written for vtium
//! under vtium's licence, and stays provisional until the maintainer has
//! reviewed it.
//!
//! References:
//! - ADR-1201 D4, its note of 2026-11-29: the script cards, and where their sentences come from.

mod samples;

pub use samples::SAMPLES;

/// One script's sentences.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    /// The script, by its name in Unicode's Scripts.txt, as the font
    /// helper's description names it.
    pub script: &'static str,
    /// The language the sentences are written in, by its English name.
    pub language: &'static str,
    /// The sentences, in the order a card shows them; at least one.
    pub sentences: &'static [Sentence],
}

/// One sentence of a script's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sentence {
    /// The sentence.
    pub text: &'static str,
    /// What the sentence says, in English.
    pub english: &'static str,
    /// Where the sentence comes from.
    pub source: Source,
}

/// Where a sentence comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Tatoeba's sentence `id`, by its contributor `author`, under CC BY
    /// 2.0 FR. Its page is `https://tatoeba.org/en/sentences/show/{id}`.
    Tatoeba { id: u32, author: &'static str },
    /// Written for vtium under vtium's licence, and provisional: the
    /// maintainer reviews its spelling and grammar before it ships.
    Provisional,
}

/// The sentences for `script`, by its name in Unicode's Scripts.txt,
/// where the crate has them.
pub fn of(script: &str) -> Option<&'static Sample> {
    SAMPLES.iter().find(|s| s.script == script)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each sentence of every script.
    fn sentences() -> impl Iterator<Item = (&'static Sample, &'static Sentence)> {
        SAMPLES
            .iter()
            .flat_map(|s| s.sentences.iter().map(move |t| (s, t)))
    }

    #[test]
    fn each_script_has_its_sentences_once() {
        for (i, s) in SAMPLES.iter().enumerate() {
            assert!(!s.sentences.is_empty(), "{}", s.script);
            for t in s.sentences {
                assert!(!t.text.trim().is_empty(), "{}", s.script);
                assert!(!t.english.trim().is_empty(), "{}", s.script);
            }
            assert!(
                SAMPLES.iter().skip(i + 1).all(|t| t.script != s.script),
                "{} twice",
                s.script
            );
            assert_eq!(of(s.script), Some(s));
        }
        assert_eq!(of("Latin"), None);
        // no sentence comes twice, in one script or in two
        let mut ids: Vec<u32> = sentences()
            .filter_map(|(_, t)| match t.source {
                Source::Tatoeba { id, .. } => Some(id),
                Source::Provisional => None,
            })
            .collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all);
    }

    // a sentence holds no control character, which the terminal the card
    // passes it through would act on, and no format character, such as a
    // joiner or a direction mark, which the card's text shows as `?`
    #[test]
    fn no_sentence_holds_a_control_or_format_character() {
        // the format characters of the sentences' scripts, Unicode's
        // general category Cf
        let format = |c: char| {
            matches!(
                c,
                '\u{00ad}'
                    | '\u{0600}'..='\u{0605}'
                    | '\u{061c}'
                    | '\u{06dd}'
                    | '\u{180e}'
                    | '\u{200b}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{2066}'..='\u{206f}'
                    | '\u{feff}'
            )
        };
        for (s, t) in sentences() {
            assert!(!t.text.chars().any(char::is_control), "{}", t.text);
            assert!(!t.text.chars().any(format), "{}: {}", s.script, t.text);
        }
    }

    // NOTICE attributes every sentence from Tatoeba by its id and author,
    // as CC BY asks, and gives what it says in English
    #[test]
    fn notice_names_each_tatoeba_sentence() {
        let notice = include_str!("../NOTICE");
        for (s, t) in sentences() {
            let row = match t.source {
                Source::Tatoeba { id, author } => format!(
                    "| {} | {} | {} | {} | [{id}](https://tatoeba.org/en/sentences/show/{id}) | {author} |",
                    s.script, s.language, t.text, t.english
                ),
                Source::Provisional => {
                    format!(
                        "| {} | {} | {} | {} |",
                        s.script, s.language, t.text, t.english
                    )
                }
            };
            assert!(notice.lines().any(|l| l == row), "{row}");
        }
    }

    // COPYING, which every package installs, attributes each sentence from
    // Tatoeba too, by script
    #[test]
    fn copying_names_each_tatoeba_sentence() {
        let copying = include_str!("../../../COPYING")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for s in &SAMPLES {
            let by: Vec<String> = s
                .sentences
                .iter()
                .filter_map(|t| match t.source {
                    Source::Tatoeba { id, author } => Some(format!("{id} by {author}")),
                    Source::Provisional => None,
                })
                .collect();
            if by.is_empty() {
                continue;
            }
            let noun = if by.len() == 1 {
                "sentence"
            } else {
                "sentences"
            };
            let named = format!("{}, {noun} {};", s.script, by.join(", "));
            let last = format!("{}, {noun} {}.", s.script, by.join(", "));
            assert!(
                copying.contains(&named) || copying.contains(&last),
                "{named}"
            );
        }
    }
}
