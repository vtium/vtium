//! The state file, which a running vtium writes into its VT's run
//! directory, `/run/vtium/ttyN/state`, and which `vtium status` and
//! vtium-config read: what the running console did with the devices
//! present.
//!
//! The file is one JSON object whose `version` is 1. It names the VT,
//! vtium's process and the service manager that supervises it, the policy
//! and what runs of vtium.conf, with the console line a start shows. For
//! each display and input device present it gives the device's match keys,
//! the strongest first, what placed it, and where it went. It also names
//! the active head, each guard that acted with the devices it moved, and
//! for each head its displays and the keyboards that reach it:
//!
//! ```json
//! {"version":1,"tty":"tty2","pid":812,"supervisor":"systemd",
//!  "policy":"open","runs":"file","line":null,"active-head":"desk",
//!  "displays":[{"name":"DP-1","keys":["connector:card0/DP-1","card:card0"],
//!    "by":"rule","rule-line":12,"went":"head","head":"desk"}],
//!  "inputs":[{"name":"AT keyboard","keys":["path:platform-i8042-serio-0",
//!    "class:keyboard"],"by":"no-match","rule-line":null,"went":"roaming",
//!    "head":null}],
//!  "guards":[],
//!  "heads":[{"name":"desk","displays":["DP-1"],"keyboards":["AT keyboard"]}]}
//! ```
//!
//! vtium writes the file at start and whenever any of this changes, each
//! time as a new file renamed over the old one, so a reader never sees half
//! a file. A reader keeps a word it does not know as it came, so a later
//! vtium may add a value or a key; a new meaning takes a new version.
//!
//! A reader reads no state file longer than [`BYTES_MAX`], and under the
//! split the root process writes none.
//!
//! This module holds the file's form, its writer and its reader, and the
//! small JSON reader they need. It holds no file: vtium writes the file and
//! `vtium status` reads it, each with its own.
//!
//! References:
//! - ADR-1401 D12: the state file, what it holds, when vtium writes it, and `vtium status`.
//! - ADR-1401 D10: the run directory and the file's owner and mode.

use std::fmt::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::identity::{Class, Identity, Kind};

/// The state file's name in a VT's run directory.
pub const FILE: &str = "state";

/// The state file's version, which a reader checks before it reads on.
pub const VERSION: i64 = 1;

/// The longest state file a reader reads: 16 heads, and hundreds of
/// devices with their keys, with room to spare. Under the split, the root
/// process writes no file longer than this: it reads the drawing
/// process's text, which a key left out or a name written raw can make
/// shorter than the file it gives, and refuses a text whose file would be
/// longer.
pub const BYTES_MAX: usize = 256 * 1024;

/// How deep the reader follows arrays and objects. The file nests three
/// levels deep.
const DEPTH_MAX: usize = 8;

/// The state file of VT `vt` under `run`, the folder of the VTs' run
/// directories: `/run/vtium/ttyN/state` for [`crate::grant::RUN_DIR`].
pub fn path(run: &Path, vt: u16) -> PathBuf {
    run.join(format!("tty{vt}")).join(FILE)
}

/// What the running console did, as the state file holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The VT's name, `ttyN`.
    pub tty: String,
    /// The process id of vtium, of the root process under the privilege
    /// split.
    pub pid: u32,
    /// The service manager that starts vtium again after it exits:
    /// `systemd`, `runsv`, `s6-supervise`, `supervise-daemon`, `init` or
    /// `none`.
    pub supervisor: String,
    /// The policy that runs, `open` or `closed`.
    pub policy: String,
    /// What runs of vtium.conf: `file`, `no-head`, `survivors`, `builtin`
    /// or `off`.
    pub runs: String,
    /// The console line a start shows about vtium.conf, `None` for a start
    /// that shows none.
    pub line: Option<String>,
    /// The active head, by its name, `None` while there is none.
    pub active_head: Option<String>,
    /// Each display present.
    pub displays: Vec<Device>,
    /// Each input device present.
    pub inputs: Vec<Device>,
    /// Each guard that acts now, with the devices it moved.
    pub guards: Vec<Guard>,
    /// Each head, with its displays and the keyboards that reach it.
    pub heads: Vec<Head>,
}

