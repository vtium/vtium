//! Short lines for comparing terminal fonts. The caller chooses a card
//! and keeps the characters the highlighted face can render.

/// A font property the Fonts tab can show in a sample.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Attribute {
    Bitmap,
    Outline,
    Monospaced,
    Proportional,
    NerdFonts,
    Powerline,
    ColorEmoji,
    BoxDrawing,
    Legacy,
}

/// A common terminal sample for comparing different faces.
pub fn terminal() -> &'static [&'static str] {
    &[
        "$ grep -n main *.rs",
        "main.rs:8:fn main() {",
        "0OQ 1Il| 2Z 5S 8B rn m",
        "┌─┬─┐ ├─┼─┤ └─┴─┘ ░▒▓█",
        "╔═╦═╗ ╠═╬═╣ ╚═╩═╝ ▀▄▌▐",
        "←↑→↓ ±÷≈ ≤≥ √∞ αβπ ΣΩ",
        r"[] {} () <> != /= \ | ~",
        "0123456789 00:59 23:45",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        "abcdefghijklmnopqrstuvwxyz",
        "ÇüéâäàåçêëèïîìÄÅ ÉæÆôöòûù",
    ]
}

/// Lines that exercise the property the person chose.
pub fn attribute(a: Attribute) -> &'static [&'static str] {
    use Attribute::*;
    match a {
        Bitmap => &[
            "█▀█ ▄▀▄ █▄█ ▀▄▀ ▌▐ ░▒▓█",
            r"\/ XY MW # % 8 @ 0OQ",
            "┌─┬─┐ ╔═╦═╗ ╱╲╳ ▖▘▝▗",
            "└─┴─┘ ╚═╩═╝ ▙▛▜▟ ▚▞",
        ],
        Outline => &[
            "OoQq CcGg Ss8 & @ %",
            "AV WA To Ta fi fl ffi",
            "Hnho agpqy fj Áé Çü ÑÅ",
            "0O 1Il| 6b 9g rn m cl d",
        ],
        Monospaced => &[
            "|iiii|1111|....|    |",
            "|WWWW|8888|####|====|",
            "|mmmm|0000|>>>>|----|",
            "|1234|5678|90AB|CDEF|",
        ],
        Proportional => &[
            "iiii llll .... 1111",
            "WWWW MMMM @@@@ 8888",
            "AV VA WA LT To Te Yo",
            "minimum maximum office",
        ],
        NerdFonts => &[
            "\u{f015} home  \u{f07b} src  gjpqy",
            "\u{f120} \u{f07b} \u{f15b} \u{f013} \u{f002} \u{f126} \u{f0e7}",
            "\u{e5fa} \u{e606} \u{e620} \u{e700} \u{e725} \u{e7a8}",
            "\u{ea60} \u{ea61} \u{ea7b} \u{eb03} \u{ebca}",
        ],
        Powerline => &[
            "vt \u{e0b0} src \u{e0b0} \u{e0b1} \u{e0b2} ok",
            "\u{e0b0}\u{e0b1} src \u{e0b3}\u{e0b2}",
            "\u{e0a0} main \u{e0b0} ~/src \u{e0b0} $",
            "\u{e0a2} \u{e0b1} 12:34 \u{e0b3} \u{e0a1} 42",
        ],
        ColorEmoji => &[
            "😀 😅 😍 😎 🤔 😴",
            "🍎 🍊 🍋 🍏 🍇 🍒",
            "🌍 🌈 🔥 💡 🚀 🎨",
            "🐈 🐕 🦊 🐸 🐙 🦋",
        ],
        BoxDrawing => &[
            "┌──┬──┐ ▀▄█ ││ ╔══╦══╗",
            "│  │  │ ███ ││ ╠══╬══╣",
            "└──┴──┘ ▄▀█ ││ ╚══╩══╝",
            "╭───╮ ┏━━━┓ ╪╫ ┿╂ ╳",
            "╰───╯ ┗━━━┛ ╞╡ ╟╢ ╱╲",
        ],
        Legacy => &[
            "🬀🬁🬂🬃🬄🬅🬆🬇🬈🬉🬊🬋🬌🬍🬎",
            "🬏🬐🬑🬒🬓🬔🬕🬖🬗🬘🬙🬚🬛🬜🬝",
            "🬞🬟🬠🬡🬢🬣🬤🬥🬦🬧🬨🬩🬪🬫🬬",
            "🬭🬮🬯🬰🬱🬲🬳🬴🬵🬶🬷🬸🬹🬺🬻",
            "🯰🯱🯲🯳🯴🯵🯶🯷🯸🯹",
            "\u{1cd00}\u{1cd01}\u{1cd02}\u{1cd03}\u{1cd04}\u{1cd05}\u{1cd06}\u{1cd07}",
        ],
    }
}

