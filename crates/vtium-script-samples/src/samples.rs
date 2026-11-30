//! The sentences, a list for each script, in the order of the scripts the
//! font helper's description names. Each script's list is in the order its
//! card shows the sentences. `NOTICE` beside `Cargo.toml` gives each one's
//! source, author and licence.

mod east;
mod south;
mod southeast;
mod west;

use crate::{Sample, Sentence, Source};

/// Each script's sentences.
pub const SAMPLES: [Sample; 24] = [
    Sample {
        script: "Armenian",
        language: "Armenian",
        sentences: &west::ARMENIAN,
    },
    Sample {
        script: "Hebrew",
        language: "Hebrew",
        sentences: &west::HEBREW,
    },
    Sample {
        script: "Arabic",
        language: "Arabic",
        sentences: &west::ARABIC,
    },
    Sample {
        script: "Devanagari",
        language: "Hindi",
        sentences: &south::DEVANAGARI,
    },
    Sample {
        script: "Bengali",
        language: "Bengali",
        sentences: &south::BENGALI,
    },
    Sample {
        script: "Gurmukhi",
        language: "Punjabi",
        sentences: &south::GURMUKHI,
    },
    Sample {
        script: "Gujarati",
        language: "Gujarati",
        sentences: &south::GUJARATI,
    },
    Sample {
        script: "Tamil",
        language: "Tamil",
        sentences: &south::TAMIL,
    },
    Sample {
        script: "Telugu",
        language: "Telugu",
        sentences: &south::TELUGU,
    },
    Sample {
        script: "Kannada",
        language: "Kannada",
        sentences: &south::KANNADA,
    },
    Sample {
        script: "Malayalam",
        language: "Malayalam",
        sentences: &south::MALAYALAM,
    },
    Sample {
        script: "Sinhala",
        language: "Sinhala",
        sentences: &south::SINHALA,
    },
    Sample {
        script: "Thai",
        language: "Thai",
        sentences: &southeast::THAI,
    },
    Sample {
        script: "Lao",
        language: "Lao",
        sentences: &southeast::LAO,
    },
    Sample {
        script: "Tibetan",
        language: "Tibetan",
        sentences: &southeast::TIBETAN,
    },
    Sample {
        script: "Myanmar",
        language: "Burmese",
        sentences: &southeast::MYANMAR,
    },
    Sample {
        script: "Georgian",
        language: "Georgian",
        sentences: &west::GEORGIAN,
    },
    Sample {
        script: "Ethiopic",
        language: "Amharic",
        sentences: &west::ETHIOPIC,
    },
    Sample {
        script: "Khmer",
        language: "Khmer",
        sentences: &southeast::KHMER,
    },
    Sample {
        script: "Hiragana",
        language: "Japanese",
        sentences: &east::HIRAGANA,
    },
    Sample {
        script: "Katakana",
        language: "Japanese",
        sentences: &east::KATAKANA,
    },
    Sample {
        script: "Hangul",
        language: "Korean",
        sentences: &east::HANGUL,
    },
    Sample {
        script: "Han",
        language: "Chinese",
        sentences: &east::HAN,
    },
    Sample {
        script: "Braille",
        language: "English, in uncontracted Unified English Braille",
        sentences: &BRAILLE,
    },
];

/// The Braille card's sentence.
const BRAILLE: [Sentence; 1] = [
    // provisional: written for vtium
    Sentence {
        text: "⠠⠃⠑ ⠅⠊⠝⠙ ⠞⠕ ⠕⠝⠑ ⠁⠝⠕⠞⠓⠑⠗⠲",
        english: "Be kind to one another.",
        source: Source::Provisional,
    },
];
