//! The title card: a bar in bold reverse video, rows of facts, and a rule,
//! which the test card draws at the top of its first block and the VT
//! review's walk draws at the top of each of its screens.
//!
//! References:
//! - ADR-1517 D3: one title card for the card and the walk, and its form.

/// The title card `width` columns wide, one string a row: the bar with
/// `title` at its left end and `label` at its right, then `facts`, each a
/// label and a value, in as many rows as the width needs, then a rule of
/// U+2500 across the width.
///
/// The bar is bold reverse video across the whole width. A fact's label is
/// plain and its value bold, and two spaces part the facts on a row. A row
/// takes the facts in order while they fit, so a fact is never split
/// across two rows; a fact wider than a row of its own is cut at the
/// width. Where the title and the label do not both fit the bar, the bar
/// drops the label, and then cuts the title at the width. Widths are
/// counted in characters, so every character given must take one column.
///
/// Each row ends with SGR 0, so no pen crosses into the row after it, and
/// no row holds a control that moves the cursor: the caller places each.
pub fn card<S: AsRef<str>>(
    width: usize,
    title: &str,
    label: &str,
    facts: &[(S, S)],
) -> Vec<String> {
    let mut out = vec![bar(width, title, label)];
    let mut row = String::new();
    let mut used = 0;
    for (name, value) in facts {
        let (name, value) = (name.as_ref(), value.as_ref());
        let wide = name.chars().count() + 1 + value.chars().count();
        if used > 0 && used + 2 + wide > width {
            out.push(std::mem::take(&mut row) + "\x1b[m");
            used = 0;
        }
        if used == 0 {
            row.push(' ');
            used = 1;
        } else {
            row.push_str("  ");
            used += 2;
        }
        let fact = format!("{name} {value}");
        let room = width.saturating_sub(used);
        let cut: String = fact.chars().take(room).collect();
        // the label plain, the value bold
        match cut.split_once(' ') {
            Some((n, v)) => row.push_str(&format!("{n} \x1b[1m{v}\x1b[22m")),
            None => row.push_str(&cut),
        }
        used += cut.chars().count();
    }
    if used > 0 {
        out.push(row + "\x1b[m");
    }
    out.push("─".repeat(width) + "\x1b[m");
    out
}

/// The bar: ` title`, then `label ` at the right end, in bold reverse
/// video across `width`, then SGR 0.
pub(crate) fn bar(width: usize, title: &str, label: &str) -> String {
    let left = format!(" {title}");
    let right = format!("{label} ");
    let (l, r) = (left.chars().count(), right.chars().count());
    let text = if label.is_empty() || l + 1 + r > width {
        left.chars().take(width).collect::<String>()
    } else {
        format!("{left}{}{right}", " ".repeat(width - l - r))
    };
    format!("\x1b[1;7m{text:<width$}\x1b[m")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `row` without its escapes.
    fn plain(row: &str) -> String {
        let mut out = String::new();
        let mut chars = row.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                // CSI: parameters up to the final byte
                chars.by_ref().find(|c| c.is_ascii_alphabetic());
            } else {
                out.push(c);
            }
        }
        out
    }

    #[test]
    fn the_bar_holds_the_title_left_and_the_label_right() {
        let rows = card::<&str>(40, "VTium test card", "320x240", &[]);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            "\x1b[1;7m VTium test card                320x240 \x1b[m"
        );
        assert_eq!(rows[1], format!("{}\x1b[m", "─".repeat(40)));
        // no room for the label: the bar drops it, then cuts the title
        assert_eq!(
            plain(&card::<&str>(12, "VTium test card", "320x240", &[])[0]),
            " VTium test "
        );
        assert_eq!(
            plain(&card::<&str>(20, "VTium", "a label too wide", &[])[0]),
            format!("{:<20}", " VTium")
        );
    }

    #[test]
    fn the_facts_fill_rows_and_are_never_split() {
        let facts = [
            ("display", "320x240"),
            ("depth", "24-bit color"),
            ("cell", "8x8"),
            ("grid", "40x30"),
        ];
        let rows = card(40, "t", "l", &facts);
        let text: Vec<String> = rows.iter().map(|r| plain(r)).collect();
        assert_eq!(
            text[1..3],
            [
                " display 320x240  depth 24-bit color",
                " cell 8x8  grid 40x30"
            ]
        );
        assert!(text.iter().all(|r| r.chars().count() <= 40));
        // each label plain and each value bold
        assert!(rows[2].starts_with(" cell \x1b[1m8x8\x1b[22m  grid \x1b[1m40x30\x1b[22m"));
        assert!(rows.iter().all(|r| r.ends_with("\x1b[m")));
        // a fact wider than a row is cut at the width, alone on its row
        let rows = card(10, "t", "", &[("a", "b"), ("set", "jetbrains-mono")]);
        let text: Vec<String> = rows.iter().map(|r| plain(r)).collect();
        assert_eq!(text[1..3], [" a b", " set jetbr"]);
    }
}
