//! The text screens in unifont, and the bytes of the text screens that
//! the outline screens draw again in the test font set. The screens show
//! erases under a pen, wide characters and emoji presentation, ASCII,
//! bold, the palette, reverse video, CJK, box drawing, each underline
//! style, the strike, concealed and blinking text, superscript and
//! subscript, the overline, decoration colors, combining marks, the
//! sprites of block mosaics and of Legacy Computing, and color glyphs from
//! an RGBA strike.
//!
//! References:
//! - ADR-1202 D8: where the lines of a superscript or subscript cell go.
//! - ADR-1302 D5: how wide glyphs, color glyphs and emoji are drawn.

use vtium_term::WidthMethod;

use super::Case;
use crate::draw::{DecoSpec, Decorations, FontKind, Screen, TestFont};

/// The `vs16` screen.
pub(super) const VS16: &[u8] = concat!(
    "a\u{2764}\u{fe0f}b  VS16, wide\r\n",
    "a\u{2764}b  no selector, narrow\r\n",
    "a\u{2764}\u{fe0e}b  VS15, narrow\r\n",
    "\x1b[4ma\u{2764}\u{fe0f}b\x1b[0m  underlined\r\n",
)
.as_bytes();

/// Text, then erases, an insert and a scroll under a pen of bold,
/// underline, strike and a red background.
const ERASE: &[u8] = concat!(
    "line one stays as it is\r\n",
    "line two is erased from here to its end\r\n",
    "line three gets two cells inserted\r\n",
    "line four stays as it is\r\n",
    "line five is erased from here down",
    "\x1b[1;4;9;41m",
    "\x1b[2;13H\x1b[K",
    "\x1b[3;1H\x1b[2@",
    "\x1b[5;19H\x1b[J",
    "\x1b[T",
    "\x1b[0m",
)
.as_bytes();

/// The `wide-deco` screen: wide characters under each
/// underline style and strike, and one written at the last column.
pub(super) const WIDE_DECO: &[u8] = concat!(
    "\x1b[4m日本語\x1b[0m \x1b[4:3m漢字\x1b[0m \x1b[4:4;58:5:196mカタカナ\x1b[0m\r\n",
    "\x1b[4:2m한글\x1b[0m \x1b[4:5m中文\x1b[0m \x1b[9m日本語\x1b[0m\r\n",
    "\x1b[4ma日b本c\x1b[0m\r\n",
    "\x1b[5;48H\x1b[4;9m語\x1b[0m",
)
.as_bytes();

/// The `ascii` screen.
pub(super) const ASCII: &[u8] = concat!(
    "The quick brown fox jumps over the lazy dog.\r\n",
    "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG.\r\n",
    "0123456789 !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~\r\n",
    "iiiiiiii llllllll WWWWWWWW mmmmmmmm\r\n",
    "func main() { return 0; }  // 80x24 \r\n",
)
.as_bytes();

/// The `bold` screen.
const BOLD: &[u8] = concat!(
    "regular \x1b[1mbold\x1b[0m regular\r\n",
    "\x1b[1mThe quick brown fox jumps over\r\n",
    "the lazy dog 0123456789 !@#$%^&*()\x1b[0m\r\n",
    "\x1b[1;31mbold red\x1b[0m \x1b[1;32mbold green\x1b[0m \x1b[1;34mbold blue\x1b[0m\r\n",
)
.as_bytes();

/// The `palette` screen.
pub(super) const PALETTE: &[u8] = concat!(
    "\x1b[40m  \x1b[41m  \x1b[42m  \x1b[43m  \x1b[44m  \x1b[45m  \x1b[46m  \x1b[47m  \x1b[100m  \x1b[101m  \x1b[102m  \x1b[103m  \x1b[104m  \x1b[105m  \x1b[106m  \x1b[107m  \x1b[0m\r\n",
    "\x1b[30mAB\x1b[31mAB\x1b[32mAB\x1b[33mAB\x1b[34mAB\x1b[35mAB\x1b[36mAB\x1b[37mAB\x1b[90mAB\x1b[91mAB\x1b[92mAB\x1b[93mAB\x1b[94mAB\x1b[95mAB\x1b[96mAB\x1b[97mAB\x1b[0m\r\n",
    "\x1b[48;5;16m  \x1b[48;5;52m  \x1b[48;5;88m  \x1b[48;5;124m  \x1b[48;5;160m  \x1b[48;5;196m  \x1b[48;5;202m  \x1b[48;5;214m  \x1b[48;5;226m  \x1b[48;5;154m  \x1b[48;5;46m  \x1b[48;5;48m  \x1b[48;5;51m  \x1b[48;5;27m  \x1b[48;5;21m  \x1b[48;5;129m  \x1b[48;5;232m  \x1b[48;5;244m  \x1b[48;5;255m  \x1b[0m\r\n",
    "\x1b[48;2;255;0;0m  \x1b[48;2;223;32;0m  \x1b[48;2;191;64;0m  \x1b[48;2;159;96;0m  \x1b[48;2;127;128;0m  \x1b[48;2;95;160;0m  \x1b[48;2;63;192;0m  \x1b[48;2;31;224;0m  \x1b[48;2;0;255;0m  \x1b[0m\r\n",
).as_bytes();

/// The `inverse` screen.
pub(super) const INVERSE: &[u8] = concat!(
    "normal \x1b[7minverse\x1b[0m normal\r\n",
    "\x1b[7mWhole line inverted\x1b[0m\r\n",
    "\x1b[31;42mred on green \x1b[7mswapped\x1b[0m\r\n",
    "\x1b[1;7mbold inverse\x1b[0m\r\n",
)
.as_bytes();