/// A device present, and what vtium did with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    /// The device's name: a display's connector, an input's own name.
    pub name: String,
    /// Every match key it offers, the strongest first, as a rule writes
    /// it.
    pub keys: Vec<String>,
    /// What placed it: `rule`, `no-match`, `shipped-rules`, `builtin`,
    /// `display-guard`, `anti-lockout` or `rescue-key`.
    pub by: String,
    /// The line of vtium.conf whose rule placed it, when a rule did.
    pub rule_line: Option<u32>,
    /// Where it went: `head`, `roaming`, `ignored`, `off`, `notice`,
    /// `elsewhere` or `unused`.
    pub went: String,
    /// The head it went to, or stays with for `elsewhere` and `unused`.
    pub head: Option<String>,
}

/// A guard that acts, and the devices it moved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Guard {
    /// `display-guard`, `anti-lockout` or `rescue-key`.
    pub guard: String,
    /// The devices it moved, by their names.
    pub devices: Vec<String>,
}

/// A head, its displays and the keyboards that reach it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Head {
    pub name: String,
    /// The displays it shows, by their names.
    pub displays: Vec<String>,
    /// The keyboards whose keys reach it: its own, and the roaming ones
    /// while it is the active head.
    pub keyboards: Vec<String>,
}

/// Why a state file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The file is no JSON, or is JSON past the reader's bounds.
    NotJson,
    /// The file's version is not one this reader knows.
    Version(String),
    /// A key the file must have is missing or of the wrong kind.
    Missing(&'static str),
}

impl State {
    /// The state file's bytes: one JSON object on one line.
    pub fn json(&self) -> String {
        self.value().to_string() + "\n"
    }

