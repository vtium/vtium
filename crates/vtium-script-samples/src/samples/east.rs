//! The sentences of the scripts of Japan, Korea and China. `NOTICE` beside
//! `Cargo.toml` gives each one's source, author and licence.

use crate::{Sentence, Source};

/// The Japanese sentences of the Hiragana card.
pub(super) const HIRAGANA: [Sentence; 10] = [
    Sentence {
        text: "みなさん、こんにちは！",
        english: "Hello, everyone!",
        source: Source::Tatoeba {
            id: 13259050,
            author: "atitarev",
        },
    },
    Sentence {
        text: "おはようございます！",
        english: "Good morning!",
        source: Source::Tatoeba {
            id: 1576172,
            author: "elencw",
        },
    },
    Sentence {
        text: "みんな、ありがとう。",
        english: "Thanks, everyone.",
        source: Source::Tatoeba {
            id: 9997289,
            author: "small_snow",
        },
    },
    Sentence {
        text: "いつもありがとう。",
        english: "Thanks, as always.",
        source: Source::Tatoeba {
            id: 9466572,
            author: "small_snow",
        },
    },
    Sentence {
        text: "どれもおいしいよ。",
        english: "Everything tastes good.",
        source: Source::Tatoeba {
            id: 11574172,
            author: "bunbuku",
        },
    },
    Sentence {
        text: "みんなよくやった。",
        english: "All of you did good work.",
        source: Source::Tatoeba {
            id: 2446678,
            author: "tommy_san",
        },
    },
    Sentence {
        text: "ありがとう。では、またね。",
        english: "Thanks. See you next time.",
        source: Source::Tatoeba {
            id: 1578930,
            author: "Bah_Dure",
        },
    },
    Sentence {
        text: "「ただいま」「おかえり」",
        english: "\"I'm back.\" \"Welcome back.\"",
        source: Source::Tatoeba {
            id: 11455424,
            author: "small_snow",
        },
    },
    Sentence {
        text: "「ありがとう」「どういたしまして」",
        english: "\"Thanks.\" \"My pleasure.\"",
        source: Source::Tatoeba {
            id: 5278,
            author: "bunbuku",
        },
    },
    Sentence {
        text: "あけましておめでとうございます。",
        english: "Happy New Year!",
        source: Source::Tatoeba {
            id: 347403,
            author: "grantortino",
        },
    },
];

/// The Japanese sentences of the Katakana card.
pub(super) const KATAKANA: [Sentence; 10] = [
    Sentence {
        text: "ボストンの人達はとても親切です。",
        english: "The people in Boston are very friendly.",
        source: Source::Tatoeba {
            id: 7704527,
            author: "leafjensen",
        },
    },
    Sentence {
        text: "ドイツって、きれいね。",
        english: "Germany is beautiful.",
        source: Source::Tatoeba {
            id: 11569769,
            author: "small_snow",
        },
    },
    Sentence {
        text: "ようこそ、フランスへ！",
        english: "Welcome to France!",
        source: Source::Tatoeba {
            id: 10513256,
            author: "small_snow",
        },
    },
    Sentence {
        text: "オレンジジュースをください。",
        english: "I'd like orange juice.",
        source: Source::Tatoeba {
            id: 227433,
            author: "small_snow",
        },
    },
    Sentence {
        text: "チョコレートほしい？",
        english: "Do you want some chocolate?",
        source: Source::Tatoeba {
            id: 8026853,
            author: "Ninja",
        },
    },
    Sentence {
        text: "カップケーキはいかが？",
        english: "Would you like a cupcake?",
        source: Source::Tatoeba {
            id: 9980041,
            author: "small_snow",
        },
    },
    Sentence {
        text: "あなたはピアノをやるそうですね。",
        english: "I hear that you play the piano.",
        source: Source::Tatoeba {
            id: 232414,
            author: "bunbuku",
        },
    },
    Sentence {
        text: "ミネラルウォーターありますか？",
        english: "Do you have mineral water?",
        source: Source::Tatoeba {
            id: 10198512,
            author: "small_snow",
        },
    },
    Sentence {
        text: "レストランはどこですか？",
        english: "Where is the restaurant?",
        source: Source::Tatoeba {
            id: 5070677,
            author: "999yudai",
        },
    },
    Sentence {
        text: "ホットチョコレートはいかが？",
        english: "How about some hot chocolate?",
        source: Source::Tatoeba {
            id: 9777064,
            author: "small_snow",
        },
    },
];