/// The `cjk` screen.
pub(super) const CJK: &[u8] = concat!(
    "日本語の端末表示 テスト\r\n",
    "中文字符 漢字 ひらがな カタカナ\r\n",
    "한글 테스트\r\n",
    "ＡＢＣＤ０１２３ abcd 0123\r\n",
    "a日b本c語d\r\n",
    "\x1b[1m日本語 bold\x1b[0m \x1b[7m日本語 inverse\x1b[0m\r\n",
)
.as_bytes();

/// The `box` screen.
pub(super) const BOX: &[u8] = concat!(
    "┌──────┬──────┐ ╔══════╦══════╗\r\n",
    "│ cell │ cell │ ║ cell ║ cell ║\r\n",
    "├──────┼──────┤ ╠══════╬══════╣\r\n",
    "│      │      │ ║      ║      ║\r\n",
    "└──────┴──────┘ ╚══════╩══════╝\r\n",
    "░░▒▒▓▓██ ▀▄▌▐ ▁▂▃▄▅▆▇█ ▏▎▍▌▋▊▉█\r\n",
    "╭─╮ ╰─╯ ┏━┓ ┗━┛ ┃ ╱╲╳\r\n",
)
.as_bytes();

/// The `underline` screen.
pub(super) const UNDERLINE: &[u8] = concat!(
    "\x1b[4mSingle gjpqy\x1b[0m  \x1b[4;58:5:196mSingle gjpqy\x1b[0m\r\n",
    "\x1b[4:2mDouble gjpqy\x1b[0m  \x1b[4:2;58:2::0:200:255mDouble gjpqy\x1b[0m\r\n",
    "\x1b[4:3mCurly  gjpqy\x1b[0m  \x1b[4:3;58:5:46mCurly  gjpqy\x1b[0m\r\n",
    "\x1b[4:4mDotted gjpqy\x1b[0m  \x1b[4:4;58:2::255:128:0mDotted gjpqy\x1b[0m\r\n",
    "\x1b[4:5mDashed gjpqy\x1b[0m  \x1b[4:5;58:5:201mDashed gjpqy\x1b[0m\r\n",
    "\x1b[31;4:3;58:5:226mred, yellow curl\x1b[59m then fg\x1b[0m\r\n",
    "\x1b[44;4mon blue\x1b[0m \x1b[7;4minverse\x1b[0m \x1b[1;4:2mbold double\x1b[0m\r\n",
)
.as_bytes();

/// The `strike` screen.
pub(super) const STRIKE: &[u8] = concat!(
    "\x1b[9mstruck through gjpqy\x1b[0m plain\r\n",
    "\x1b[9;31mred strike\x1b[0m \x1b[9;42mstrike on green\x1b[0m\r\n",
    "\x1b[9;4mstrike and underline\x1b[0m \x1b[9;4:3;58:5:51mcurly too\x1b[0m\r\n",
    "\x1b[1;9mbold struck\x1b[0m \x1b[7;9minverse struck\x1b[0m\r\n",
    "\x1b[9m      \x1b[0m struck spaces\r\n",
)
.as_bytes();

/// The `conceal` screen.
pub(super) const CONCEAL: &[u8] = concat!(
    "\x1b[8msecret\x1b[0m shown after a concealed word\r\n",
    "\x1b[8;4;9;53mlined\x1b[0m its underline, strike and overline hidden\r\n",
    "\x1b[8;41mon red\x1b[0m \x1b[8;7mreversed\x1b[0m \x1b[8;1;3mbold italic\x1b[0m\r\n",
    "password: \x1b[8mhunter2\x1b[28m revealed\x1b[0m\r\n",
)
.as_bytes();

/// The `rapid-blink-` screens: SGR 5 beside SGR 6, alone, both on one
/// word, with colors and lines, reversed, wide and bold, and ended by SGR
/// 25.
const RAPID_BLINK: &[u8] = concat!(
    "\x1b[5mslow\x1b[0m blinks by SGR 5, \x1b[6mfast\x1b[0m by SGR 6\r\n",
    "\x1b[5;6mboth\x1b[0m blinks at SGR 6's phase\r\n",
    "\x1b[6;4;31mred underlined fast\x1b[0m \x1b[6;7mreversed fast\x1b[0m\r\n",
    "\x1b[6m\u{4e2d}\u{6587}\x1b[0m wide \x1b[6;1mbold fast\x1b[25m steady\x1b[0m\r\n",
)
.as_bytes();

/// The `script-unifont` screen: superscript and subscript beside normal
/// text, in formulas, over descenders and accents, wide, in bold, italic,
/// red and reverse, under lines, and on block and line characters; then a
/// superscript and a subscript under each underline style, the strike, the
/// overline and both, and an underline across normal and script cells.
const SCRIPT: &[u8] = concat!(
    "x\x1b[73m2\x1b[75m + y\x1b[73m10\x1b[75m = z  H\x1b[74m2\x1b[75mO  C\x1b[74m6\x1b[75mH\x1b[74m12\x1b[0m\r\n",
    "normal \x1b[73msuperscript\x1b[75m \x1b[74msubscript\x1b[75m normal\r\n",
    "\x1b[73mgjpqy \u{c9}\u{c5}\x1b[75m gjpqy \u{c9}\u{c5} \x1b[74mgjpqy \u{c9}\u{c5}\x1b[0m\r\n",
    "\x1b[73m\u{4e2d}\u{6587}\x1b[75m\u{4e2d}\u{6587}\x1b[74m\u{4e2d}\u{6587}\x1b[0m wide\r\n",
    "\x1b[1;73mbold\x1b[0m \x1b[3;74mitalic\x1b[0m \x1b[31;73mred\x1b[0m \x1b[7;74mreversed\x1b[0m\r\n",
    "\x1b[4;73munder\x1b[0m \x1b[9;74mstruck\x1b[0m \x1b[73m\u{2500}\u{2588}\u{2591}\x1b[74m\u{2500}\u{2588}\u{2591}\x1b[0m blocks\r\n",
    "\x1b[73;4mxy\x1b[4:2mxy\x1b[4:3mxy\x1b[4:4mxy\x1b[4:5mxy\x1b[24;9mxy\x1b[29;53mxy\x1b[9mxy\x1b[0m superscript lines\r\n",
    "\x1b[74;4mxy\x1b[4:2mxy\x1b[4:3mxy\x1b[4:4mxy\x1b[4:5mxy\x1b[24;9mxy\x1b[29;53mxy\x1b[9mxy\x1b[0m subscript lines\r\n",
    "\x1b[4mx\x1b[73m2\x1b[75m+y\x1b[74m2\x1b[75m=z\x1b[73mn\x1b[0m underlined across scripts\r\n",
)
.as_bytes();

