//! Adds glyphs of its own to a TrueType face, after every glyph the face
//! already has: their outlines go into the `glyf` and `loca` tables, their
//! widths into `hmtx`, their characters into each full-Unicode subtable of
//! `cmap`, and their names into `post`. The counts and extremes that
//! `maxp`, `hhea` and `head` keep are brought up to date. Every other
//! table, and every byte of the face's own glyphs, stays as it was.
//!
//! The build adds Cullet Mono's segmented digits this way, after the
//! patcher, so that FontForge never reads and writes the patched face a
//! second time: a second pass through FontForge rewrites the boxes of
//! hundreds of the patcher's glyphs, rounded anew, and changes nothing the
//! digits need.

use std::collections::BTreeSet;

use crate::digits::Glyph;
use crate::sfnt::{Font, slice, u16_at, u32_at, unicode, usize_of};

/// A table's tag and its new bytes.
pub type Table = ([u8; 4], Vec<u8>);

/// One glyph to add: the character it draws, its name for the `post`
/// table, its outline and its advance width.
pub struct Added {
    pub character: u32,
    pub name: String,
    pub glyph: Glyph,
    pub advance: u16,
}

fn i16_at(bytes: &[u8], at: usize) -> Result<i16, String> {
    Ok(i16::from_be_bytes(u16_at(bytes, at)?.to_be_bytes()))
}

fn put_u16(bytes: &mut [u8], at: usize, v: u16) -> Result<(), String> {
    let slot = bytes
        .get_mut(at..at.saturating_add(2))
        .ok_or_else(|| format!("a table ends before offset {at}"))?;
    slot.copy_from_slice(&v.to_be_bytes());
    Ok(())
}

fn put_i16(bytes: &mut [u8], at: usize, v: i16) -> Result<(), String> {
    put_u16(bytes, at, u16::from_be_bytes(v.to_be_bytes()))
}

fn table<'a>(font: &Font<'a>, tag: &[u8; 4]) -> Result<&'a [u8], String> {
    font.table(tag).ok_or_else(|| {
        format!(
            "the face has no {} table",
            String::from_utf8_lossy(tag).trim_end()
        )
    })
}