/// The Korean sentences of the Hangul card.
pub(super) const HANGUL: [Sentence; 10] = [
    Sentence {
        text: "사람들은 평화를 원합니다.",
        english: "People want peace.",
        source: Source::Tatoeba {
            id: 13187104,
            author: "atitarev",
        },
    },
    Sentence {
        text: "오늘은 날씨가 좋다.",
        english: "The weather is good today.",
        source: Source::Tatoeba {
            id: 11106183,
            author: "intertime",
        },
    },
    Sentence {
        text: "봄은 좋은 계절이에요.",
        english: "Spring is a good season.",
        source: Source::Tatoeba {
            id: 13105958,
            author: "enchanted",
        },
    },
    Sentence {
        text: "나는 새로운 사람들을 만나는 것을 좋아한다.",
        english: "I love meeting new people.",
        source: Source::Tatoeba {
            id: 7965202,
            author: "EstasKorea",
        },
    },
    Sentence {
        text: "어제는 좋은 날이었다.",
        english: "Yesterday was a good day.",
        source: Source::Tatoeba {
            id: 3718338,
            author: "Queserasera",
        },
    },
    Sentence {
        text: "다들 그 꽃을 좋아합니다.",
        english: "Everybody likes that flower.",
        source: Source::Tatoeba {
            id: 12401373,
            author: "gratified3539",
        },
    },
    Sentence {
        text: "우리는 가족같이 친해요.",
        english: "We are close like family.",
        source: Source::Tatoeba {
            id: 13187810,
            author: "atitarev",
        },
    },
    Sentence {
        text: "난 내 집이 좋아.",
        english: "I love my home.",
        source: Source::Tatoeba {
            id: 2110851,
            author: "JanAson",
        },
    },
    Sentence {
        text: "물이 따뜻하다.",
        english: "The water is warm.",
        source: Source::Tatoeba {
            id: 11105978,
            author: "intertime",
        },
    },
    Sentence {
        text: "난 널 내일 도와줄 수 있어.",
        english: "I can help you tomorrow.",
        source: Source::Tatoeba {
            id: 8410359,
            author: "Eunhee",
        },
    },
];

/// The Chinese sentences of the Han card.
pub(super) const HAN: [Sentence; 12] = [
    Sentence {
        text: "我们应该互相帮助。",
        english: "We should help each other.",
        source: Source::Tatoeba {
            id: 3541780,
            author: "trieuho",
        },
    },
    Sentence {
        text: "我家附近有个漂亮的公园。",
        english: "There is a beautiful park near my home.",
        source: Source::Tatoeba {
            id: 333150,
            author: "fucongcong",
        },
    },
    Sentence {
        text: "天空飘的云很美。",
        english: "The clouds floating in the sky are beautiful.",
        source: Source::Tatoeba {
            id: 348579,
            author: "zhouj1955",
        },
    },
    Sentence {
        text: "今天天气好像不错。",
        english: "The weather looks good today.",
        source: Source::Tatoeba {
            id: 10038369,
            author: "GlossaMatik",
        },
    },
    Sentence {
        text: "谢谢你的花！",
        english: "Thank you for the flowers!",
        source: Source::Tatoeba {
            id: 5624923,
            author: "verdastelo9604",
        },
    },
    Sentence {
        text: "我今天好开心啊。",
        english: "I'm really happy today.",
        source: Source::Tatoeba {
            id: 10021295,
            author: "GlossaMatik",
        },
    },
    Sentence {
        text: "今晚的月色真美呢。",
        english: "The moon looks beautiful tonight.",
        source: Source::Tatoeba {
            id: 13908658,
            author: "jan_OkulaJu",
        },
    },
    Sentence {
        text: "要多喝水喔！",
        english: "Drink a lot of water!",
        source: Source::Tatoeba {
            id: 12624131,
            author: "LeeSooHa",
        },
    },
    Sentence {
        text: "今天是第一天。",
        english: "Today is the first day.",
        source: Source::Tatoeba {
            id: 13203871,
            author: "1753191944",
        },
    },
    Sentence {
        text: "今天你喝水了吗？",
        english: "Did you drink water today?",
        source: Source::Tatoeba {
            id: 11088077,
            author: "MrJuice",
        },
    },
    Sentence {
        text: "今天天气热吗？",
        english: "Is the weather hot today?",
        source: Source::Tatoeba {
            id: 10765995,
            author: "Orion",
        },
    },
    Sentence {
        text: "天非常暗。",
        english: "The sky is very dark.",
        source: Source::Tatoeba {
            id: 472912,
            author: "fucongcong",
        },
    },
];