/// The `script-source` screen: superscript and subscript beside normal
/// text in a font that the test fonts draw, in formulas, over descenders,
/// in bold, italic, red and reverse, and under lines; then a superscript
/// and a subscript under each line, and an underline across normal and
/// script cells.
const SCRIPT_ASCII: &[u8] = concat!(
    "x\x1b[73m2\x1b[75m + y\x1b[73m10\x1b[75m = z  H\x1b[74m2\x1b[75mO  C\x1b[74m6\x1b[75mH\x1b[74m12\x1b[0m\r\n",
    "normal \x1b[73msuperscript\x1b[75m \x1b[74msubscript\x1b[75m normal\r\n",
    "gjpqy \x1b[73mgjpqy\x1b[75m \x1b[74mgjpqy\x1b[0m\r\n",
    "\x1b[1;73mbold\x1b[0m \x1b[3;74mitalic\x1b[0m \x1b[31;73mred\x1b[0m \x1b[7;74mreversed\x1b[0m\r\n",
    "\x1b[4;73munder\x1b[0m \x1b[9;74mstruck\x1b[0m\r\n",
    "\x1b[73;4mxy\x1b[4:2mxy\x1b[4:3mxy\x1b[4:4mxy\x1b[4:5mxy\x1b[24;9mxy\x1b[29;53mxy\x1b[9mxy\x1b[0m superscript lines\r\n",
    "\x1b[74;4mxy\x1b[4:2mxy\x1b[4:3mxy\x1b[4:4mxy\x1b[4:5mxy\x1b[24;9mxy\x1b[29;53mxy\x1b[9mxy\x1b[0m subscript lines\r\n",
    "\x1b[4mx\x1b[73m2\x1b[75m+y\x1b[74m2\x1b[75m=z\x1b[73mn\x1b[0m underlined across scripts\r\n",
)
.as_bytes();

/// The `overline` screen.
pub(super) const OVERLINE: &[u8] = concat!(
    "\x1b[53moverlined gjpqy \u{c9}\u{c5}\x1b[0m plain\r\n",
    "\x1b[53;31mred over\x1b[0m \x1b[53;42mover on green\x1b[0m\r\n",
    "\x1b[53;4mover and under\x1b[0m \x1b[53;9mover and strike\x1b[0m\r\n",
    "\x1b[1;53mbold over\x1b[0m \x1b[7;53mreversed over\x1b[0m\r\n",
    "\x1b[53m      \x1b[0m overlined spaces\r\n",
    "\x1b[53mtwo rows\x1b[0m\r\n",
    "\x1b[53moverlined\x1b[0m\r\n",
)
.as_bytes();

/// The `deco-config` screen.
/// Also the `deco-force` screen's.
pub(super) const DECO_CONFIG: &[u8] = concat!(
    "\x1b[4mconfigured underline\x1b[0m \x1b[9mconfigured strike\x1b[0m\r\n",
    "\x1b[4:3;58:5:46mSGR 58 green\x1b[0m \x1b[4:4;58:2::255:255:0mSGR 58 yellow\x1b[0m\r\n",
    "\x1b[32;4mgreen text\x1b[0m \x1b[33;9mstruck yellow text\x1b[0m\r\n",
    "\x1b[4:2;9mdouble and strike\x1b[0m\r\n",
)
.as_bytes();

/// The `combining` screen.
pub(super) const COMBINING: &[u8] = concat!(
    "precomposed: é ã ñ\r\n",
    "decomposed:  e\u{301} a\u{303}\u{300} n\u{308}\r\n",
    "in words: cafe\u{301} na\u{303}\u{300}o n\u{308}ice\r\n",
    "\x1b[4mu\u{308}nderlined e\u{301}\x1b[0m \x1b[9mstruck a\u{303}\u{300}\x1b[0m\r\n",
    "bold: \x1b[1me\u{301} a\u{303}\u{300} n\u{308}\x1b[0m\r\n",
)
.as_bytes();