    /// The state as a JSON value, as [`State::json`] writes it.
    pub fn value(&self) -> Value {
        let names = |list: &[String]| Value::Array(list.iter().cloned().map(Value::Str).collect());
        let device = |d: &Device| {
            Value::Object(vec![
                ("name".into(), Value::Str(d.name.clone())),
                ("keys".into(), names(&d.keys)),
                ("by".into(), Value::Str(d.by.clone())),
                (
                    "rule-line".into(),
                    d.rule_line.map_or(Value::Null, |n| Value::Number(n.into())),
                ),
                ("went".into(), Value::Str(d.went.clone())),
                ("head".into(), optional(d.head.as_deref())),
            ])
        };
        Value::Object(vec![
            ("version".into(), Value::Number(VERSION)),
            ("tty".into(), Value::Str(self.tty.clone())),
            ("pid".into(), Value::Number(self.pid.into())),
            ("supervisor".into(), Value::Str(self.supervisor.clone())),
            ("policy".into(), Value::Str(self.policy.clone())),
            ("runs".into(), Value::Str(self.runs.clone())),
            ("line".into(), optional(self.line.as_deref())),
            ("active-head".into(), optional(self.active_head.as_deref())),
            (
                "displays".into(),
                Value::Array(self.displays.iter().map(device).collect()),
            ),
            (
                "inputs".into(),
                Value::Array(self.inputs.iter().map(device).collect()),
            ),
            (
                "guards".into(),
                Value::Array(
                    self.guards
                        .iter()
                        .map(|g| {
                            Value::Object(vec![
                                ("guard".into(), Value::Str(g.guard.clone())),
                                ("devices".into(), names(&g.devices)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "heads".into(),
                Value::Array(
                    self.heads
                        .iter()
                        .map(|h| {
                            Value::Object(vec![
                                ("name".into(), Value::Str(h.name.clone())),
                                ("displays".into(), names(&h.displays)),
                                ("keyboards".into(), names(&h.keyboards)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    /// Reads a state file's text. A key this reader does not know is
    /// passed over, and a word it does not know is kept as it came.
    pub fn read(text: &str) -> Result<State, Unread> {
        if text.len() > BYTES_MAX {
            return Err(Unread::NotJson);
        }
        let value = Value::parse(text).ok_or(Unread::NotJson)?;
        match value.get("version") {
            Some(Value::Number(VERSION)) => {}
            Some(other) => return Err(Unread::Version(other.to_string())),
            None => return Err(Unread::Missing("version")),
        }
        let text = |key: &'static str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or(Unread::Missing(key))
        };
        let pid = value
            .get("pid")
            .and_then(Value::as_number)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(Unread::Missing("pid"))?;
        Ok(State {
            tty: text("tty")?,
            pid,
            supervisor: text("supervisor")?,
            policy: text("policy")?,
            runs: text("runs")?,
            line: optional_text(&value, "line"),
            active_head: optional_text(&value, "active-head"),
            displays: devices(&value, "displays"),
            inputs: devices(&value, "inputs"),
            guards: objects(&value, "guards")
                .map(|g| Guard {
                    guard: optional_text(g, "guard").unwrap_or_default(),
                    devices: words(g, "devices"),
                })
                .collect(),
            heads: objects(&value, "heads")
                .map(|h| Head {
                    name: optional_text(h, "name").unwrap_or_default(),
                    displays: words(h, "displays"),
                    keyboards: words(h, "keyboards"),
                })
                .collect(),
        })
    }
}

fn optional(text: Option<&str>) -> Value {
    text.map_or(Value::Null, |t| Value::Str(t.to_owned()))
}

fn optional_text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn list<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    match value.get(key) {
        Some(Value::Array(items)) => items.iter(),
        _ => [].iter(),
    }
}

/// The items of the list `key` that are objects, as a device, a guard or
/// a head is. An item of another kind is passed over, so it never reads
/// as an entry whose every key is empty.
fn objects<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    list(value, key).filter(|v| matches!(v, Value::Object(_)))
}

fn words(value: &Value, key: &str) -> Vec<String> {
    list(value, key)
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn devices(value: &Value, key: &str) -> Vec<Device> {
    objects(value, key)
        .map(|d| Device {
            name: optional_text(d, "name").unwrap_or_default(),
            keys: words(d, "keys"),
            by: optional_text(d, "by").unwrap_or_default(),
            rule_line: d
                .get("rule-line")
                .and_then(Value::as_number)
                .and_then(|n| u32::try_from(n).ok()),
            went: optional_text(d, "went").unwrap_or_default(),
            head: optional_text(d, "head"),
        })
        .collect()
}

/// Every match key `id` offers, the strongest first, as a rule of
/// vtium.conf writes it: a display's EDID, connector path, connector and
/// card; an input's path, USB serial, Bluetooth address, USB id and
/// classes. vtium's state file, `vtium config flow` and the Flow view all
/// take a device's keys from here.
///
/// It offers only a key that a rule's match reads back as one token, as
/// it is written, and that then takes the device, so any key it offers can
/// go into a rule. A display whose EDID has no serial offers no EDID key:
/// two monitors of one model would share it, so the rule reader refuses an
/// `edid:` match with an empty serial. Neither does one whose serial holds
/// a blank, which would split the rule's match into two tokens. Such a
/// display goes by its connector. A connector whose name holds a `/`
/// offers no `connector:` key, since the key would split at that `/` into
/// another card and another connector.
///
/// References:
/// - ADR-1401 D4: the match keys and their strength, and that no `edid:` key is offered for a serial the rule reader refuses.
/// - ADR-1401 D12: the state file and `vtium config flow --json` give each device's keys, the strongest first, from one function.
pub fn match_keys(id: &Identity) -> Vec<String> {
    let mut out = Vec::new();
    match id.kind {
        Kind::Display => {
            if let Some(e) = &id.edid {
                out.push(format!("edid:{}:{:#06x}:{}", e.maker, e.product, e.serial));
            }
            if let Some(p) = &id.connector_path {
                out.push(format!("connector-path:{p}"));
            }
            if let (Some(card), Some(c)) = (&id.card, &id.connector) {
                out.push(format!("connector:{card}/{c}"));
            }
            if let Some(card) = &id.card {
                out.push(format!("card:{card}"));
            }
        }
        Kind::Input => {
            if let Some(p) = &id.path {
                out.push(format!("path:{p}"));
            }
            if let Some(s) = &id.serial {
                out.push(format!(
                    "serial:{:04x}:{:04x}:{}",
                    s.vendor, s.product, s.serial
                ));
            }
            if let Some(b) = &id.unique {
                out.push(format!("bluetooth:{b}"));
            }
            if let Some((v, p)) = id.id {
                out.push(format!("id:{v:04x}:{p:04x}"));
            }
            for class in Class::ALL {
                if id.classes.has(class) {
                    out.push(format!("class:{}", class.name()));
                }
            }
        }
    }
    out.retain(|key| crate::matching::reads_as_key_of(key, id));
    out
}

/// A JSON value, as the state file uses them: numbers are whole numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(i64),
    Str(String),
    Array(Vec<Value>),
    /// The members in the order they came.
    Object(Vec<(String, Value)>),
}

impl Value {
    /// The value `text` holds, with white space around it allowed. `None`
    /// for anything that is not one JSON value, for a number that is not
    /// a whole number that fits 64 bits, and for arrays and objects nested
    /// deeper than the state file nests them.
    pub fn parse(text: &str) -> Option<Value> {
        let mut reader = Reader {
            bytes: text.as_bytes(),
            at: 0,
        };
        let value = reader.value(0)?;
        reader.space();
        (reader.at == reader.bytes.len()).then_some(value)
    }

    /// The member `key` of an object, the last one where it comes twice.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(members) => members.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The text of a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The number of a number.
    pub fn as_number(&self) -> Option<i64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Sets the member `key` of an object to `value`, in place of every
    /// member of that name, or adds it at the end. Nothing changes for a
    /// value that is not an object.
    pub fn set(&mut self, key: &str, value: Value) {
        if let Value::Object(members) = self {
            let mut value = Some(value);
            members.retain_mut(|(k, v)| {
                if k != key {
                    return true;
                }
                match value.take() {
                    Some(new) => {
                        *v = new;
                        true
                    }
                    None => false,
                }
            });
            if let Some(value) = value {
                members.push((key.to_owned(), value));
            }
        }
    }
}

/// The value as compact JSON, every string escaped.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => f.write_str("null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Number(n) => write!(f, "{n}"),
            Value::Str(s) => quote(s, f),
            Value::Array(items) => {
                f.write_char('[')?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_char(',')?;
                    }
                    write!(f, "{item}")?;
                }
                f.write_char(']')
            }
            Value::Object(members) => {
                f.write_char('{')?;
                for (i, (key, value)) in members.iter().enumerate() {
                    if i > 0 {
                        f.write_char(',')?;
                    }
                    quote(key, f)?;
                    write!(f, ":{value}")?;
                }
                f.write_char('}')
            }
        }
    }
}

/// `s` as a JSON string, with `"`, `\` and every control character
/// escaped, C1 controls included, and every format character that
/// [`printable`] shows as `?`, so the text carries no raw control or
/// direction override to a terminal that prints it. A character past the
/// Basic Multilingual Plane is escaped as its surrogate pair.
fn quote(s: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_char('"')?;
    for c in s.chars() {
        match c {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            '\n' => f.write_str("\\n")?,
            '\r' => f.write_str("\\r")?,
            '\t' => f.write_str("\\t")?,
            c if c.is_control() || format(c) => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    write!(f, "\\u{unit:04x}")?;
                }
            }
            c => f.write_char(c)?,
        }
    }
    f.write_char('"')
}

/// `text` with each control character and each format character shown as
/// `?`, so a name read from a file never carries a control or a direction
/// override onto a terminal: the TUI's screens and `vtium status` show
/// every name through it.
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() || format(c) { '?' } else { c })
        .collect()
}

/// The format characters, Unicode's general category Cf, as of Unicode
/// 16.0, each range from its first to its last code point. They include
/// the direction marks, embeddings, overrides and isolates, which make a
/// terminal draw the text around them in another order. The table holds
/// numbers, not characters: vtium-font's scan of vtium's own text reads
/// each character literal as text vtium may draw, and vtium never draws
/// these.
const FORMAT: [(u32, u32); 21] = [
    (0x00ad, 0x00ad),
    (0x0600, 0x0605),
    (0x061c, 0x061c),
    (0x06dd, 0x06dd),
    (0x070f, 0x070f),
    (0x0890, 0x0891),
    (0x08e2, 0x08e2),
    (0x180e, 0x180e),
    (0x200b, 0x200f),
    (0x202a, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0xfeff, 0xfeff),
    (0xfff9, 0xfffb),
    (0x110bd, 0x110bd),
    (0x110cd, 0x110cd),
    (0x13430, 0x1343f),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0001, 0xe0001),
    (0xe0020, 0xe007f),
];

/// Whether `c` is a format character that [`printable`] shows as `?`. The
/// zero-width joiner and non-joiner stay: they join or part the
/// characters on either side, as in an emoji sequence or a Persian word,
/// and change no order. No ASCII character is one, so most text costs
/// one comparison a character.
fn format(c: char) -> bool {
    let c = u32::from(c);
    c >= 0x80
        && !matches!(c, 0x200c | 0x200d)
        && FORMAT.iter().any(|(from, to)| (*from..=*to).contains(&c))
}

/// A JSON reader over `bytes`, at `at`.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn next(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.at = self.at.saturating_add(1);
        Some(b)
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at = self.at.saturating_add(1);
        }
    }

