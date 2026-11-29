#![forbid(unsafe_code)]
//! vtium-script-samples: one short sentence for each script that
//! vtium-config's Fonts tab shows a sample card for.
//!
//! The Fonts tab shows the highlighted font's everyday characters first,
//! then a card for each script beyond Latin, Greek and Cyrillic that the
//! font covers. Each card shows a sentence in a language written in that
//! script, drawn in the font, so a reader of the language sees whether the
//! font writes it. This crate holds those sentences, keyed by the script
//! names the font helper's description of a font uses, which are the names
//! in Unicode's Scripts.txt. Only vtium-config's previews read it; the
//! console never does.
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

/// One script's sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    /// The script, by its name in Unicode's Scripts.txt, as the font
    /// helper's description names it.
    pub script: &'static str,
    /// The language the sentence is written in, by its English name.
    pub language: &'static str,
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

/// The sentence for `script`, by its name in Unicode's Scripts.txt, where
/// the crate has one.
pub fn of(script: &str) -> Option<&'static Sample> {
    SAMPLES.iter().find(|s| s.script == script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_script_has_one_sentence() {
        for (i, s) in SAMPLES.iter().enumerate() {
            assert!(!s.text.trim().is_empty(), "{}", s.script);
            assert!(
                SAMPLES.iter().skip(i + 1).all(|t| t.script != s.script),
                "{} twice",
                s.script
            );
            assert_eq!(of(s.script), Some(s));
        }
        assert_eq!(of("Latin"), None);
    }

    // a sentence holds no control character, which the terminal the card
    // passes it through would act on
    #[test]
    fn no_sentence_holds_a_control_character() {
        for s in &SAMPLES {
            assert!(!s.text.chars().any(char::is_control), "{}", s.script);
        }
    }

    // NOTICE attributes every sentence from Tatoeba by its id and author,
    // as CC BY asks
    #[test]
    fn notice_names_each_tatoeba_sentence() {
        let notice = include_str!("../NOTICE");
        for s in &SAMPLES {
            match s.source {
                Source::Tatoeba { id, author } => {
                    let row =
                        format!("[{id}](https://tatoeba.org/en/sentences/show/{id}) | {author} |");
                    assert!(notice.contains(&row), "{}: {row}", s.script);
                    assert!(notice.contains(s.text), "{}", s.script);
                }
                Source::Provisional => {
                    assert!(notice.contains(s.text), "{}", s.script);
                }
            }
        }
    }

    // COPYING, which every package installs, attributes each sentence from
    // Tatoeba too
    #[test]
    fn copying_names_each_tatoeba_sentence() {
        let copying = include_str!("../../../COPYING")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for s in &SAMPLES {
            if let Source::Tatoeba { id, author } = s.source {
                let named = format!("{}, sentence {id} by {author}", s.script);
                assert!(copying.contains(&named), "{named}");
            }
        }
    }
}