/// The `mosaic` screen.
pub(super) const MOSAIC: &[u8] = concat!(
    "braille ⠀⠁⠂⠃⠄⠅⠆⠇⠈⠉⠊⠋⠌⠍⠎⠏⠐⠑⠒⠓⠔⠕⠖⠗⠘⠙⠚⠛⠜⠝⠞⠟⠠⠡⠢⠣⠤⠥⠦⠧⠨⠩⠪⠫⠬⠭⠮⠯⠰⠱⠲⠳⠴⠵⠶⠷⠸⠹⠺⠻⠼⠽⠾⠿\r\n",
    "        ⡀⡁⡂⡃⡄⡅⡆⡇⡈⡉⡊⡋⡌⡍⡎⡏⡐⡑⡒⡓⡔⡕⡖⡗⡘⡙⡚⡛⡜⡝⡞⡟⡠⡡⡢⡣⡤⡥⡦⡧⡨⡩⡪⡫⡬⡭⡮⡯⡰⡱⡲⡳⡴⡵⡶⡷⡸⡹⡺⡻⡼⡽⡾⡿\r\n",
    "        ⢀⢁⢂⢃⢄⢅⢆⢇⢈⢉⢊⢋⢌⢍⢎⢏⢐⢑⢒⢓⢔⢕⢖⢗⢘⢙⢚⢛⢜⢝⢞⢟⢠⢡⢢⢣⢤⢥⢦⢧⢨⢩⢪⢫⢬⢭⢮⢯⢰⢱⢲⢳⢴⢵⢶⢷⢸⢹⢺⢻⢼⢽⢾⢿\r\n",
    "        ⣀⣁⣂⣃⣄⣅⣆⣇⣈⣉⣊⣋⣌⣍⣎⣏⣐⣑⣒⣓⣔⣕⣖⣗⣘⣙⣚⣛⣜⣝⣞⣟⣠⣡⣢⣣⣤⣥⣦⣧⣨⣩⣪⣫⣬⣭⣮⣯⣰⣱⣲⣳⣴⣵⣶⣷⣸⣹⣺⣻⣼⣽⣾⣿\r\n",
    "sextants🬀🬁🬂🬃🬄🬅🬆🬇🬈🬉🬊🬋🬌🬍🬎🬏🬐🬑🬒🬓🬔🬕🬖🬗🬘🬙🬚🬛🬜🬝🬞🬟🬠🬡🬢🬣🬤🬥🬦🬧🬨🬩🬪🬫🬬🬭🬮🬯🬰🬱🬲🬳🬴🬵🬶🬷🬸🬹🬺🬻\r\n",
    "octants 𜴀𜴁𜴂𜴃𜴄𜴅𜴆𜴇𜴈𜴉𜴊𜴋𜴌𜴍𜴎𜴏𜴐𜴑𜴒𜴓𜴔𜴕𜴖𜴗𜴘𜴙𜴚𜴛𜴜𜴝𜴞𜴟𜴠𜴡𜴢𜴣𜴤𜴥𜴦𜴧𜴨𜴩𜴪𜴫𜴬𜴭𜴮𜴯𜴰𜴱𜴲𜴳𜴴𜴵𜴶𜴷𜴸𜴹𜴺𜴻𜴼𜴽𜴾𜴿\r\n",
    "        𜵀𜵁𜵂𜵃𜵄𜵅𜵆𜵇𜵈𜵉𜵊𜵋𜵌𜵍𜵎𜵏𜵐𜵑𜵒𜵓𜵔𜵕𜵖𜵗𜵘𜵙𜵚𜵛𜵜𜵝𜵞𜵟𜵠𜵡𜵢𜵣𜵤𜵥𜵦𜵧𜵨𜵩𜵪𜵫𜵬𜵭𜵮𜵯𜵰𜵱𜵲𜵳𜵴𜵵𜵶𜵷𜵸𜵹𜵺𜵻𜵼𜵽𜵾𜵿\r\n",
    "        𜶀𜶁𜶂𜶃𜶄𜶅𜶆𜶇𜶈𜶉𜶊𜶋𜶌𜶍𜶎𜶏𜶐𜶑𜶒𜶓𜶔𜶕𜶖𜶗𜶘𜶙𜶚𜶛𜶜𜶝𜶞𜶟𜶠𜶡𜶢𜶣𜶤𜶥𜶦𜶧𜶨𜶩𜶪𜶫𜶬𜶭𜶮𜶯𜶰𜶱𜶲𜶳𜶴𜶵𜶶𜶷𜶸𜶹𜶺𜶻𜶼𜶽𜶾𜶿\r\n",
    "        𜷀𜷁𜷂𜷃𜷄𜷅𜷆𜷇𜷈𜷉𜷊𜷋𜷌𜷍𜷎𜷏𜷐𜷑𜷒𜷓𜷔𜷕𜷖𜷗𜷘𜷙𜷚𜷛𜷜𜷝𜷞𜷟𜷠𜷡𜷢𜷣𜷤𜷥\r\n",
    "\r\n",
    "🬗🬗🬗🬗🬗🬗🬗🬗 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿ ⠀⡠⠔⠉⠉⠑⠤⡀⠀⠀⠀⠀⠀⠀⠀⠀ 🬭🬭🬭🬭 𜷋𜷋𜷋𜷋\r\n",
    "🬤🬤🬤🬤🬤🬤🬤🬤 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿ ⠜⠀⠀⠀⠀⠀⠀⠈⢢⠀⠀⠀⠀⠀⠀⢀ 🬰🬰🬰🬰 𜷒𜷒𜷒𜷒\r\n",
    "🬗🬗🬗🬗🬗🬗🬗🬗 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿ ⠀⠀⠀⠀⠀⠀⠀⠀⠀⠑⠢⣀⣀⡠⠒⠁ 🬂🬂🬂🬂 𜴂𜴂𜴂𜴂\r\n",
    "\r\n",
    "\x1b[33;44m🬗🬗🬗🬗🬗🬗🬗🬗 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿\r\n",
    "🬤🬤🬤🬤🬤🬤🬤🬤 𜶉𜶉𜶉𜶉𜶉𜶉𜶉𜶉 ⣿⣿⣿⣿⣿⣿⣿⣿\x1b[0m",
)
.as_bytes();