    fn word(&mut self, word: &[u8]) -> Option<()> {
        let end = self.at.checked_add(word.len())?;
        (self.bytes.get(self.at..end)? == word).then(|| self.at = end)
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        self.space();
        match self.peek()? {
            b'n' => self.word(b"null").map(|()| Value::Null),
            b't' => self.word(b"true").map(|()| Value::Bool(true)),
            b'f' => self.word(b"false").map(|()| Value::Bool(false)),
            b'"' => self.string().map(Value::Str),
            b'[' if depth < DEPTH_MAX => {
                self.next();
                let mut items = Vec::new();
                self.space();
                if self.peek() == Some(b']') {
                    self.next();
                    return Some(Value::Array(items));
                }
                loop {
                    items.push(self.value(depth.saturating_add(1))?);
                    self.space();
                    match self.next()? {
                        b',' => {}
                        b']' => return Some(Value::Array(items)),
                        _ => return None,
                    }
                }
            }
            b'{' if depth < DEPTH_MAX => {
                self.next();
                let mut members = Vec::new();
                self.space();
                if self.peek() == Some(b'}') {
                    self.next();
                    return Some(Value::Object(members));
                }
                loop {
                    self.space();
                    if self.peek() != Some(b'"') {
                        return None;
                    }
                    let key = self.string()?;
                    self.space();
                    if self.next()? != b':' {
                        return None;
                    }
                    members.push((key, self.value(depth.saturating_add(1))?));
                    self.space();
                    match self.next()? {
                        b',' => {}
                        b'}' => return Some(Value::Object(members)),
                        _ => return None,
                    }
                }
            }
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    /// A whole number, with no fraction or exponent.
    fn number(&mut self) -> Option<Value> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.next();
        }
        while self.peek().is_some_and(|b| b.is_ascii_digit()) {
            self.next();
        }
        let text = std::str::from_utf8(self.bytes.get(start..self.at)?).ok()?;
        let digits = text.strip_prefix('-').unwrap_or(text);
        if digits.is_empty() || (digits.len() > 1 && digits.starts_with('0')) {
            return None;
        }
        text.parse().ok().map(Value::Number)
    }

