//! The sentences, one for each script, in the order of the scripts the
//! font helper's description names. `NOTICE` beside `Cargo.toml` gives each
//! one's source, author and licence.

use crate::{Sample, Source};

/// Each script's sentence.
pub const SAMPLES: [Sample; 24] = [
    Sample {
        script: "Armenian",
        language: "Armenian",
        text: "Մենք պետք է միմյանց օգնենք։",
        english: "We must help each other.",
        source: Source::Tatoeba {
            id: 13622979,
            author: "Proxima5",
        },
    },
    Sample {
        script: "Hebrew",
        language: "Hebrew",
        text: "כל בני האדם אחים הם.",
        english: "All men are brothers.",
        source: Source::Tatoeba {
            id: 5453616,
            author: "fekundulo",
        },
    },
    Sample {
        script: "Arabic",
        language: "Arabic",
        text: "نريد السلام في العالم.",
        english: "We want peace in the world.",
        source: Source::Tatoeba {
            id: 662292,
            author: "Samer",
        },
    },
    Sample {
        script: "Devanagari",
        language: "Hindi",
        text: "तुम आज़ाद हो।",
        english: "You are free.",
        source: Source::Tatoeba {
            id: 13690361,
            author: "sabretou",
        },
    },
    Sample {
        script: "Bengali",
        language: "Bengali",
        text: "সবাই সুখ কামনা করে।",
        english: "Everybody desires happiness.",
        source: Source::Tatoeba {
            id: 5683461,
            author: "tanay",
        },
    },
    Sample {
        script: "Gurmukhi",
        language: "Punjabi",
        text: "ਜੇ ਕਿਤੇ ਸੰਸਾਰ ਵਿਚ ਜੰਗ ਨਾਂ ਹੁੰਦੀ ।",
        english: "If only there were no wars in the world.",
        source: Source::Tatoeba {
            id: 3788502,
            author: "RadiumCat",
        },
    },
    Sample {
        script: "Gujarati",
        language: "Gujarati",
        text: "તેણે પોતાના ભાઈને બચાવવા લોહી આપ્યું",
        english: "He gave blood in order to save his brother.",
        source: Source::Tatoeba {
            id: 6171980,
            author: "Rav",
        },
    },
    Sample {
        script: "Tamil",
        language: "Tamil",
        text: "வயோதிகர்களிடம் அன்பாக இரு",
        english: "Be kind to old people.",
        source: Source::Tatoeba {
            id: 4157840,
            author: "Singaravelu",
        },
    },
    Sample {
        script: "Telugu",
        language: "Telugu",
        text: "నన్ను సహాయం అడగడానికి ఏం సందేహ పడొద్దు",
        english: "Don't hesitate to ask me for help.",
        source: Source::Tatoeba {
            id: 7204209,
            author: "bharath",
        },
    },
    Sample {
        script: "Kannada",
        language: "Kannada",
        text: "ನಿಮ್ಮನ್ನು ಸಹಾಯ ಮಾಡುವುದಕ್ಕೆ ಆಶಿಸುತ್ತೇನೆ.",
        english: "I only wish to help you.",
        source: Source::Tatoeba {
            id: 4775511,
            author: "legalghost",
        },
    },
    Sample {
        script: "Malayalam",
        language: "Malayalam",
        text: "ദൈവത്തിന് മുമ്പിൽ എല്ലാ മനുഷ്യരും തുല്യരാണ്.",
        english: "All men are equal before God.",
        source: Source::Tatoeba {
            id: 820037,
            author: "jjrodz",
        },
    },
    Sample {
        script: "Sinhala",
        language: "Sinhala",
        text: "මම ඔහුට උදවු කරමි.",
        english: "I help him.",
        source: Source::Tatoeba {
            id: 2986370,
            author: "Matalekalum",
        },
    },
    Sample {
        script: "Thai",
        language: "Thai",
        text: "เพื่อนบ้านของฉันทุกคนเป็นมิตรมาก",
        english: "All my neighbors are very friendly.",
        source: Source::Tatoeba {
            id: 10692565,
            author: "Somsak",
        },
    },
    Sample {
        script: "Lao",
        language: "Lao",
        text: "ພວກເຮົາຊິລົມກັນມື້ແລງ.",
        english: "We talk to each other in the evening.",
        source: Source::Tatoeba {
            id: 8983142,
            author: "Analu_Kalaka",
        },
    },
    Sample {
        script: "Tibetan",
        language: "Tibetan",
        text: "༄༅།།ལོ་གསར་ལ་བཀྲ་ཤིས་བདེ་ལེགས་ཞུ།",
        english: "Happy New Year!",
        source: Source::Tatoeba {
            id: 8858110,
            author: "iiujik",
        },
    },
    Sample {
        script: "Myanmar",
        language: "Burmese",
        text: "ငါကသူ့ရဲ့ကြင်နာမှုကို လေးလေးနက်နက် ခံစားခဲ့တယ်။",
        english: "His kindness touched my heart.",
        source: Source::Tatoeba {
            id: 10630792,
            author: "zawtunlatt",
        },
    },
    Sample {
        script: "Georgian",
        language: "Georgian",
        text: "ყველა ადამიანი ძმაა.",
        english: "All men are brothers.",
        source: Source::Tatoeba {
            id: 13673594,
            author: "ninefi",
        },
    },
    Sample {
        script: "Ethiopic",
        language: "Amharic",
        text: "እህቶቼ ስለ ሳይንስ ማውራት ይወዳሉ።",
        english: "My sisters love to talk about science.",
        source: Source::Tatoeba {
            id: 12975503,
            author: "abiniz",
        },
    },
    Sample {
        script: "Khmer",
        language: "Khmer",
        text: "ចូលធ្វើអំពើល្អទៅអ្នកទាំងនោះដែលស្អប់អ្នក ។",
        english: "Do good to those who hate you.",
        source: Source::Tatoeba {
            id: 4568037,
            author: "angkorsovannnaga",
        },
    },
    Sample {
        script: "Hiragana",
        language: "Japanese",
        text: "みなさん、こんにちは！",
        english: "Hello, everyone!",
        source: Source::Tatoeba {
            id: 13259050,
            author: "atitarev",
        },
    },
    Sample {
        script: "Katakana",
        language: "Japanese",
        text: "ボストンの人達はとても親切です。",
        english: "The people in Boston are very friendly.",
        source: Source::Tatoeba {
            id: 7704527,
            author: "leafjensen",
        },
    },
    Sample {
        script: "Hangul",
        language: "Korean",
        text: "사람들은 평화를 원합니다.",
        english: "People want peace.",
        source: Source::Tatoeba {
            id: 13187104,
            author: "atitarev",
        },
    },
    Sample {
        script: "Han",
        language: "Chinese",
        text: "我们应该互相帮助。",
        english: "We should help each other.",
        source: Source::Tatoeba {
            id: 3541780,
            author: "trieuho",
        },
    },
    // provisional: written for vtium
    Sample {
        script: "Braille",
        language: "English, in uncontracted Unified English Braille",
        text: "⠠⠃⠑ ⠅⠊⠝⠙ ⠞⠕ ⠕⠝⠑ ⠁⠝⠕⠞⠓⠑⠗⠲",
        english: "Be kind to one another.",
        source: Source::Provisional,
    },
];