/// The `legacy` screens: every block shape of Symbols for Legacy
/// Computing and its Supplement that vtium-font draws as a sprite, in
/// codepoint order; then shapes that join across cells and rows: chained
/// diamonds of light diagonals, the checker board fill beside its
/// inverse, the two diagonal fills side by side, circles of quarters and
/// of halves, staircases of
/// eighth blocks, and patterns of the one quarter blocks; then the
/// diamonds, fills and circles in yellow on blue.
pub(super) const LEGACY: &[u8] = concat!(
    "legacy  🬼🬽🬾🬿🭀🭁🭂🭃🭄🭅🭆🭇🭈🭉🭊🭋🭌🭍🭎🭏🭐🭑🭒🭓🭔🭕🭖🭗🭘🭙🭚🭛🭜🭝🭞🭟🭠🭡🭢🭣🭤🭥🭦🭧🭨🭩🭪🭫🭬🭭🭮🭯🭰🭱🭲🭳🭴🭵🭶🭷🭸🭹🭺🭻\r\n",
    "        🭼🭽🭾🭿🮀🮁🮂🮃🮄🮅🮆🮇🮈🮉🮊🮋🮌🮍🮎🮏🮐🮑🮒🮔🮕🮖🮗🮘🮙🮚🮛🮜🮝🮞🮟🮠🮡🮢🮣🮤🮥🮦🮧🮨🮩🮪🮫🮬🮭🮮🮯\r\n",
    "        🮽🮾🮿🯎🯏🯐🯑🯒🯓🯔🯕🯖🯗🯘🯙🯚🯛🯜🯝🯞🯟🯠🯡🯢🯣🯤🯥🯦🯧🯨🯩🯪🯫🯬🯭🯮🯯\r\n",
    "quarters𜺠𜺡𜺢𜺣𜺤𜺥𜺦𜺧𜺨𜺩𜺪𜺫𜺬𜺭𜺮𜺯\r\n",
    "\r\n",
    "🮣🮢🮣🮢🮣🮢🮣🮢 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 🯮🯭 🯩🯫 🯪 ▔🭶🭷🭸🭹🭺🭻▁\r\n",
    "🮡🮠🮡🮠🮡🮠🮡🮠 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 🯬🯯 🯩🯫 🯨 ▁🭻🭺🭹🭸🭷🭶▔\r\n",
    "🮣🮢🮣🮢🮣🮢🮣🮢 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 ▏🭰🭱🭲🭳🭴🭵▕ 𜺨𜺬 𜺣𜺠\r\n",
    "🮡🮠🮡🮠🮡🮠🮡🮠 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 ▕🭵🭴🭳🭲🭱🭰▏ 𜺣𜺠 𜺨𜺬\r\n",
    "\r\n",
    "\x1b[33;44m🮣🮢🮣🮢🮣🮢🮣🮢 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 🯮🯭 🯩🯫\r\n",
    "🮡🮠🮡🮠🮡🮠🮡🮠 🮕🮕🮕🮕🮖🮖🮖🮖 🮘🮘🮘🮘🮙🮙🮙🮙 🯬🯯 🯩🯫\x1b[0m",
)
.as_bytes();

const LEGACY_UNIFONT_DESC: &str = "Every block shape of Symbols for Legacy Computing and its Supplement that vtium draws as a sprite, in codepoint order: U+1FB3C to U+1FB92, U+1FB94 to U+1FBAF, U+1FBBD to U+1FBBF and U+1FBCE to U+1FBEF, then the one quarter blocks U+1CEA0 to U+1CEAF. Then shapes that join across cells and rows: chained diamonds of light diagonals, the checker board fill beside its inverse, the two diagonal fills side by side, a circle of four quarters and one of two halves, a circle of two halves stacked, staircases of horizontal and vertical eighth blocks, and patterns of the one quarter blocks; then the diamonds, fills and circles in yellow on blue. In unifont's 8x16 cells. Correct: each shape as the Unicode 18.0 code charts draw it, filling its part of the cell; the diagonals meet at the cells' edges, so the diamonds close; the checker boards and diagonal fills run across cells and rows with no seam; the quarters and halves close into round circles; each eighth block one step from its neighbour's.";

/// The `emoji` screen.
pub(super) const EMOJI: &[u8] = concat!(
    "😀 👍 a☺b  wide, wide, narrow text\r\n",
    "👨\u{200d}👩\u{200d}👧 👍🏽 🇯🇵 1\u{fe0f}\u{20e3}  family, tone, flag, keycap\r\n",
    "❤\u{fe0f} ❤\u{fe0e} ❤  VS16, VS15, none\r\n",
    "a😀b  between letters\r\n",
    "\x1b[4m😀\x1b[0m \x1b[9m😀\x1b[0m \x1b[7m😀\x1b[0m \x1b[4:3;58:5:196m👍🏽\x1b[0m  under, strike, reverse, curl\r\n",
    "🫨  missing\r\n",
    "\x1b[7;48H😀",
).as_bytes();

/// Color glyphs from an RGBA strike (vtium/vtium#23): beside text, on
/// colored backgrounds, reversed, under each decoration, in the narrow
/// presentation, one the set lacks, and one written at the last column.
const EMOJI_RGBA: &[u8] = concat!(
    "a😀b🚀c❤\u{fe0f}d \x1b[1m😀\x1b[0m  text beside color, bold\r\n",
    "\x1b[44m 😀 🚀 ❤\u{fe0f} \x1b[43m 😀 🚀 \x1b[48;5;28m 😀 \x1b[0m on blue, yellow, green\r\n",
    "\x1b[7m 😀 🚀 ❤\u{fe0f} \x1b[0m \x1b[7;34;43m 😀 \x1b[0m  reversed, blue on yellow\r\n",
    "\x1b[4m😀🚀❤\u{fe0f}\x1b[0m \x1b[4:3;58:5:196m😀🚀\x1b[0m \x1b[4:2;44m😀\x1b[0m ",
    "\x1b[4;58;2;0;255;0m🚀\x1b[0m  underlines\r\n",
    "\x1b[9m😀🚀❤\u{fe0f}\x1b[0m \x1b[9;31m😀\x1b[0m \x1b[9;4;41m🚀\x1b[0m \x1b[7;9m😀\x1b[0m  struck\r\n",
    "a❤b a❤\u{fe0e}b a❤\u{fe0f}b \x1b[41ma❤b\x1b[0m  none, VS15, VS16\r\n",
    "lacks \u{1f44d}, text \x1b[32mgreen\x1b[0m \x1b[1;34mbold blue\x1b[0m\r\n",
    "the grin wraps from the last column",
    "\x1b[8;48H😀",
)
.as_bytes();