/// Letters and symbols for the writing systems the font helper recognizes.
/// For other scripts the caller samples the face's own character map.
pub fn alphabet(script: &str) -> &'static [&'static str] {
    match script {
        "Latin" => &[
            "Aa Bb Cc Dd Ee Ff Gg Hh Ii",
            "Jj Kk Ll Mm Nn Oo Pp Qq Rr",
            "Ss Tt Uu Vv Ww Xx Yy Zz",
            "ÀÁÂÃÄÅ ÆÇ ÉÈÊË ÌÍÎÏ",
            "ñóôõöø œß üùúû łšž ýÿ",
        ],
        // The short phrase also appears in the Greek VT test, from UDHR Article 1.
        "Greek" => &[
            "ελεύθεροι και ίσοι",
            "Αα Ββ Γγ Δδ Εε Ζζ Ηη Θθ",
            "Ιι Κκ Λλ Μμ Νν Ξξ Οο Ππ",
            "Ρρ Σσς Ττ Υυ Φφ Χχ Ψψ Ωω",
            "Άά Έέ Ήή Ίί Όό Ύύ Ώώ",
            "Ϊϊ Ϋϋ ΐ ΰ φως ήλιος",
            "Αθήνα Θεσσαλονίκη Κρήτη",
        ],
        "Cyrillic" => &[
            "Аа Бб Вв Гг Дд Ее Ёё Жж",
            "Зз Ии Йй Кк Лл Мм Нн Оо",
            "Пп Рр Сс Тт Уу Фф Хх Цц",
            "Чч Шш Щщ Ъъ Ыы Ьь Ээ Юю Яя",
            "Ґґ Єє Іі Її Ўў Ђђ Љљ Њњ",
        ],
        "Armenian" => &[
            "ԱԲԳԴԵԶԷԸԹ ԺԻԼԽԾԿՀՁՂ",
            "ՃՄՅՆՇՈՉՊՋ ՌՍՎՏՐՑՒՓՔ ՕՖ",
            "աբգդեզէըթ ժիլխծկհձղ",
            "ճմյնշոչպջ ռսվտրցւփք ևօֆ",
        ],
        "Hebrew" => &["אבגדהוזחט יכלמנסעפצ קרשת", "כך מם נן פף צץ"],
        "Arabic" => &[
            "ا ب ت ث ج ح خ د ذ ر ز",
            "س ش ص ض ط ظ ع غ ف ق",
            "ك ل م ن ه و ي ء أ إ آ ة ى",
            "٠١٢٣٤٥٦٧٨٩",
        ],
        "Devanagari" => &[
            "अआइईउऊऋ एऐओऔ",
            "कखगघङ चछजझञ टठडढण",
            "तथदधन पफबभम यरलव शषसह",
            "०१२३४५६७८९",
        ],
        "Bengali" => &[
            "অআইঈউঊঋ এঐওঔ",
            "কখগঘঙ চছজঝঞ টঠডঢণ",
            "তথদধন পফবভম যরল শষসহ",
            "০১২৩৪৫৬৭৮৯",
        ],
        "Gurmukhi" => &[
            "ੳਅੲ ਸਹ",
            "ਕਖਗਘਙ ਚਛਜਝਞ ਟਠਡਢਣ",
            "ਤਥਦਧਨ ਪਫਬਭਮ ਯਰਲਵੜ",
            "੦੧੨੩੪੫੬੭੮੯",
        ],
        "Gujarati" => &[
            "અઆઇઈઉઊઋ એઐઓઔ",
            "કખગઘઙ ચછજઝઞ ટઠડઢણ",
            "તથદધન પફબભમ યરલવ શષસહળ",
            "૦૧૨૩૪૫૬૭૮૯",
        ],
        "Tamil" => &[
            "அஆஇஈஉஊ எஏஐ ஒஓஔ ஃ",
            "கங சஞ டண தந பம றன",
            "யரலவ ழள",
            "௦௧௨௩௪௫௬௭௮௯",
        ],
        "Telugu" => &[
            "అఆఇఈఉఊఋ ఎఏఐ ఒఓఔ",
            "కఖగఘఙ చఛజఝఞ టఠడఢణ",
            "తథదధన పఫబభమ యరలవ శషసహళ",
            "౦౧౨౩౪౫౬౭౮౯",
        ],
        "Kannada" => &[
            "ಅಆಇಈಉಊಋ ಎಏಐ ಒಓಔ",
            "ಕಖಗಘಙ ಚಛಜಝಞ ಟಠಡಢಣ",
            "ತಥದಧನ ಪಫಬಭಮ ಯರಲವ ಶಷಸಹಳ",
            "೦೧೨೩೪೫೬೭೮೯",
        ],
        "Malayalam" => &[
            "അആഇഈഉഊഋ എഏഐ ഒഓഔ",
            "കഖഗഘങ ചഛജഝഞ ടഠഡഢണ",
            "തഥദധന പഫബഭമ യരലവ ശഷസഹളഴറ",
            "൦൧൨൩൪൫൬൭൮൯",
        ],
        "Sinhala" => &[
            "අආඇඈඉඊඋඌ එඒඓ ඔඕඖ",
            "කඛගඝඞ චඡජඣඤ ටඨඩඪණ",
            "තථදධන පඵබභම යරලව ශෂසහළෆ",
        ],
        "Thai" => &[
            "กขฃคฅฆง จฉชซฌญ",
            "ฎฏฐฑฒณ ดตถทธน",
            "บปผฝพฟภม ยรลวศษสหฬอฮ",
            "๐๑๒๓๔๕๖๗๘๙",
        ],
        "Lao" => &["ກຂຄງ ຈສຊຍ ດຕຖທນ", "ບປຜຝພຟມ ຢຣລວຫອຮ", "໐໑໒໓໔໕໖໗໘໙"],
        "Tibetan" => &["ཀཁགང ཅཆཇཉ ཏཐདན པཕབམ", "ཙཚཛཝ ཞཟའཡ རལཤས ཧཨ", "༠༡༢༣༤༥༦༧༨༩"],
        "Myanmar" => &["ကခဂဃင စဆဇဈည ဋဌဍဎဏ", "တထဒဓန ပဖဗဘမ ယရလဝ သဟဠအ", "၀၁၂၃၄၅၆၇၈၉"],
        "Georgian" => &[
            "აბგდევზთი კლმნოპჟრ",
            "სტუფქღყშ ჩცძწჭხჯჰ",
            "ᲐᲑᲒᲓᲔᲕᲖᲗᲘ ᲙᲚᲛᲜᲝᲞᲟᲠ",
        ],
        "Ethiopic" => &[
            "ሀሁሂሃሄህሆ ለሉሊላሌልሎ",
            "ሐሑሒሓሔሕሖ መሙሚማሜምሞ",
            "ሠሡሢሣሤሥሦ ረሩሪራሬርሮ",
            "፩፪፫፬፭፮፯፰፱፲",
        ],
        "Khmer" => &["កខគឃង ចឆជឈញ ដឋឌឍណ", "តថទធន បផពភម យរលវ សហឡអ", "០១២៣៤៥៦៧៨៩"],
        "Hiragana" => &[
            "あいうえお かきくけこ",
            "さしすせそ たちつてと",
            "なにぬねの はひふへほ",
            "まみむめも やゆよ",
            "らりるれろ わをん",
            "がぎぐげご ぱぴぷぺぽ",
        ],
        "Katakana" => &[
            "アイウエオ カキクケコ",
            "サシスセソ タチツテト",
            "ナニヌネノ ハヒフヘホ",
            "マミムメモ ヤユヨ",
            "ラリルレロ ワヲン",
            "ガギグゲゴ パピプペポ",
        ],
        "Hangul" => &[
            "가나다라마바사 아자차카타파하",
            "한글 서울 부산 제주",
            "ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ",
            "ㅏㅑㅓㅕㅗㅛㅜㅠㅡㅣ",
        ],
        "Han" => &[
            "日月火水木金土 山川田",
            "一二三四五六七八九十",
            "天地人 風雨雪 花鳥魚",
            "汉字 漢字 国國 门門 车車",
        ],
        "CJK" => &[
            "日月山川 漢字 汉字 한글",
            "あいうえお アイウエオ",
            "가나다라 一二三四五",
            "ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ",
        ],
        "Braille" => &[
            "⠁⠃⠉⠙⠑⠋⠛⠓⠊⠚ ⠅⠇⠍⠝⠕⠏⠟⠗⠎⠞",
            "⠥⠧⠺⠭⠽⠵ ⠁⠂⠄⡀⠈⠐⠠⢀",
            "⣀⣤⣶⣿⣶⣤⣀ ⡇⣇⣧⣷⣿⣾⣼⣸⢸",
        ],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_writing_system_has_a_sample_even_without_sentences() {
        for script in crate::SAMPLES
            .iter()
            .map(|s| s.script)
            .chain(["Latin", "Greek", "Cyrillic", "CJK"])
        {
            assert!(!alphabet(script).is_empty(), "{script}");
        }
        assert!(
            "ΩωςάΆ"
                .chars()
                .all(|c| alphabet("Greek").iter().any(|line| line.contains(c)))
        );
        assert!(alphabet("Other").is_empty());
    }

    #[test]
    fn the_terminal_and_specialist_cards_show_distinctive_characters() {
        let contains =
            |lines: &[&str], sample: char| lines.iter().any(|line| line.contains(sample));
        for c in ['$', '0', 'O', '┼', '▓'] {
            assert!(contains(terminal(), c), "{c}");
        }
        for (feature, c) in [
            (Attribute::Bitmap, '█'),
            (Attribute::Outline, 'Q'),
            (Attribute::Monospaced, '|'),
            (Attribute::Proportional, 'W'),
            (Attribute::NerdFonts, '\u{f120}'),
            (Attribute::Powerline, '\u{e0b0}'),
            (Attribute::ColorEmoji, '😀'),
            (Attribute::BoxDrawing, '╬'),
            (Attribute::Legacy, '\u{1fb00}'),
        ] {
            assert!(contains(attribute(feature), c), "{feature:?}");
        }
    }
}
