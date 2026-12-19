//! The sentences, a list for each script, in the order of the scripts the
//! font helper's description names. Each script's list is in the order its
//! card shows the sentences. `NOTICE` beside `Cargo.toml` gives each one's
//! source, author and licence.

mod east;
mod south;
mod southeast;
pub(crate) mod specimen;
mod west;

use crate::{After, Sample, Sentence, Source};

/// Each script's sentences.
pub const SAMPLES: [Sample; 24] = [
    Sample {
        script: "Armenian",
        language: "Armenian",
        sentences: &west::ARMENIAN,
        after: After::Nothing,
    },
    Sample {
        script: "Hebrew",
        language: "Hebrew",
        sentences: &west::HEBREW,
        after: After::Nothing,
    },
    Sample {
        script: "Arabic",
        language: "Arabic",
        sentences: &west::ARABIC,
        after: After::Nothing,
    },
    Sample {
        script: "Devanagari",
        language: "Hindi",
        sentences: &south::DEVANAGARI,
        after: After::Nothing,
    },
    Sample {
        script: "Bengali",
        language: "Bengali",
        sentences: &south::BENGALI,
        after: After::Nothing,
    },
    Sample {
        script: "Gurmukhi",
        language: "Punjabi",
        sentences: &south::GURMUKHI,
        after: After::Nothing,
    },
    Sample {
        script: "Gujarati",
        language: "Gujarati",
        sentences: &south::GUJARATI,
        after: After::Nothing,
    },
    Sample {
        script: "Tamil",
        language: "Tamil",
        sentences: &south::TAMIL,
        after: After::Nothing,
    },
    Sample {
        script: "Telugu",
        language: "Telugu",
        sentences: &south::TELUGU,
        after: After::Nothing,
    },
    Sample {
        script: "Kannada",
        language: "Kannada",
        sentences: &south::KANNADA,
        after: After::Nothing,
    },
    Sample {
        script: "Malayalam",
        language: "Malayalam",
        sentences: &south::MALAYALAM,
        after: After::Nothing,
    },
    Sample {
        script: "Sinhala",
        language: "Sinhala",
        sentences: &south::SINHALA,
        after: After::Nothing,
    },
    Sample {
        script: "Thai",
        language: "Thai",
        sentences: &southeast::THAI,
        after: After::Nothing,
    },
    Sample {
        script: "Lao",
        language: "Lao",
        sentences: &southeast::LAO,
        after: After::Nothing,
    },
    Sample {
        script: "Tibetan",
        language: "Tibetan",
        sentences: &southeast::TIBETAN,
        after: After::Nothing,
    },
    Sample {
        script: "Myanmar",
        language: "Burmese",
        sentences: &southeast::MYANMAR,
        after: After::Nothing,
    },
    Sample {
        script: "Georgian",
        language: "Georgian",
        sentences: &west::GEORGIAN,
        after: After::Nothing,
    },
    Sample {
        script: "Ethiopic",
        language: "Amharic",
        sentences: &west::ETHIOPIC,
        after: After::Nothing,
    },
    Sample {
        script: "Khmer",
        language: "Khmer",
        sentences: &southeast::KHMER,
        after: After::Nothing,
    },
    Sample {
        script: "Hiragana",
        language: "Japanese",
        sentences: &east::HIRAGANA,
        after: After::Nothing,
    },
    Sample {
        script: "Katakana",
        language: "Japanese",
        sentences: &east::KATAKANA,
        after: After::Nothing,
    },
    Sample {
        script: "Hangul",
        language: "Korean",
        sentences: &east::HANGUL,
        after: After::Nothing,
    },
    Sample {
        script: "Han",
        language: "Chinese",
        sentences: &east::HAN,
        after: After::Nothing,
    },
    Sample {
        script: "Braille",
        language: "English, in uncontracted Unified English Braille",
        sentences: &BRAILLE,
        after: After::BraillePatterns,
    },
];

/// The Braille card's sentence, which patterns drawn in braille cells
/// follow.
const BRAILLE: [Sentence; 1] = [
    // written for vtium, and accepted by the maintainer
    Sentence {
        text: "⠠⠃⠑ ⠅⠊⠝⠙ ⠞⠕ ⠕⠝⠑ ⠁⠝⠕⠞⠓⠑⠗⠲",
        english: "Be kind to one another.",
        source: Source::Vtium,
    },
];