/// emoji-rgba-marks's bytes: the heart, which takes one cell with no
/// selector, beside the cells a selection covers, and two hearts on each
/// side of the y a block cursor stands on, all on yellow.
const EMOJI_RGBA_MARKS: &[u8] = concat!(
    "\x1b[43ma\u{2764}b  a\u{2764}b    \r\n",
    "x\u{2764}y\u{2764}z       \x1b[0m",
)
.as_bytes();

/// The `deco-config` settings: `underline-color=196`,
/// `strike-color=#00c0ff`.
pub(super) const DECO_CONF: Decorations = Decorations {
    underline: Some(DecoSpec::Index(196)),
    strike: Some(DecoSpec::Rgb(0x00, 0xc0, 0xff)),
    force: false,
};

/// The text screens in unifont that come before the pointer screens.
pub(super) const TEXT_CASES: &[Case] = &[
    Case {
        screen: Screen::new(
            "erase-pen",
            "Five lines of text, then, under a pen of bold, underline, strike and a red \
             background: an erase from the middle of line 2 to its end, two cells inserted at \
             the start of line 3, an erase from the middle of line 5 to the end of the screen, \
             and a scroll down of one line. Correct: every erased, inserted and scrolled-in \
             cell plain red, with no underline or strike; the top row red, each line a row \
             lower, and line 3 two cells to the right.",
            ERASE,
            40,
            6,
        ),
    },
    Case {
        screen: Screen::new(
            "vs16-unifont",
            "A heart with VS16, with no selector and with VS15, and the VS16 heart \
             underlined, by the Unicode width method (mode 2027 set). Correct: the VS16 heart \
             takes two cells, the text heart centred in them and the b after it a column \
             further right; the other hearts one cell each.",
            VS16,
            32,
            5,
        ),
    },
    Case {
        screen: Screen {
            width_method: WidthMethod::Wcwidth,
            ..Screen::new(
                "vs16-wcwidth",
                "The vs16-unifont screen by wcwidth (grapheme-width=wcwidth, mode 2027 reset). \
                 Correct: every heart one cell, the VS16 one included, so each b sits right \
                 after its heart.",
                VS16,
                32,
                5,
            )
        },
    },
    Case {
        screen: Screen::new(
            "wide-deco-unifont",
            "Wide characters under each underline style and under strike, a decorated run \
             mixing narrow and wide, and a decorated wide character written at the last \
             column, which wraps to the start of the next row. Correct: \
             every decoration spans both cells of its wide character.",
            WIDE_DECO,
            48,
            10,
        ),
    },
    Case {
        screen: Screen {
            next: Some(
                b"\x1b[2;1Hline 2 CHANGED \x1b[4:3mcurly\x1b[0m\x1b[4;1H\x1b[9mnew struck\x1b[0m",
            ),
            ..Screen::new(
                "redraw-unifont",
                "Four frames into a double-buffered display: the second part rewrites line 2 \
                 and adds a struck line 4, and both buffers must then hold it and equal a \
                 fresh draw. Correct: line 2 reads 'line 2 CHANGED curly' with nothing left of \
                 the first part's text.",
                b"unchanged line\r\nline two, before\r\nline three stays\r\n",
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "ascii-unifont",
                "Printable ASCII in the regular face: a pangram in both cases, digits and punctuation, runs of narrow and wide letters, and a line of code. In unifont. Correct: every glyph whole and inside its own cell, with columns aligned down the screen.",
                ASCII,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "bold-unifont",
                "Bold beside regular, a bold pangram over two lines, and bold in red, green and blue, in unifont. Correct: the bold text drawn as unifont's glyphs widened by a pixel, at the same cell width; the colored words in their colors.",
                BOLD,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "palette-unifont",
                "The 16 ANSI background colors, the 16 foreground colors on letter pairs, a ramp through the 256-color palette, and a 24-bit gradient from red to green. In unifont. Correct: each block filled edge to edge in its own color, with no gaps between cells.",
                PALETTE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "inverse-unifont",
                "Reverse video (SGR 7): one word, a whole line, red on green swapped, and bold with reverse. In unifont. Correct: foreground and background exchanged, so the swapped word is green on red.",
                INVERSE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "cjk-unifont",
                "Double-width Japanese, Chinese and Korean, full-width Latin, narrow letters between wide characters, and wide text in bold and in reverse. In unifont. Correct: each wide character takes two cells and the narrow letters between them keep their own columns.",
                CJK,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "box-unifont",
                "Box drawing in light and double lines, shades and block elements, eighth blocks, and rounded, heavy and diagonal pieces. In unifont. Correct: lines join from cell to cell with no gaps, and blocks fill their cells.",
                BOX,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "underline-unifont",
                "Each underline style (single, double, curly, dotted, dashed) in the text color and in an SGR 58 color, over descenders; a red curl ended by SGR 59; underlines on a background, in reverse and in bold. In unifont. Correct: the five styles distinct, the colored ones in their SGR 58 color, and the line after SGR 59 in the text color.",
                UNDERLINE,
                48,
                10,
            )
        },
    },
];

