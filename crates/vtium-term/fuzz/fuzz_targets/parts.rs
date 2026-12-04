//! Lines and drawing orders built from parts, as a process that holds no
//! terminal builds the rows it draws from what crosses to it (ADR-1400
//! D4). Its first byte picks one of two halves.
//!
//! An even first byte reads the rest as a stream for a screen whose size
//! the next two bytes pick: every line of the screen and the scrollback
//! comes back from its parts, drawing every cell as it did, and the
//! frame's drawing order comes back from its parts as it was. No line a
//! terminal holds is refused.
//!
//! An odd first byte reads the rest as parts: the cells, the tables, the
//! arena, the sized runs and a row's drawing order. Parts that are
//! refused change nothing. Parts that are taken build a line that reads
//! every cell, gives back the parts it was built from in their compact
//! form, and takes the line's own edits with no panic. Those edits may
//! part a wide character's two cells, which the screen keeps together
//! around them, so the edited line's parts may be refused.
#![no_main]

use libfuzzer_sys::fuzz_target;
use vtium_term::{
    Age, Cell, ClusterOffset, Color, ColumnMarks, Content, Glyph, Joins, Line, LineId, LineParts,
    LineSize, LinkIndex, Order, RowOrderParts, SizedRun, Style, StyleIndex, Terminal, TextSize,
    Width,
};

/// The input, read a byte or a number at a time; past its end every
/// read is 0.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn u8(&mut self) -> u8 {
        let (&b, rest) = self.0.split_first().unwrap_or((&0, &[]));
        self.0 = rest;
        b
    }

    fn u16(&mut self) -> u16 {
        u16::from_le_bytes([self.u8(), self.u8()])
    }

    fn take(&mut self, n: usize) -> &[u8] {
        let (taken, rest) = self.0.split_at(n.min(self.0.len()));
        self.0 = rest;
        taken
    }
}

/// What a cell draws, read through its line.
fn drawn(line: &Line, col: usize) -> impl PartialEq + core::fmt::Debug + '_ {
    let c = line.cell(col);
    (
        line.glyph(c),
        c.width(),
        line.style(c),
        line.link(c),
        c.in_run(),
        line.run_at(col),
    )
}

fn stream(input: &mut Bytes<'_>) {
    let cols = 1 + usize::from(input.u8() % 40);
    let rows = 1 + usize::from(input.u8() % 12);
    let mut t = Terminal::new(cols, rows, 64);
    t.screen_mut().set_scrollback_max(64);
    t.input(input.0);
    let screen = t.screen();
    for line in screen.scrollback().chain(screen.lines()) {
        let parts = line.to_parts();
        let back = Line::from_parts(line.id(), parts.clone()).expect("a terminal's line");
        assert_eq!(back.to_parts(), parts);
        for col in 0..cols.max(line.len()) {
            assert_eq!(drawn(&back, col), drawn(line, col));
        }
    }
    let frame = screen.frame(t.palette(), Age::NEVER);
    let order = Order::from_parts(frame.order().to_parts(), frame.cols()).expect("a frame's order");
    assert_eq!(&order, frame.order());
}

fn parts(input: &mut Bytes<'_>) {
    let n = usize::from(input.u8());
    let cells = (0..n)
        .map(|_| {
            let tag = input.u8();
            let value = u32::from(input.u16()) | (u32::from(input.u8()) << 16);
            let content = match tag % 3 {
                0 => Content::Empty,
                1 => char::from_u32(value).map_or(Content::Empty, Content::Char),
                _ => ClusterOffset::new(value % 512).map_or(Content::Empty, Content::Cluster),
            };
            let width =
                [Width::Narrow, Width::Wide, Width::WideTail, Width::Pad][usize::from(tag / 3 % 4)];
            let style = StyleIndex::new(u16::from(input.u8() % 8));
            let link = LinkIndex::new(u16::from(input.u8() % 8));
            Cell::from_parts(content, width, style, link, tag & 0x80 != 0)
        })
        .collect();
    let styles = (0..input.u8() % 8)
        .map(|i| Style {
            fg: Color::Indexed(i),
            ..Style::DEFAULT
        })
        .collect();
    let links = (0..input.u8() % 8).map(|_| input.u16()).collect();
    let len = usize::from(input.u16() % 1024);
    let arena = input.take(len).to_vec();
    let runs = (0..input.u8() % 4)
        .filter_map(|_| {
            let size = TextSize {
                scale: input.u8() % 9,
                width: input.u8() % 9,
                numerator: input.u8() % 17,
                denominator: input.u8() % 17,
                vertical: input.u8() % 4,
                horizontal: input.u8() % 4,
            };
            let (col, cols, row) = (input.u8(), input.u8() % 64, input.u8() % 8);
            SizedRun::from_parts(usize::from(col), usize::from(cols), usize::from(row), size)
        })
        .collect();
    let flags = input.u8();
    let size = [
        LineSize::Single,
        LineSize::DoubleWidth,
        LineSize::DoubleHeightTop,
        LineSize::DoubleHeightBottom,
    ][usize::from(flags % 4)];
    let parts = LineParts {
        cells,
        styles,
        links,
        arena,
        runs,
        fill: StyleIndex::new(u16::from(input.u8() % 8)),
        size,
        wrapped: flags & 4 != 0,
    };
    if let Ok(mut line) = Line::from_parts(LineId::new(7), parts) {
        let compact = line.to_parts();
        let back = Line::from_parts(line.id(), compact.clone()).expect("a line's own parts");
        assert_eq!(back.to_parts(), compact);
        for col in 0..n.saturating_add(2) {
            assert_eq!(drawn(&back, col), drawn(&line, col));
        }
        let at = usize::from(input.u8());
        line.write(
            at,
            Glyph::Cluster("e\u{301}"),
            Width::Narrow,
            &Style::DEFAULT,
            None,
        );
        line.erase(at / 2..at, &Style::DEFAULT);
        line.insert_cells(at / 3, 2, n, &Style::DEFAULT);
        line.delete_cells(at / 4, 1, n, &Style::DEFAULT);
        line.unwrap();
        line.resize(usize::from(input.u8()));
        line.trim();
    }
    let width = usize::from(input.u8() % 16);
    let row = RowOrderParts {
        visual: (0..width).map(|_| u16::from(input.u8() % 16)).collect(),
        marks: (0..width)
            .map(|_| {
                let m = input.u8();
                ColumnMarks {
                    rtl: m & 1 != 0,
                    joins: Joins {
                        before: m & 2 != 0,
                        after: m & 4 != 0,
                    },
                }
            })
            .collect(),
        rtl: input.u8() & 1 != 0,
        box_mirror: input.u8() & 1 != 0,
        paragraph: usize::from(input.u8() % 4)..usize::from(input.u8() % 4),
    };
    let cols = usize::from(input.u8() % 20);
    if let Ok(order) = Order::from_parts(vec![None, Some(row)], cols) {
        let again = Order::from_parts(order.to_parts(), cols).expect("an order's own parts");
        assert_eq!(again, order);
    }
}

fuzz_target!(|data: &[u8]| {
    let mut input = Bytes(data);
    if input.u8() % 2 == 0 {
        stream(&mut input);
    } else {
        parts(&mut input);
    }
});