/// The tables of `font` that change when the glyphs `added` join it, each
/// with its new bytes, for [`Font::rewrite`]. Fails when a character of
/// `added` is mapped already, or when the face's tables are laid out in a
/// way this step does not write.
pub fn add(font: &Font, added: &[Added]) -> Result<Vec<Table>, String> {
    let old = font.glyph_count()?;
    let first = usize::from(old);
    let count = u16::try_from(first.saturating_add(added.len()))
        .map_err(|_| "the face would have more than 65535 glyphs".to_owned())?;
    let mapped = font.mapping()?;
    for a in added {
        if mapped.contains_key(&a.character) {
            return Err(format!(
                "the face already maps U+{:04X}, which the build adds",
                a.character
            ));
        }
    }
    let cmap = with_characters(
        table(font, b"cmap")?,
        &added
            .iter()
            .zip(old..)
            .map(|(a, g)| (a.character, g))
            .collect::<Vec<_>>(),
    )?;
    let post = with_names(
        table(font, b"post")?,
        old,
        &added.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
    )?;
    let encoded: Vec<Vec<u8>> = added
        .iter()
        .map(|a| a.glyph.encode())
        .collect::<Result<_, _>>()?;

    // glyf and loca: each new glyph starts where the last glyph ends
    let head = table(font, b"head")?;
    let long = u16_at(head, 50)? == 1;
    let (_, end) = font.glyph_range(old.saturating_sub(1))?;
    let glyf = slice(table(font, b"glyf")?, 0, end)?;
    let align = if long { 4 } else { 2 };
    if end % align != 0 {
        return Err(format!(
            "the glyf table's last glyph ends at {end}, off its alignment"
        ));
    }
    let loca_old = table(font, b"loca")?;
    let width = if long { 4 } else { 2 };
    let mut loca = slice(loca_old, 0, first.saturating_add(1).saturating_mul(width))?.to_vec();
    let mut glyf = glyf.to_vec();
    for bytes in &encoded {
        glyf.extend(bytes);
        glyf.resize(glyf.len().next_multiple_of(align), 0);
        if long {
            let at = u32::try_from(glyf.len()).map_err(|_| "the glyf table passes 4 GiB")?;
            loca.extend(at.to_be_bytes());
        } else {
            let at = u16::try_from(glyf.len() / 2).map_err(|_| "the glyf table passes 128 KiB")?;
            loca.extend(at.to_be_bytes());
        }
    }

    // hmtx and hhea
    let mut hhea = table(font, b"hhea")?.to_vec();
    let metrics = usize::from(u16_at(&hhea, 34)?);
    let hmtx_old = table(font, b"hmtx")?;
    let hmtx_len = metrics
        .saturating_mul(4)
        .saturating_add(first.saturating_sub(metrics).saturating_mul(2));
    let mut hmtx = slice(hmtx_old, 0, hmtx_len)?.to_vec();
    let last_advance = u16_at(hmtx_old, metrics.saturating_sub(1).saturating_mul(4))?;
    let all_long = metrics == first;
    let mut max_advance = u16_at(&hhea, 10)?;
    let mut min_lsb = i16_at(&hhea, 12)?;
    let mut min_rsb = i16_at(&hhea, 14)?;
    let mut max_extent = i16_at(&hhea, 16)?;
    for a in added {
        let (x0, _, x1, _) = a.glyph.bounds();
        if all_long {
            hmtx.extend(a.advance.to_be_bytes());
        } else if a.advance != last_advance {
            return Err(format!(
                "U+{:04X} is {} units wide, but the face's glyphs after its last full metric are {last_advance} wide",
                a.character, a.advance
            ));
        }
        hmtx.extend(x0.to_be_bytes());
        let advance = i32::from(a.advance);
        max_advance = max_advance.max(a.advance);
        min_lsb = min_lsb.min(x0);
        let rsb = i16::try_from(advance - i32::from(x1)).unwrap_or(i16::MIN);
        min_rsb = min_rsb.min(rsb);
        max_extent = max_extent.max(x1);
    }
    if all_long {
        put_u16(&mut hhea, 34, count)?;
    }
    put_u16(&mut hhea, 10, max_advance)?;
    put_i16(&mut hhea, 12, min_lsb)?;
    put_i16(&mut hhea, 14, min_rsb)?;
    put_i16(&mut hhea, 16, max_extent)?;

    // maxp: the glyph count, and the most points and contours a glyph has
    let mut maxp = table(font, b"maxp")?.to_vec();
    put_u16(&mut maxp, 4, count)?;
    if u32_at(&maxp, 0)? == 0x0001_0000 {
        let points = added
            .iter()
            .map(|a| a.glyph.contours.iter().map(Vec::len).sum::<usize>())
            .max()
            .unwrap_or(0);
        let contours = added
            .iter()
            .map(|a| a.glyph.contours.len())
            .max()
            .unwrap_or(0);
        for (at, most) in [(6, points), (8, contours)] {
            let most = u16::try_from(most).unwrap_or(u16::MAX);
            let now = u16_at(&maxp, at)?;
            put_u16(&mut maxp, at, now.max(most))?;
        }
    }

    // head: the box of every glyph
    let mut head = head.to_vec();
    for a in added {
        let (x0, y0, x1, y1) = a.glyph.bounds();
        for (at, v, keep_less) in [
            (36, x0, true),
            (38, y0, true),
            (40, x1, false),
            (42, y1, false),
        ] {
            let now = i16_at(&head, at)?;
            put_i16(
                &mut head,
                at,
                if keep_less { now.min(v) } else { now.max(v) },
            )?;
        }
    }

    Ok(vec![
        (*b"glyf", glyf),
        (*b"loca", loca),
        (*b"hmtx", hmtx),
        (*b"hhea", hhea),
        (*b"maxp", maxp),
        (*b"head", head),
        (*b"cmap", cmap),
        (*b"post", post),
    ])
}