/// The text screens in unifont that come after the pointer screens.
pub(super) const MORE_TEXT_CASES: &[Case] = &[
    Case {
        screen: Screen {
            ..Screen::new(
                "strike-unifont",
                "Strike-through (SGR 9) alone, in color, on a background, with straight and curly underlines, in bold, in reverse, and over spaces. In unifont. Correct: a line through the middle of every struck cell, the spaces included.",
                STRIKE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "conceal-unifont",
                "Concealed text (SGR 8) alone, with an underline, a strike and an overline, on red, reversed, in bold italic, and revealed by SGR 28 after a password. In unifont. Correct: each concealed cell shows its background alone, red under `on red` and the light foreground under `reversed`, with no letter and no line; the text around them and `revealed` draw as usual.",
                CONCEAL,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            phase: crate::draw::Phase {
                cursor_on: false,
                blink_hidden: true,
                rapid_hidden: false,
            },
            ..Screen::new(
                "rapid-blink-shown-unifont",
                "Blinking text by SGR 5 beside rapidly blinking text by SGR 6, alone, on one word with both, red and underlined, reversed, wide, in bold, and ended by SGR 25, drawn with SGR 5's blink in its hidden phase and SGR 6's in its shown phase. In unifont. Correct: `slow` dimmed halfway to its background, as vtium draws blinking text in its hidden phase; every word that SGR 6 marks drawn as usual, `both` included, since a cell with SGR 6 blinks at SGR 6's phase; `steady` drawn as usual.",
                RAPID_BLINK,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            phase: crate::draw::Phase {
                cursor_on: false,
                blink_hidden: false,
                rapid_hidden: true,
            },
            ..Screen::new(
                "rapid-blink-hidden-unifont",
                "The rapid-blink-shown-unifont screen drawn with SGR 6's blink in its hidden phase and SGR 5's in its shown phase. In unifont. Correct: `slow` drawn as usual; `fast`, `both`, `red underlined fast`, `reversed fast`, the two wide characters and `bold fast` dimmed halfway to their backgrounds, the red underline kept in full, `reversed fast` dimmed toward its light background; `steady` and the plain words drawn as usual.",
                RAPID_BLINK,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "script-unifont",
                "Superscript (SGR 73) and subscript (SGR 74) beside normal text after SGR 75: in formulas, over descenders and accented capitals, on wide characters, in bold, italic, red and reverse, under an underline and a strike, and on line, block and shade characters. In unifont, a bitmap font. Correct: each superscript and subscript glyph is unifont's own glyph at two thirds of its width and height, centred across its cell, with every pixel fully lit or fully dark; a superscript's top on the cell's top row and a subscript's bottom on the cell's bottom row; each stroke one pixel wide, and in a few letters a gap one pixel high closed, as in the dot of i; bold widened by a pixel and italic slanted after the glyph is made small; a wide character's small glyph centred across its two cells; the line, the block and the shade drawn at the small size with edges on whole pixels; under a superscript, each underline style on the blank rows below the raised glyph, the single line on row 10, the double on rows 10 and 12 and the curl in rows 10 to 12, the strike-through across the raised glyph on row 5 and the overline on the cell's top row; under a subscript, each underline style on the cell's bottom rows as under a normal cell, the strike-through across the lowered glyph on row 10 and the overline on row 5, the lowered glyph's top; each line one row thick, every pixel fully lit; an underline across normal and script cells stepping at each edge between them; the cell's background whole; the normal text as usual (ADR-1202 D8).",
                SCRIPT,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::UnifontAt(2),
            ..Screen::new(
                "script-unifont-2x",
                "The script-unifont screen in unifont drawn at twice its size, in 16x32 cells, as a high-DPI display draws it (ADR-1202 D3). Correct: each superscript and subscript glyph is unifont's own glyph at its own 8x16 size, every pixel of the font one pixel of the screen, never scaled, centred across its cell with 4 columns on each side; a superscript's top on the cell's top row and a subscript's bottom on the cell's bottom row, half the cell high; bold widened by one of the font's pixels and italic slanted by whole rows of them; a wide character's glyph unifont's own 16x16, centred across its two cells; the line, the block and the shade drawn at two thirds of the cell with edges on whole pixels; under a superscript, the underline from row 15, under the raised glyph, the strike-through on row 8 and the overline on the cell's top row; under a subscript, the underline on row 31, the strike-through on row 24 and the overline on row 16, the lowered glyph's top; each line one row thick, as unifont draws its lines at its own size; an underline across normal and script cells stepping at each edge between them; the normal text as usual (ADR-1202 D8).",
                SCRIPT,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::UnifontAt(2),
            ..Screen::new(
                "underline-unifont-2x",
                "The underline-unifont screen in unifont drawn at twice its size, in 16x32 cells, as a high-DPI display draws it. Unifont's letters end on row 27 of each cell, and its single underline is two rows thick in rows 30 and 31. Correct: each double underline two lines one row thick, in rows 29 and 31, below the letters, so the bottom rows of the letters stay whole; the other styles as underline-unifont draws them, every pixel doubled.",
                UNDERLINE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::UnifontAt(3),
            ..Screen::new(
                "script-unifont-3x",
                "The script-unifont screen in unifont drawn at three times its size, in 24x48 cells (ADR-1202 D3). Correct: each superscript and subscript glyph is unifont's own glyph at twice its size, each of the font's pixels a 2x2 block, never resampled, 16x32 and centred across its cell with 4 columns on each side, two thirds of the cell high; a superscript's top on the cell's top row and a subscript's bottom on the cell's bottom row; bold widened by one of the font's pixels, two screen pixels, and italic slanted by whole rows of the font's pixels; a wide character's glyph unifont's 16x16 at twice its size, centred across its two cells; the line, the block and the shade drawn at two thirds of the cell with edges on whole pixels; under a superscript, the underline from row 30, under the raised glyph, the strike-through on rows 16 and 17 and the overline on rows 0 and 1; under a subscript, the underline on rows 46 and 47, the strike-through on rows 32 and 33 and the overline on rows 16 and 17, the lowered glyph's top; each line two rows thick, as unifont draws its lines at twice its size; an underline across normal and script cells stepping at each edge between them; the normal text as usual (ADR-1202 D8).",
                SCRIPT,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::ScriptSource {
                font: TestFont::Small8x16,
                small: TestFont::Small8x8,
            },
            ..Screen::new(
                "script-source",
                "Superscript (SGR 73) and subscript (SGR 74) beside normal text in the 8x16 PSF1 test font, from a frit whose script-source= line names the 8x8 PSF2 test font (ADR-1202 D3, D12): in formulas, over descenders, in bold, italic, red and reverse, and under an underline and a strike. The glyphs come from vtium-config's engine, as the helper answers the console's asks. Correct: each superscript and subscript glyph is the 8x8 test font's own glyph, unscaled, filling the top half of its cell for a superscript and the bottom half for a subscript, every pixel fully lit or fully dark; bold widened by a pixel and italic slanted by whole rows, as the 8x8 font draws them; the 8x8 font's own lines placed with its glyph: under a superscript, the underline from row 7, under the raised glyph, the strike-through on row 4 and the overline on the cell's top row; under a subscript, the underline on row 15, the strike-through on row 12 and the overline on row 8, the lowered glyph's top; each line one row thick; an underline across normal and script cells stepping at each edge between them; the normal text in the 8x16 font as usual (ADR-1202 D8).",
                SCRIPT_ASCII,
                48,
                8,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "overline-unifont",
                "Overline (SGR 53) alone, over descenders and accented capitals, in color, on a background, with an underline, with a strike, in bold, reversed, over spaces, and on two rows one above the other. In unifont. Correct: a line along the top row of every overlined cell, the spaces included, in the text color, drawn over the accents; the underline and strike beside it as usual.",
                OVERLINE,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            decorations: DECO_CONF,
            ..Screen::new(
                "deco-config-unifont",
                "Underline and strike with the configured colors (underline-color=196, strike-color=#00c0ff), beside SGR 58 colors and colored text. In unifont. Correct: underlines and strikes without an SGR 58 color take the configured colors; an SGR 58 color still applies.",
                DECO_CONFIG,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            decorations: Decorations {
                force: true,
                ..DECO_CONF
            },
            ..Screen::new(
                "deco-force-unifont",
                "The deco-config screen with force-decoration-colors set. In unifont. Correct: every underline and strike in the configured color, the SGR 58 ones included.",
                DECO_CONFIG,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "combining-unifont",
                "Accented letters precomposed and as a base letter with combining marks, in words, underlined, struck and in bold, in unifont, which shapes nothing and draws a cluster as its first character. Correct: each decomposed cluster in one cell, showing its base letter alone; each precomposed letter with its accent.",
                COMBINING,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "mosaic-unifont",
                "Every Braille pattern, sextant and octant in codepoint order; then checkerboards of sextants and of octants, a grid of eight-dot Braille, a Braille wave, and sextant and octant bands that cross the boundaries between rows; then the checkerboards and grid in yellow on blue; in unifont's 8x16 cells. Correct: square dots on the same 2x4 grid in every cell; blocks on exact halves and thirds or quarters of the cell, so the checkerboards and bands run across cells with no seam.",
                MOSAIC,
                72,
                16,
            )
        },
    },
    Case {
        screen: Screen {
            ..Screen::new("legacy-unifont", LEGACY_UNIFONT_DESC, LEGACY, 72, 12)
        },
    },
    Case {
        screen: Screen {
            ..Screen::new(
                "emoji-unifont",
                "The emoji screen in unifont, which has no color glyphs: two wide emoji and a narrow text smiley; a ZWJ family, a skin tone, a flag and a keycap; a heart with VS16, VS15 and no selector; an emoji between letters; emoji under underline, strike, reverse and a red curl; a codepoint of Unicode 15; and an emoji written at the last column, which wraps. Correct: each emoji its unifont glyph in the text color, a cluster drawn as its first character centred in its cells; the emoji and the VS16 heart two cells wide, the other hearts and the smiley one.",
                EMOJI,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::ColorSet { height: 16 },
            ..Screen::new(
                "emoji-rgba",
                "Color glyphs (vtium/vtium#23), drawn from a vitrified set built in memory: unifont's ASCII in a 1-bit strike and a grin, a rocket and a heart in a premultiplied RGBA strike at the same 8x16 cell, each two cells wide with edges of partial alpha and the rocket's flame translucent. The glyphs between letters and in bold; on blue, yellow and 256-color green backgrounds; reversed, plain and blue on yellow; under a single underline, a red curl, a double line on blue and a 24-bit green line; struck plain, in red, over an underline on red, and reversed; the heart with no selector, VS15 and VS16, and with no selector on red; an emoji the set lacks; and a grin written at the last column, which wraps to row 9. Correct: each color glyph in its own colors whatever the foreground, bold and reverse, its edges and the flame blended into the cell's background, which shows through around and under it; underlines below the glyphs and strikes over them in their own colors; the heart two cells wide with VS16; otherwise the whole heart scaled to a 10×10 square centred on its one cell, reaching 1 pixel into the cell on each side (ADR-1302 D5); the lacking emoji as `?` centred in two cells; the text glyphs drawn as in unifont.",
                EMOJI_RGBA,
                48,
                10,
            )
        },
    },
    Case {
        screen: Screen {
            font: FontKind::ColorSet { height: 16 },
            selection: Some(((2, 0), (5, 0))),
            tail: b"\x1b[2;3H\x1b[2 q\x1b[?25h",
            phase: crate::draw::Phase {
                cursor_on: true,
                blink_hidden: false,
                rapid_hidden: false,
            },
            ..Screen::new(
                "emoji-rgba-marks",
                "The heart of emoji-rgba's color set, which takes one cell with no selector, beside a selection and beside a block cursor (ADR-1302 D5, ADR-1306 D4), on yellow cells so its ink shows where it reaches. The first row is a❤b, two spaces, then a❤b, with a selection from the b after the first heart to the a before the second. The second row is x❤y❤z, with a block cursor on the y. Correct: each heart scaled to a 10×10 square centred on its one cell, reaching 1 pixel into the cell on each side, in its own colors; the hearts themselves unselected, and their edges that reach into the selected b and a in the hearts' own colors over the selection's background; and the edges of the two hearts beside the cursor reaching into the cursor's cell in the hearts' own colors over the cursor's background, on each side of the y.",
                EMOJI_RGBA_MARKS,
                12,
                2,
            )
        },
    },
];