    fn string(&mut self) -> Option<String> {
        if self.next()? != b'"' {
            return None;
        }
        let mut out = Vec::new();
        loop {
            match self.next()? {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let c = match self.next()? {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.escaped()?,
                        _ => return None,
                    };
                    let mut buf = [0_u8; 4];
                    out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                }
                b if b < 0x20 => return None,
                b => out.push(b),
            }
        }
    }

    /// The character of a `\u` escape, whose `\u` the reader has read,
    /// with a surrogate pair read whole.
    fn escaped(&mut self) -> Option<char> {
        let first = self.hex4()?;
        if (0xd800..0xdc00).contains(&first) {
            self.word(b"\\u")?;
            let second = self.hex4()?;
            if !(0xdc00..0xe000).contains(&second) {
                return None;
            }
            // both lie in their ranges, so neither subtraction wraps
            let high = first.wrapping_sub(0xd800) << 10;
            let low = second.wrapping_sub(0xdc00);
            // the pair counts from U+10000, so the sum is added, not
            // or-ed: U+E0001 is 0x10000 + 0xD0001
            return char::from_u32((high | low).checked_add(0x10000)?);
        }
        char::from_u32(first)
    }

    fn hex4(&mut self) -> Option<u32> {
        let end = self.at.checked_add(4)?;
        let text = std::str::from_utf8(self.bytes.get(self.at..end)?).ok()?;
        if !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.at = end;
        u32::from_str_radix(text, 16).ok()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests;