/// The `cmap` table `table` with `added`, each a character and its glyph,
/// mapped in every full-Unicode subtable of format 12. The characters must
/// lie past the Basic Multilingual Plane, which a format 4 subtable maps,
/// and the table must have a full-Unicode subtable. Subtables that several
/// records share stay shared, and every subtable keeps its place.
pub fn with_characters(table: &[u8], added: &[(u32, u16)]) -> Result<Vec<u8>, String> {
    if let Some((c, _)) = added.iter().find(|(c, _)| *c <= 0xFFFF) {
        return Err(format!(
            "U+{c:04X} lies in the Basic Multilingual Plane, whose cmap subtable the build does not write"
        ));
    }
    let count = usize::from(u16_at(table, 2)?);
    let mut records = Vec::with_capacity(count);
    for i in 0..count {
        let at = 4usize.saturating_add(i.saturating_mul(8));
        records.push((
            u16_at(table, at)?,
            u16_at(table, at.saturating_add(2))?,
            usize_of(u32_at(table, at.saturating_add(4))?),
        ));
    }
    let offsets: BTreeSet<usize> = records.iter().map(|r| r.2).collect();
    let offsets: Vec<usize> = offsets.into_iter().collect();
    let mut subtables = Vec::with_capacity(offsets.len());
    let mut grew = false;
    for (i, &at) in offsets.iter().enumerate() {
        let end = offsets
            .get(i.saturating_add(1))
            .copied()
            .unwrap_or(table.len());
        let bytes = table
            .get(at..end)
            .ok_or("a cmap subtable lies past the table")?;
        let full = records
            .iter()
            .any(|&(p, e, o)| o == at && unicode(p, e) && u16_at(bytes, 0) == Ok(12));
        if full {
            subtables.push(format12_with(bytes, added)?);
            grew = true;
        } else {
            subtables.push(bytes.to_vec());
        }
    }
    if !grew {
        return Err("the cmap table has no full-Unicode subtable of format 12".into());
    }
    let mut out = Vec::new();
    out.extend(slice(table, 0, 4)?);
    let mut placed = Vec::with_capacity(subtables.len());
    let mut at = 4usize.saturating_add(count.saturating_mul(8));
    for bytes in &subtables {
        placed.push(at);
        at = at.saturating_add(bytes.len());
    }
    for &(platform, encoding, offset) in &records {
        let i = offsets.iter().position(|&o| o == offset).unwrap_or(0);
        let new = u32::try_from(placed.get(i).copied().unwrap_or(0))
            .map_err(|_| "the cmap table passes 4 GiB")?;
        out.extend(platform.to_be_bytes());
        out.extend(encoding.to_be_bytes());
        out.extend(new.to_be_bytes());
    }
    for bytes in subtables {
        out.extend(bytes);
    }
    Ok(out)
}

/// A format 12 subtable with `added` mapped: runs of consecutive
/// characters on consecutive glyphs become one group each, placed among
/// the subtable's groups in order of character.
fn format12_with(sub: &[u8], added: &[(u32, u16)]) -> Result<Vec<u8>, String> {
    let groups = usize_of(u32_at(sub, 12)?);
    let mut all: Vec<(u32, u32, u32)> = Vec::with_capacity(groups.saturating_add(1));
    for g in 0..groups {
        let at = 16usize.saturating_add(g.saturating_mul(12));
        all.push((
            u32_at(sub, at)?,
            u32_at(sub, at.saturating_add(4))?,
            u32_at(sub, at.saturating_add(8))?,
        ));
    }
    let mut sorted: Vec<(u32, u16)> = added.to_vec();
    sorted.sort_unstable();
    let mut runs: Vec<(u32, u32, u32)> = Vec::new();
    for (c, g) in sorted {
        let g = u32::from(g);
        match runs.last_mut() {
            Some(run) if run.1.checked_add(1) == Some(c) && run.2 + (c - run.0) == g => run.1 = c,
            _ => runs.push((c, c, g)),
        }
    }
    all.extend(runs);
    all.sort_unstable();
    for pair in all.windows(2) {
        if pair[1].0 <= pair[0].1 {
            return Err(format!(
                "U+{:04X} is mapped twice in a cmap subtable",
                pair[1].0
            ));
        }
    }
    let length = all.len().saturating_mul(12).saturating_add(16);
    let mut out = Vec::with_capacity(length);
    out.extend(12u16.to_be_bytes());
    out.extend(slice(sub, 2, 2)?);
    out.extend(
        u32::try_from(length)
            .map_err(|_| "a cmap subtable passes 4 GiB")?
            .to_be_bytes(),
    );
    out.extend(slice(sub, 8, 4)?);
    out.extend(u32::try_from(all.len()).unwrap_or(u32::MAX).to_be_bytes());
    for (start, end, glyph) in all {
        for v in [start, end, glyph] {
            out.extend(v.to_be_bytes());
        }
    }
    Ok(out)
}

/// The `post` table `table` with `names` for the glyphs from `first` on.
/// A table of version 2.0 lists a name for each glyph, so the names join
/// its list; a table of version 3.0 lists none and stays as it is.
pub fn with_names(table: &[u8], first: u16, names: &[&str]) -> Result<Vec<u8>, String> {
    match u32_at(table, 0)? {
        0x0003_0000 => return Ok(table.to_vec()),
        0x0002_0000 => {}
        v => {
            return Err(format!(
                "the post table is of version {v:#010x}, which the build does not write"
            ));
        }
    }
    let count = u16_at(table, 32)?;
    if count != first {
        return Err(format!(
            "the post table names {count} glyphs, where the face has {first}"
        ));
    }
    let indices = 34usize.saturating_add(usize::from(count).saturating_mul(2));
    let strings = table
        .get(indices..)
        .ok_or("the post table ends in its list of names")?;
    let mut own = 0usize;
    let mut at = 0usize;
    while at < strings.len() {
        at = at
            .saturating_add(usize::from(strings[at]))
            .saturating_add(1);
        own = own.saturating_add(1);
    }
    let mut out = slice(table, 0, 32)?.to_vec();
    let total = u16::try_from(usize::from(count).saturating_add(names.len()))
        .map_err(|_| "the post table would name more than 65535 glyphs")?;
    out.extend(total.to_be_bytes());
    out.extend(slice(table, 34, indices.saturating_sub(34))?);
    for i in 0..names.len() {
        let index = u16::try_from(258usize.saturating_add(own).saturating_add(i))
            .ok()
            .filter(|&v| v <= 32767)
            .ok_or("the post table would hold more than 32,510 names of its own")?;
        out.extend(index.to_be_bytes());
    }
    out.extend(strings);
    for name in names {
        let len = u8::try_from(name.len())
            .map_err(|_| format!("the glyph name {name} is longer than 255 bytes"))?;
        out.push(len);
        out.extend(name.as_bytes());
    }
    Ok(out)
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use crate::sfnt::assemble;

    /// A face laid out as FontForge lays out Cullet Mono: `chars` mapped to
    /// glyphs 1, 2, ... by a format 4 subtable for the BMP and a format 12
    /// subtable for all of Unicode, each shared by its Unicode and Windows
    /// records, and a Macintosh subtable after them; four full metrics in
    /// `hmtx`, the rest of the glyphs 500 units wide; long `loca` offsets;
    /// and a `post` table of version 2.0 with a name of its own for each
    /// glyph past the first.
    fn face(chars: &[u32]) -> Vec<u8> {
        let n = u16::try_from(chars.len() + 1).unwrap();
        let mut glyf = Vec::new();
        let mut loca = Vec::new();
        for g in 0..n {
            loca.extend(u32::try_from(glyf.len()).unwrap().to_be_bytes());
            if g > 0 {
                let x = i16::try_from(g).unwrap();
                let square = Glyph {
                    contours: vec![vec![(x, 0), (x, 100), (x + 100, 100), (x + 100, 0)]],
                };
                glyf.extend(square.encode().unwrap());
                glyf.resize(glyf.len().next_multiple_of(4), 0);
            }
        }
        loca.extend(u32::try_from(glyf.len()).unwrap().to_be_bytes());
        let mut hmtx = Vec::new();
        for g in 0..n {
            if g < 4 {
                hmtx.extend(500u16.to_be_bytes());
            }
            hmtx.extend(i16::try_from(g).unwrap().to_be_bytes());
        }
        let mut head = vec![0u8; 54];
        head[50..52].copy_from_slice(&1u16.to_be_bytes());
        head[40..42].copy_from_slice(&200i16.to_be_bytes());
        head[42..44].copy_from_slice(&100i16.to_be_bytes());
        let mut hhea = vec![0u8; 36];
        hhea[10..12].copy_from_slice(&500u16.to_be_bytes());
        hhea[14..16].copy_from_slice(&100i16.to_be_bytes());
        hhea[16..18].copy_from_slice(&200i16.to_be_bytes());
        hhea[34..36].copy_from_slice(&n.min(4).to_be_bytes());
        let mut maxp = vec![0u8; 32];
        maxp[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        maxp[4..6].copy_from_slice(&n.to_be_bytes());
        maxp[6..8].copy_from_slice(&4u16.to_be_bytes());
        maxp[8..10].copy_from_slice(&1u16.to_be_bytes());
        let mut post = vec![0u8; 32];
        post[0..4].copy_from_slice(&0x0002_0000u32.to_be_bytes());
        post.extend(n.to_be_bytes());
        post.extend(0u16.to_be_bytes());
        for g in 1..n {
            post.extend((257 + g).to_be_bytes());
        }
        for g in 1..n {
            let name = format!("g{g}");
            post.push(u8::try_from(name.len()).unwrap());
            post.extend(name.as_bytes());
        }
        let cmap = cmap(chars);
        let tables: [([u8; 4], &[u8]); 9] = [
            (*b"head", &head),
            (*b"hhea", &hhea),
            (*b"maxp", &maxp),
            (*b"OS/2", b"untouched"),
            (*b"hmtx", &hmtx),
            (*b"cmap", &cmap),
            (*b"loca", &loca),
            (*b"glyf", &glyf),
            (*b"post", &post),
        ];
        assemble(0x0001_0000, &tables)
    }

    fn cmap(chars: &[u32]) -> Vec<u8> {
        let bmp: Vec<(u16, u16)> = chars
            .iter()
            .zip(1u16..)
            .filter_map(|(&c, g)| Some((u16::try_from(c).ok()?, g)))
            .collect();
        let segs = bmp.len() + 1;
        let mut f4 = Vec::new();
        for v in [
            4u16,
            u16::try_from(16 + 8 * segs).unwrap(),
            0,
            u16::try_from(2 * segs).unwrap(),
            0,
            0,
            0,
        ] {
            f4.extend(v.to_be_bytes());
        }
        for &(c, _) in &bmp {
            f4.extend(c.to_be_bytes());
        }
        f4.extend(0xFFFFu16.to_be_bytes());
        f4.extend(0u16.to_be_bytes());
        for &(c, _) in &bmp {
            f4.extend(c.to_be_bytes());
        }
        f4.extend(0xFFFFu16.to_be_bytes());
        for &(c, g) in &bmp {
            f4.extend(g.wrapping_sub(c).to_be_bytes());
        }
        f4.extend(1u16.to_be_bytes());
        f4.extend(vec![0u8; 2 * segs]);
        let mut f12 = Vec::new();
        f12.extend(12u16.to_be_bytes());
        f12.extend(0u16.to_be_bytes());
        f12.extend(u32::try_from(16 + 12 * chars.len()).unwrap().to_be_bytes());
        f12.extend(0u32.to_be_bytes());
        f12.extend(u32::try_from(chars.len()).unwrap().to_be_bytes());
        for (&c, g) in chars.iter().zip(1u32..) {
            for v in [c, c, g] {
                f12.extend(v.to_be_bytes());
            }
        }
        let mac = [0u8, 6, 0, 12, 0, 0, 0, 0x20, 0, 1, 0, 1];
        let base = 4 + 5 * 8;
        let at4 = u32::try_from(base).unwrap();
        let at12 = at4 + u32::try_from(f4.len()).unwrap();
        let at6 = at12 + u32::try_from(f12.len()).unwrap();
        let mut t = vec![0, 0, 0, 5];
        for (p, e, at) in [
            (0u16, 3u16, at4),
            (0, 4, at12),
            (1, 0, at6),
            (3, 1, at4),
            (3, 10, at12),
        ] {
            t.extend(p.to_be_bytes());
            t.extend(e.to_be_bytes());
            t.extend(at.to_be_bytes());
        }
        t.extend(f4);
        t.extend(f12);
        t.extend(mac);
        t
    }

    fn digit(c: u32, x: i16) -> Added {
        Added {
            character: c,
            name: format!("u{c:04X}"),
            glyph: Glyph {
                contours: vec![
                    vec![(x, 20), (x, 300), (x + 60, 300), (x + 60, 20)],
                    vec![(x, 340), (x, 646), (x + 60, 646), (x + 60, 340)],
                ],
            },
            advance: 500,
        }
    }

    #[test]
    fn added_glyphs_follow_the_face_s_own() {
        let before = face(&[0x41, 0x42, 0x43, 0xF0001]);
        let font = Font::parse(&before).unwrap();
        let added = [digit(0x1FBF0, 62), digit(0x1FBF1, 400)];
        let tables = add(&font, &added).unwrap();
        let replace: Vec<([u8; 4], &[u8])> =
            tables.iter().map(|(t, b)| (*t, b.as_slice())).collect();
        let after = font.rewrite(&replace);
        let new = Font::parse(&after).unwrap();
        assert_eq!(new.glyph_count().unwrap(), 7);
        let map: Vec<(u32, u16)> = new.mapping().unwrap().into_iter().collect();
        assert_eq!(
            map,
            [
                (0x41, 1),
                (0x42, 2),
                (0x43, 3),
                (0x1FBF0, 5),
                (0x1FBF1, 6),
                (0xF0001, 4)
            ]
        );
        // the face's own glyphs keep their bytes and places
        let (old_glyf, new_glyf) = (font.table(b"glyf").unwrap(), new.table(b"glyf").unwrap());
        for g in 0..5 {
            let (s, e) = font.glyph_range(g).unwrap();
            assert_eq!(new.glyph_range(g).unwrap(), (s, e), "glyph {g}");
            assert_eq!(new_glyf[s..e], old_glyf[s..e], "glyph {g}");
        }
        let (s, e) = new.glyph_range(5).unwrap();
        let encoded = added[0].glyph.encode().unwrap();
        assert_eq!(&new_glyf[s..s + encoded.len()], &encoded[..]);
        assert_eq!(e % 4, 0);
        assert_eq!(new.bounds(6).unwrap(), Some((400, 20, 460, 646)));
        assert_eq!(new.advance(6).unwrap(), 500);
        // hmtx: the two left side bearings after the face's own
        let hmtx = new.table(b"hmtx").unwrap();
        assert_eq!(hmtx.len(), 4 * 4 + 2 * 3);
        assert_eq!(&hmtx[18..22], &[0, 62, 1, 144]);
        assert_eq!(u16_at(new.table(b"hhea").unwrap(), 34).unwrap(), 4);
        // maxp, hhea and head take the new extremes
        let maxp = new.table(b"maxp").unwrap();
        assert_eq!(&maxp[6..10], &[0, 8, 0, 2], "8 points in 2 contours");
        let hhea = new.table(b"hhea").unwrap();
        assert_eq!(
            i16_at(hhea, 14).unwrap(),
            40,
            "the least right side bearing"
        );
        assert_eq!(i16_at(hhea, 16).unwrap(), 460, "the furthest extent");
        let head = new.table(b"head").unwrap();
        assert_eq!(
            [36, 38, 40, 42].map(|at| i16_at(head, at).unwrap()),
            [0, 0, 460, 646]
        );
        // post names them; every other table keeps its bytes
        let post = new.table(b"post").unwrap();
        assert_eq!(u16_at(post, 32).unwrap(), 7);
        assert_eq!(
            &post[34 + 10..34 + 14],
            &[1, 6, 1, 7],
            "indices 262 and 263"
        );
        assert!(post.ends_with(b"\x02g4\x06u1FBF0\x06u1FBF1"));
        assert_eq!(new.table(b"OS/2").unwrap(), b"untouched");
        let cmap = new.table(b"cmap").unwrap();
        let old_cmap = font.table(b"cmap").unwrap();
        assert_eq!(cmap.len(), old_cmap.len() + 12, "one group for the run");
        assert_eq!(cmap[..4], old_cmap[..4]);
        let offset = |t: &[u8], r: usize| u32_at(t, 4 + 8 * r + 4).unwrap();
        assert_eq!(
            offset(cmap, 0),
            offset(cmap, 3),
            "BMP subtable still shared"
        );
        assert_eq!(
            offset(cmap, 1),
            offset(cmap, 4),
            "full subtable still shared"
        );
        assert_eq!(offset(cmap, 2), offset(old_cmap, 2) + 12);
        assert!(cmap.ends_with(&old_cmap[usize_of(offset(old_cmap, 2))..]));
    }

    #[test]
    fn a_face_with_a_full_metric_for_each_glyph_gets_one_for_each_new_glyph() {
        let before = face(&[0x41, 0x42]);
        let font = Font::parse(&before).unwrap();
        let tables = add(&font, &[digit(0x1FBF0, 62)]).unwrap();
        let replace: Vec<([u8; 4], &[u8])> =
            tables.iter().map(|(t, b)| (*t, b.as_slice())).collect();
        let after = font.rewrite(&replace);
        let new = Font::parse(&after).unwrap();
        assert_eq!(u16_at(new.table(b"hhea").unwrap(), 34).unwrap(), 4);
        assert_eq!(new.table(b"hmtx").unwrap().len(), 4 * 4);
        assert_eq!(new.advance(3).unwrap(), 500);
    }

    #[test]
    fn a_character_the_face_maps_already_is_refused() {
        let before = face(&[0x41, 0x1FBF0]);
        let font = Font::parse(&before).unwrap();
        let err = add(&font, &[digit(0x1FBF0, 62)]).err().unwrap();
        assert!(err.contains("already maps U+1FBF0"), "{err}");
        let err = add(&font, &[digit(0x43, 62)]).err().unwrap();
        assert!(err.contains("Basic Multilingual Plane"), "{err}");
    }

    #[test]
    fn a_width_the_short_metrics_cannot_give_is_refused() {
        let before = face(&[0x41, 0x42, 0x43, 0x44, 0x45]);
        let font = Font::parse(&before).unwrap();
        let mut wide = digit(0x1FBF0, 62);
        wide.advance = 600;
        let err = add(&font, &[wide]).err().unwrap();
        assert!(err.contains("600 units wide"), "{err}");
    }

    #[test]
    fn runs_of_characters_become_one_group() {
        let sub = {
            let mut t = Vec::new();
            t.extend(12u16.to_be_bytes());
            t.extend(0u16.to_be_bytes());
            t.extend(28u32.to_be_bytes());
            t.extend(0u32.to_be_bytes());
            t.extend(1u32.to_be_bytes());
            for v in [0x2_0000u32, 0x2_0001, 7] {
                t.extend(v.to_be_bytes());
            }
            t
        };
        let out = format12_with(&sub, &[(0x1FBF1, 11), (0x1FBF0, 10), (0x1FBF3, 12)]).unwrap();
        let groups: Vec<[u32; 3]> = (0..usize_of(u32_at(&out, 12).unwrap()))
            .map(|g| [0, 4, 8].map(|i| u32_at(&out, 16 + 12 * g + i).unwrap()))
            .collect();
        assert_eq!(
            groups,
            [
                [0x1FBF0, 0x1FBF1, 10],
                [0x1FBF3, 0x1FBF3, 12],
                [0x2_0000, 0x2_0001, 7]
            ]
        );
        assert_eq!(u32_at(&out, 4).unwrap(), 16 + 3 * 12);
        let twice = format12_with(&sub, &[(0x2_0001, 9)]).err().unwrap();
        assert!(twice.contains("mapped twice"), "{twice}");
    }
}
