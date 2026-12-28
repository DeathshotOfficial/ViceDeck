// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! Aircraft that come on top of the game's own: what a pack holds and how the
//! title's list of an archive grows by its files. No game in here, see
//! `aircraft_game.rs` for that.
//!
//! A pack is one file, `%LOCALAPPDATA%\ViceDeck\aircraft\*.vda`: lines of text,
//! then the bytes the title will ask for. The archives stay as they are; the
//! new files are given places past an archive's end, where nothing is ever
//! read otherwise.
//!
//! How a list is laid out, and that an entry can be put at its end, was found
//! by OpenSix (https://github.com/mybugga/OpenSix, GPL-3.0, its
//! plugins/larp/larp_addons.cpp and larp_redirects.cpp), which this follows.

use std::borrow::Cow;

const MAGIC: &[u8; 8] = b"VDAIR001";
/// The title's mark at the start of an archive's list: RPF9.
pub const LIST_MARK: u32 = 0x5250_4639;
pub const HEADER: usize = 0x40;

const CHUNKS: u64 = 0xE0C1_2D7A_5D48_84C5;
const NEEDS: u64 = 0x97C2_7D97_4803_FFEC;
const FLOATS: u64 = 0xD07A_10F0_4686_160D;
const KEPT_ELSEWHERE: u16 = 1;

/// Bytes past the end of one of the title's archives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// The archive's own size, by which its handle is told.
    pub archive: u64,
    /// Where they are, for whoever reads the archive.
    pub from: u64,
    /// Where they are in the pack.
    at: usize,
    len: usize,
}

impl Piece {
    pub fn end(&self) -> u64 {
        self.from + self.len as u64
    }
}

/// A file of the title's that is read from another place.
#[derive(Clone, Debug, PartialEq)]
pub struct Moved {
    /// Both from the start of the list, after its header.
    pub record_at: usize,
    pub row_at: usize,
    pub record: Vec<u8>,
    pub kind: u8,
    pub chunks: Vec<u8>,
}

/// A file the title does not have.
#[derive(Clone, Debug, PartialEq)]
pub struct Added {
    pub kind: u8,
    pub chunks: Vec<u8>,
    pub rows: Vec<(u64, Vec<u8>)>,
}

/// What one archive's list gets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub archive: u64,
    pub moved: Vec<Moved>,
    pub added: Vec<Added>,
}

#[derive(Clone, Debug, Default)]
pub struct Pack {
    pub name: String,
    pub title: String,
    pub credit: String,
    /// Further ones in the same file, `also name|title|credit[|like]`.
    pub also: Vec<Head>,
    pub pieces: Vec<Piece>,
    pub changes: Vec<Change>,
    /// The flames of a jet with two engines: the joint the title draws its one
    /// flame at, and the two joints they are drawn at instead.
    pub flames: Option<(u32, [u32; 2])>,
    /// What each of those is made of, seen from its joint; none: the title's
    /// own as it is.
    pub plume: Vec<Puff>,
    bytes: Cow<'static, [u8]>,
}

/// One piece of a flame: how far right, ahead and up of its joint it starts,
/// metres, and how big it is beside the title's own. Then how much wider and
/// higher it is than round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    pub at: [f32; 3],
    pub size: f32,
    pub wide: f32,
    pub high: f32,
    /// How much longer its fire is than the usual.
    pub long: f32,
}

impl Puff {
    /// `right ahead up size [wide high [long]]`; nothing that is out of all bounds.
    pub fn read(line: &str) -> Option<Puff> {
        let n: Vec<f32> = line.split_whitespace().map(|w| w.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
        let (&[x, y, z, size], shape) = (n.first_chunk::<4>()?, &n[4..]);
        let (wide, high, long) = match shape {
            [] => (1.0, 1.0, 1.0),
            [w, h] => (*w, *h, 1.0),
            [w, h, l] => (*w, *h, *l),
            _ => return None,
        };
        let fits = [x, y, z].iter().all(|v| v.abs() <= 10.0) && [size, wide, high, long].iter().all(|v| (0.02..=5.0).contains(v));
        fits.then_some(Puff { at: [x, y, z], size, wide, high, long })
    }

    /// A file of them, one a line; `#` begins a remark. None when a line is
    /// not understood, or there are more than a jet needs.
    pub fn list(text: &str) -> Option<Vec<Puff>> {
        let lines = text.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty());
        lines.map(Puff::read).collect::<Option<Vec<_>>>().filter(|l| l.len() <= 8)
    }
}

/// A pack's first lines, without the rest of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Head {
    pub name: String,
    pub title: String,
    pub credit: String,
    /// The title's own one it is made after: it is listed beside that.
    pub like: String,
}

impl Head {
    fn also(line: &str) -> Option<Head> {
        let mut parts = line.splitn(4, '|').map(|p| p.trim().to_string());
        let head = Head { name: parts.next()?, title: parts.next()?, credit: parts.next()?, like: parts.next().unwrap_or_else(|| "lazer".into()) };
        (!head.name.is_empty() && !head.title.is_empty()).then_some(head)
    }

    /// All that a pack says it brings, without reading the rest of it.
    pub fn of(file: &std::path::Path) -> Vec<Head> {
        Head::first(file).unwrap_or_default()
    }

    fn first(file: &std::path::Path) -> Option<Vec<Head>> {
        use std::io::Read as _;
        let mut first = Vec::new();
        std::fs::File::open(file).ok()?.take(4096).read_to_end(&mut first).ok()?;
        let text = String::from_utf8_lossy(first.strip_prefix(MAGIC)?.get(4..)?).into_owned();
        let line = |what: &str| Some(text.lines().find_map(|l| l.strip_prefix(what))?.trim().to_string());
        let head = Head { name: line("name ")?, title: line("title ")?, credit: line("credit ").unwrap_or_default(), like: "lazer".into() };
        let mut all = vec![head];
        // Their lines come before the long ones; one cut off by the limit is not one.
        all.extend(text.split_inclusive('\n').filter(|l| l.ends_with('\n')).filter_map(|l| Head::also(l.strip_prefix("also ")?)));
        (!all[0].name.is_empty() && !all[0].title.is_empty()).then_some(all)
    }
}

fn hex(s: &str) -> Option<Vec<u8>> {
    if s.is_empty() || !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn mix(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

impl Pack {
    pub fn read(file: &[u8]) -> Result<Pack, String> {
        Pack::take(file.to_vec())
    }

    /// The same, keeping the file's own memory, or leaving it on the disk where
    /// it is: with a dozen aircraft in it that is hundreds of megabytes.
    pub fn take(file: impl Into<Cow<'static, [u8]>>) -> Result<Pack, String> {
        let file = file.into();
        let short = || "the file is cut short".to_string();
        if file.get(..8) != Some(MAGIC) {
            return Err("not an aircraft pack".into());
        }
        let len = u32::from_le_bytes(file.get(8..12).ok_or_else(short)?.try_into().map_err(|_| short())?) as usize;
        let text = file.get(12..12usize.saturating_add(len)).ok_or_else(short)?.to_vec();
        let text = String::from_utf8(text).map_err(|_| "its text is not text")?;
        let bytes = match file {
            Cow::Owned(mut own) => {
                own.drain(..12 + len);
                Cow::Owned(own)
            }
            Cow::Borrowed(there) => Cow::Borrowed(&there[12 + len..]),
        };
        let mut pack = Pack { bytes, ..Pack::default() };
        let mut sum = None;
        for line in text.lines() {
            let wrong = || format!("a line is not understood: {}", line.chars().take(60).collect::<String>());
            let (what, rest) = line.split_once(' ').ok_or_else(wrong)?;
            let words: Vec<&str> = rest.split_whitespace().collect();
            let num = |i: usize| words.get(i).and_then(|w| u64::from_str_radix(w, 16).ok());
            match what {
                "name" => pack.name = rest.into(),
                "title" => pack.title = rest.into(),
                "credit" => pack.credit = rest.into(),
                "also" => pack.also.push(Head::also(rest).filter(|_| pack.also.len() < 16).ok_or_else(wrong)?),
                "sum" => sum = num(0),
                "flames" => {
                    let joint = |i: usize| num(i).filter(|&n| n < 0x400).map(|n| n as u32);
                    let (Some(first), Some(second)) = (joint(0), joint(1)) else { return Err(wrong()) };
                    // Two numbers: the title's own stays where it is.
                    pack.flames = Some((first, joint(2).map_or([first, second], |third| [second, third])));
                }
                "puff" => pack.plume.push(Puff::read(rest).filter(|_| pack.plume.len() < 8).ok_or_else(wrong)?),
                "piece" => {
                    let (Some(archive), Some(from), Some(at), Some(len)) = (num(0), num(1), num(2), num(3)) else { return Err(wrong()) };
                    let (at, len) = (at as usize, len as usize);
                    if from < archive || len == 0 || at.checked_add(len).is_none_or(|end| end > pack.bytes.len()) {
                        return Err(wrong());
                    }
                    pack.pieces.push(Piece { archive, from, at, len });
                }
                "redirect" => {
                    let (Some(id), Some(record_at), Some(row_at)) = (num(0), num(1), num(2)) else { return Err(wrong()) };
                    let part = |i: usize| words.get(i).and_then(|w| hex(w));
                    let (Some(record), Some(kind), Some(chunks)) = (part(3), part(4), part(5)) else { return Err(wrong()) };
                    if kind.len() != 1 || record.len() < 20 || chunks.len() % 8 != 0 {
                        return Err(wrong());
                    }
                    let moved = Moved { record_at: record_at as usize, row_at: row_at as usize, record, kind: kind[0], chunks };
                    pack.change(id).moved.push(moved);
                }
                "add" => {
                    let (Some(id), Some(kind), Some(chunks)) =
                        (num(0), words.get(1).and_then(|w| hex(w)), words.get(2).and_then(|w| hex(w)))
                    else {
                        return Err(wrong());
                    };
                    let rows = words[3..]
                        .iter()
                        .map(|w| w.split_once('=').and_then(|(id, row)| Some((u64::from_str_radix(id, 16).ok()?, hex(row)?))))
                        .collect::<Option<Vec<_>>>()
                        .ok_or_else(wrong)?;
                    if kind.len() != 1 || chunks.len() % 8 != 0 || rows.is_empty() {
                        return Err(wrong());
                    }
                    pack.change(id).added.push(Added { kind: kind[0], chunks, rows });
                }
                _ => return Err(wrong()),
            }
        }
        if pack.name.is_empty() || pack.pieces.is_empty() || pack.changes.is_empty() {
            return Err("something is missing in it".into());
        }
        if sum != Some(mix(&pack.bytes)) {
            return Err("its bytes are not the ones it was made with".into());
        }
        Ok(pack)
    }

    fn change(&mut self, archive: u64) -> &mut Change {
        let i = self.changes.iter().position(|c| c.archive == archive).unwrap_or_else(|| {
            self.changes.push(Change { archive, ..Change::default() });
            self.changes.len() - 1
        });
        &mut self.changes[i]
    }

    /// The model names of all it brings.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str()).chain(self.also.iter().map(|h| h.name.as_str()))
    }

    /// The bytes at `offset` past an archive's end, `len` at most.
    pub fn at(&self, offset: u64, len: usize) -> Option<&[u8]> {
        let p = self.pieces.iter().find(|p| p.from <= offset && offset < p.end())?;
        let skip = (offset - p.from) as usize;
        self.bytes.get(p.at + skip..p.at + (skip.saturating_add(len)).min(p.len))
    }

    /// How long an archive of `size` bytes is to be taken for.
    pub fn length(&self, size: u64) -> Option<u64> {
        self.pieces.iter().filter(|p| p.archive == size).map(Piece::end).max()
    }
}

/// An archive's list as the title holds it: its header, the columns it has,
/// for each file its row in each column, and the columns' data.
#[derive(Clone, Copy)]
pub struct List<'a> {
    pub header: &'a [u8],
    pub columns: &'a [u8],
    pub index: &'a [u8],
    pub data: &'a [u8],
}

/// What a header says of the sizes: (columns, those in the list, files, bytes
/// of a row number).
pub fn shape(header: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let (columns, elsewhere) = (u16_at(header, 0x20)? as usize, u16_at(header, 0x22)? as usize);
    let (files, wide) = (u32_at(header, 0x24)? as usize, *header.get(0x2C)? as usize);
    let here = columns.checked_sub(elsewhere).filter(|&n| n > 0)?;
    (columns <= 16 && matches!(wide, 1 | 2 | 4) && files < 0x10_0000).then_some((columns, here, files, wide))
}

pub struct Grown {
    pub bytes: Vec<u8>,
    pub columns: usize,
    pub index: usize,
    pub data: usize,
    /// The first new file's number.
    pub first: usize,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

fn put(b: &mut [u8], at: usize, what: &[u8]) -> Option<()> {
    b.get_mut(at..at + what.len())?.copy_from_slice(what);
    Some(())
}

/// The row number at `at` of an index, `None` for no row.
fn row_number(index: &[u8], at: usize, wide: usize) -> Option<Option<usize>> {
    let none = u32::MAX >> (32 - 8 * wide);
    let b = index.get(at * wide..at * wide + wide)?;
    let n = b.iter().rev().fold(0u32, |n, &x| n << 8 | u32::from(x));
    Some((n != none).then_some(n as usize))
}

struct Column {
    id: u64,
    described: usize,
    count: usize,
    from: usize,
    row: usize,
    new_count: usize,
    new_from: usize,
    /// Where its variable parts lie in the old data, and go in the new.
    parts: Option<(usize, usize)>,
    new_parts: usize,
}

impl Column {
    fn has_parts(&self) -> bool {
        matches!(self.id, CHUNKS | NEEDS | FLOATS)
    }

    /// How long the part a row points at is.
    fn part(&self, row: &[u8]) -> Option<usize> {
        let n = u32_at(row, 4)? as usize;
        Some(match self.id {
            CHUNKS => (n & 0xFFFF) * *row.get(6)? as usize,
            FLOATS => n * 4,
            _ => {
                let (count, wide) = (n & 0x1FFF_FFFF, n >> 29);
                if count > 0 && !matches!(wide, 1 | 2 | 4) {
                    return None;
                }
                count * wide
            }
        })
    }
}

fn up(n: usize, to: usize) -> usize {
    n.div_ceil(to) * to
}

/// The list with `added` at its end. Every file it had keeps its number and
/// its rows, so whatever the title remembers of them stays right.
pub fn grow(list: List, added: &[Added]) -> Result<Grown, &'static str> {
    const BAD: &str = "the list is not laid out as known";
    let (columns, here, files, wide) = shape(list.header).ok_or(BAD)?;
    let total = files + added.len();
    if added.is_empty() || wide < 4 && total >= (1 << (8 * wide)) - 1 {
        return Err("the list has no room for more files");
    }
    let mut cols = Vec::with_capacity(here);
    for c in 0..columns {
        let d = c * 24;
        let (Some(id), Some(count), Some(from), Some(row), Some(flags)) = (
            u64_at(list.columns, d),
            u32_at(list.columns, d + 8),
            u32_at(list.columns, d + 12),
            u16_at(list.columns, d + 16),
            u16_at(list.columns, d + 18),
        ) else {
            return Err(BAD);
        };
        if flags & KEPT_ELSEWHERE != 0 {
            continue;
        }
        let (count, from, row) = (count as usize, from as usize, row as usize);
        if row == 0 || count.checked_mul(row).and_then(|n| n.checked_add(from)).is_none_or(|end| end > list.data.len()) {
            return Err(BAD);
        }
        cols.push(Column { id, described: d, count, from, row, new_count: count, new_from: 0, parts: None, new_parts: 0 });
    }
    if cols.len() != here || list.index.len() < files * here * wide {
        return Err(BAD);
    }
    // The variable parts of the old rows, as one stretch for each column.
    for col in cols.iter_mut().filter(|c| c.has_parts()) {
        if col.row != 8 {
            return Err(BAD);
        }
        for r in 0..col.count {
            let at = col.from + r * 8;
            let row = &list.data[at..at + 8];
            let len = col.part(row).ok_or(BAD)?;
            if len == 0 {
                continue;
            }
            let start = at + u32_at(row, 0).ok_or(BAD)? as usize;
            if start + len > list.data.len() {
                return Err(BAD);
            }
            let (a, b) = col.parts.unwrap_or((start, start));
            col.parts = Some((a.min(start), b.max(start + len)));
        }
    }
    // Each new file's row in each column. A list of what it needs or of its
    // sizes is the one of the file it was made after: that file's row serves.
    let mut rows = vec![None; added.len() * here];
    for (f, file) in added.iter().enumerate() {
        for (k, col) in cols.iter_mut().enumerate() {
            let given = file.rows.iter().find(|(id, _)| *id == col.id).map(|(_, row)| row);
            if given.is_some_and(|r| r.len() != col.row) {
                return Err("a row of the new file has the wrong size");
            }
            if !matches!(col.id, NEEDS | FLOATS) && (given.is_some() || col.id == CHUNKS && !file.chunks.is_empty()) {
                rows[f * here + k] = Some(col.new_count);
                col.new_count += 1;
            }
        }
        if let Some((id, _)) = file.rows.iter().find(|(id, _)| !cols.iter().any(|c| c.id == *id)) {
            let _ = id;
            return Err("the list lacks a column of the new file");
        }
        let after: Vec<(usize, &Vec<u8>)> = cols
            .iter()
            .enumerate()
            .filter(|(_, c)| matches!(c.id, NEEDS | FLOATS))
            .filter_map(|(k, c)| Some((k, &file.rows.iter().find(|(id, _)| *id == c.id)?.1)))
            .collect();
        if after.is_empty() {
            continue;
        }
        let mut found: Option<Vec<usize>> = None;
        for stock in 0..files {
            let same: Option<Vec<usize>> = after
                .iter()
                .map(|&(k, bytes)| {
                    let r = row_number(list.index, stock * here + k, wide)??;
                    let at = cols[k].from + r * 8;
                    (r < cols[k].count && list.data.get(at..at + 8)? == bytes.as_slice()).then_some(r)
                })
                .collect();
            if let Some(same) = same {
                if found.as_ref().is_some_and(|f| *f != same) {
                    return Err("two files could be the one it was made after");
                }
                found = Some(same);
            }
        }
        let found = found.ok_or("the file it was made after is not there")?;
        for ((k, _), r) in after.iter().zip(found) {
            rows[f * here + k] = Some(r);
        }
    }
    if !cols.iter().any(|c| c.id == CHUNKS) {
        return Err(BAD);
    }
    // Where everything goes: the columns, their parts, the new files' chunks.
    let mut at = 0;
    for col in &mut cols {
        col.new_from = at;
        at = up(at + col.new_count * col.row, 8);
    }
    for col in &mut cols {
        if let Some((a, b)) = col.parts {
            col.new_parts = up(at, 16) + a % 16;
            at = col.new_parts + (b - a);
        }
    }
    let mut chunks_at = up(at, 16);
    let data_len = chunks_at + added.iter().map(|a| a.chunks.len()).sum::<usize>();
    let columns_at = HEADER;
    let index_at = columns_at + up(columns * 24, 16);
    let data_at = index_at + up(total * here * wide, 16);
    let mut bytes = vec![0u8; data_at + data_len + 16];
    let mut fill = |bytes: &mut Vec<u8>| -> Option<()> {
        put(bytes, 0, list.header.get(..HEADER)?)?;
        put(bytes, 0x24, &(total as u32).to_le_bytes())?;
        put(bytes, columns_at, list.columns.get(..columns * 24)?)?;
        put(bytes, index_at, &list.index[..files * here * wide])?;
        for col in &cols {
            put(bytes, columns_at + col.described + 8, &(col.new_count as u32).to_le_bytes())?;
            put(bytes, columns_at + col.described + 12, &(col.new_from as u32).to_le_bytes())?;
            put(bytes, data_at + col.new_from, &list.data[col.from..col.from + col.count * col.row])?;
            let Some((a, b)) = col.parts else { continue };
            put(bytes, data_at + col.new_parts, &list.data[a..b])?;
            for r in 0..col.count {
                let (old, new) = (col.from + r * 8, col.new_from + r * 8);
                let row = &list.data[old..old + 8];
                let away = match col.part(row)? {
                    0 => 0,
                    _ => col.new_parts + (old + u32_at(row, 0)? as usize - a) - new,
                };
                put(bytes, data_at + new, &(away as u32).to_le_bytes())?;
            }
        }
        for (f, file) in added.iter().enumerate() {
            for (k, col) in cols.iter().enumerate() {
                let number = rows[f * here + k];
                let n = number.map_or(u32::MAX, |r| r as u32).to_le_bytes();
                put(bytes, index_at + ((files + f) * here + k) * wide, &n[..wide])?;
                let Some(r) = number.filter(|_| !matches!(col.id, NEEDS | FLOATS)) else { continue };
                let row = col.new_from + r * col.row;
                if col.id == CHUNKS {
                    put(bytes, data_at + chunks_at, &file.chunks)?;
                    put(bytes, data_at + row, &((chunks_at - row) as u32).to_le_bytes())?;
                    put(bytes, data_at + row + 4, &((file.chunks.len() / 8) as u16).to_le_bytes())?;
                    put(bytes, data_at + row + 6, &[8, file.kind])?;
                    chunks_at += file.chunks.len();
                } else {
                    put(bytes, data_at + row, &file.rows.iter().find(|(id, _)| *id == col.id)?.1)?;
                }
            }
        }
        Some(())
    };
    fill(&mut bytes).ok_or(BAD)?;
    Ok(Grown { bytes, columns: columns_at, index: index_at, data: data_at, first: files })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: u64 = 0x73BC_B72D_CE74_F11F;
    const RECORDS: u64 = 0xBA18_0AFB_232D_1B4B;

    struct Owned {
        header: Vec<u8>,
        columns: Vec<u8>,
        index: Vec<u8>,
        data: Vec<u8>,
    }

    impl Owned {
        fn list(&self) -> List<'_> {
            List { header: &self.header, columns: &self.columns, index: &self.index, data: &self.data }
        }

        fn of(g: &Grown) -> Owned {
            let (columns, here, files, wide) = shape(&g.bytes).unwrap();
            Owned {
                header: g.bytes[..HEADER].to_vec(),
                columns: g.bytes[g.columns..g.columns + columns * 24].to_vec(),
                index: g.bytes[g.index..g.index + files * here * wide].to_vec(),
                data: g.bytes[g.data..].to_vec(),
            }
        }

        /// All a file has: for each column its row, a row's part instead of
        /// the way to it.
        fn file(&self, n: usize) -> Vec<(u64, Vec<u8>)> {
            let (columns, here, _, wide) = shape(&self.header).unwrap();
            let mut out = Vec::new();
            let mut k = 0;
            for c in 0..columns {
                let d = &self.columns[c * 24..];
                if u16_at(d, 18).unwrap() & KEPT_ELSEWHERE != 0 {
                    continue;
                }
                let (id, from, row) = (u64_at(d, 0).unwrap(), u32_at(d, 12).unwrap() as usize, u16_at(d, 16).unwrap() as usize);
                if let Some(r) = row_number(&self.index, n * here + k, wide).unwrap() {
                    assert!(r < u32_at(d, 8).unwrap() as usize);
                    let at = from + r * row;
                    let mut bytes = self.data[at..at + row].to_vec();
                    let col = Column { id, described: 0, count: 0, from, row, new_count: 0, new_from: 0, parts: None, new_parts: 0 };
                    if col.has_parts() {
                        let len = col.part(&bytes).unwrap();
                        let part = at + u32_at(&bytes, 0).unwrap() as usize;
                        bytes.drain(..4);
                        if len > 0 {
                            bytes.extend(&self.data[part..part + len]);
                        }
                    }
                    out.push((id, bytes));
                }
                k += 1;
            }
            out
        }
    }

    /// Three files; the second needs two others and has two sizes.
    fn small() -> Owned {
        let mut header = vec![0u8; HEADER];
        header[..4].copy_from_slice(&LIST_MARK.to_le_bytes());
        header[0x20] = 6;
        header[0x22] = 1;
        header[0x24] = 3;
        header[0x2C] = 1;
        let mut data = Vec::new();
        let mut columns = Vec::new();
        let mut column = |id: u64, count: u32, row: u16, flags: u16, bytes: &[u8], data: &mut Vec<u8>| {
            columns.extend(id.to_le_bytes());
            columns.extend(count.to_le_bytes());
            columns.extend((data.len() as u32).to_le_bytes());
            columns.extend(row.to_le_bytes());
            columns.extend(flags.to_le_bytes());
            columns.extend([0; 4]);
            data.extend(bytes);
            data.resize(up(data.len(), 8), 0);
        };
        let names: Vec<u8> = (1..=3u64).flat_map(|n| (n * 0x1111).to_le_bytes()).collect();
        column(NAMES, 3, 8, 0, &names, &mut data);
        let mut needs = 0u32.to_le_bytes().to_vec();
        needs.extend((1u32 << 29 | 2).to_le_bytes());
        column(NEEDS, 1, 8, 0, &needs, &mut data);
        column(RECORDS, 3, 20, 0, &(0..60).collect::<Vec<u8>>(), &mut data);
        let mut floats = 0u32.to_le_bytes().to_vec();
        floats.extend(2u32.to_le_bytes());
        column(FLOATS, 1, 8, 0, &floats, &mut data);
        let chunks: Vec<u8> = (0..3u16).flat_map(|n| [0, 0, 0, 0, (n + 1) as u8, 0, 8, 2]).collect();
        column(CHUNKS, 3, 8, 0, &chunks, &mut data);
        column(0x99, 7, 8, KEPT_ELSEWHERE, &[], &mut data);
        // The parts, and the ways to them.
        let at = |c: usize| u32_at(&columns, c * 24 + 12).unwrap() as usize;
        let (needs, floats, chunks) = (at(1), at(3), at(4));
        for (row, part) in [
            (needs, vec![0u8, 2]),
            (floats, [1.0f32, 2.0].iter().flat_map(|x| x.to_le_bytes()).collect()),
            (chunks, vec![0xA1; 8]),
            (chunks + 8, vec![0xA2; 16]),
            (chunks + 16, vec![0xA3; 24]),
        ] {
            let away = (data.len() - row) as u32;
            data[row..row + 4].copy_from_slice(&away.to_le_bytes());
            data.extend(part);
        }
        let index = vec![0, 255, 0, 255, 0, 1, 0, 1, 0, 1, 2, 255, 2, 255, 2];
        Owned { header, columns, index, data }
    }

    fn like_the_second(list: &Owned) -> Added {
        let row = |c: usize| {
            let d = u32_at(&list.columns, c * 24 + 12).unwrap() as usize;
            list.data[d..d + 8].to_vec()
        };
        Added {
            kind: 2,
            chunks: vec![0xB7; 24],
            rows: vec![(NAMES, vec![7; 8]), (NEEDS, row(1)), (FLOATS, row(3)), (RECORDS, vec![9; 20])],
        }
    }

    /// Nothing about the old files is different, and the new ones are whole.
    fn check(before: &Owned, added: &[Added]) {
        let grown = grow(before.list(), added).unwrap();
        let after = Owned::of(&grown);
        let files = shape(&before.header).unwrap().2;
        assert_eq!((grown.first, shape(&after.header).unwrap().2), (files, files + added.len()));
        for n in 0..files {
            assert_eq!(before.file(n), after.file(n), "file {n}");
        }
        for (f, file) in added.iter().enumerate() {
            let got = after.file(files + f);
            for (id, row) in &file.rows {
                let have = &got.iter().find(|(g, _)| g == id).expect("a column of the new file").1;
                if matches!(*id, NEEDS | FLOATS) {
                    assert_eq!(have[..4], row[4..]);
                } else {
                    assert_eq!(have, row);
                }
            }
            let chunks = &got.iter().find(|(id, _)| *id == CHUNKS).unwrap().1;
            assert_eq!((&chunks[2..4], &chunks[4..]), (&[8, file.kind][..], &file.chunks[..]));
        }
    }

    #[test]
    fn the_mark_is_the_titles() {
        assert_eq!(LIST_MARK.to_le_bytes(), *b"9FPR");
    }

    #[test]
    fn a_list_grows_and_keeps_what_it_had() {
        let list = small();
        assert_eq!(list.file(1).len(), 5);
        let one = like_the_second(&list);
        check(&list, std::slice::from_ref(&one));
        check(&list, &[one.clone(), Added { rows: vec![(NAMES, vec![8; 8])], ..one.clone() }]);
        // And a list that has grown once grows again.
        let again = Owned::of(&grow(list.list(), &[one]).unwrap());
        check(&again, &[Added { kind: 2, chunks: vec![1; 8], rows: vec![(NAMES, vec![5; 8])] }]);
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        let list = small();
        let good = like_the_second(&list);
        assert!(grow(list.list(), &[]).is_err());
        let wrong = Added { rows: vec![(NAMES, vec![1; 7])], ..good.clone() };
        assert!(grow(list.list(), &[wrong]).is_err());
        let stranger = Added { rows: vec![(NEEDS, vec![3; 8])], ..good.clone() };
        assert!(grow(list.list(), &[stranger]).is_err());
        let unknown = Added { rows: vec![(0x1234, vec![3; 8])], ..good.clone() };
        assert!(grow(list.list(), &[unknown]).is_err());
        let many: Vec<Added> = (0..260).map(|_| Added { rows: vec![(NAMES, vec![1; 8])], ..good.clone() }).collect();
        assert!(grow(list.list(), &many).is_err());
        // Cut short anywhere, it is an error and never a panic.
        for n in 0..list.data.len() {
            let _ = grow(List { data: &list.data[..n], ..list.list() }, std::slice::from_ref(&good));
        }
        for n in 0..list.columns.len() {
            assert!(grow(List { columns: &list.columns[..n], ..list.list() }, std::slice::from_ref(&good)).is_err());
        }
        for n in 0..list.index.len() {
            assert!(grow(List { index: &list.index[..n], ..list.list() }, std::slice::from_ref(&good)).is_err());
        }
    }

    fn pack(text: &str, bytes: &[u8]) -> Vec<u8> {
        let text = format!("{text}sum {:x}\n", mix(bytes));
        [MAGIC.as_slice(), &(text.len() as u32).to_le_bytes(), text.as_bytes(), bytes].concat()
    }

    #[test]
    fn a_pack_is_read_and_answers() {
        let text = "name vdx\ntitle A Jet\npiece 64 1000 0 6\npiece c8 2000 6 4\nadd 1F 02 0102030405060708 0A=0B0C\n\
                    redirect 1F 10 20 0102030405060708090A0B0C0D0E0F1011121314 03 0102030405060708\n";
        let p = Pack::read(&pack(text, b"abcdefWXYZ")).unwrap();
        assert_eq!((p.title.as_str(), p.changes.len(), p.changes[0].added.len(), p.changes[0].moved.len()), ("A Jet", 1, 1, 1));
        assert_eq!(p.at(0x1000, 3), Some(&b"abc"[..]));
        assert_eq!(p.at(0x1004, 100), Some(&b"ef"[..]));
        assert_eq!(p.at(0x2001, 2), Some(&b"XY"[..]));
        assert_eq!((p.at(0x1006, 1), p.at(0xFFF, 1), p.at(0, 1)), (None, None, None));
        assert_eq!((p.length(100), p.length(200), p.length(5)), (Some(0x1006), Some(0x2004), None));
    }

    #[test]
    fn a_packs_first_lines_are_enough_for_the_menu() {
        let path = std::env::temp_dir().join(format!("vicedeck-head-{}", std::process::id()));
        let long = vec![0xFFu8; 5000];
        std::fs::write(&path, pack("name vdx\ntitle A Jet\ncredit Somebody\npiece 64 1000 0 6\n", &long)).unwrap();
        let head = &Head::of(&path)[0];
        assert_eq!((head.name.as_str(), head.title.as_str(), head.credit.as_str()), ("vdx", "A Jet", "Somebody"));
        std::fs::write(&path, b"something else").unwrap();
        assert_eq!(Head::of(&path), []);
        // Several in one file: the menu's list and the pack's own agree.
        let both = "name vdx\ntitle A Jet\ncredit Somebody\nalso vdy|A Heli (Night)|Somebody Else|valkyrie\npiece 64 1000 0 6\nadd 1F 02 0102030405060708 0A=0B0C\n";
        let file = pack(both, b"abcdef");
        std::fs::write(&path, &file).unwrap();
        let heads = Head::of(&path);
        assert_eq!(heads.iter().map(|h| (h.name.as_str(), h.title.as_str())).collect::<Vec<_>>(), [("vdx", "A Jet"), ("vdy", "A Heli (Night)")]);
        assert_eq!(heads.iter().map(|h| (h.credit.as_str(), h.like.as_str())).collect::<Vec<_>>(), [("", "lazer"), ("Somebody Else", "valkyrie")].map(|(c, l)| (if c.is_empty() { "Somebody" } else { c }, l)));
        assert_eq!(Pack::read(&file).unwrap().names().collect::<Vec<_>>(), ["vdx", "vdy"]);
        assert!(Pack::read(&pack(&both.replace("also vdy|", "also |"), b"abcdef")).is_err());
        assert!(Pack::read(&pack(&both.replace("vdy|A Heli (Night)|", "vdy "), b"abcdef")).is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_damaged_pack_is_refused() {
        let good = pack("name vdx\npiece 64 1000 0 6\nadd 1F 02 0102030405060708 0A=0B0C\n", b"abcdef");
        assert!(Pack::read(&good).is_ok());
        for n in 0..good.len() {
            assert!(Pack::read(&good[..n]).is_err(), "{n}");
        }
        let mut other = good.clone();
        *other.last_mut().unwrap() ^= 1;
        assert!(Pack::read(&other).is_err());
        // Past the end of its own bytes, or inside an archive.
        assert!(Pack::read(&pack("name v\npiece 64 1000 0 7\nadd 1F 02 0102030405060708 0A=0B\n", b"abcdef")).is_err());
        assert!(Pack::read(&pack("name v\npiece 64 10 0 6\nadd 1F 02 0102030405060708 0A=0B\n", b"abcdef")).is_err());
    }

    /// With the title's own lists (VICEDECK_LISTS, a folder of them read out
    /// of the player's archives) and the pack made for them (VICEDECK_PACK).
    #[test]
    #[ignore = "needs the player's own game"]
    fn the_pack_fits_the_titles_own_lists() {
        let pack = Pack::read(&std::fs::read(std::env::var("VICEDECK_PACK").unwrap()).unwrap()).unwrap();
        let mut fitted = 0;
        for f in std::fs::read_dir(std::env::var("VICEDECK_LISTS").unwrap()).unwrap().flatten() {
            let bytes = std::fs::read(f.path()).unwrap();
            let id = u64_at(&bytes, 0x10).unwrap();
            let Some(change) = pack.changes.iter().find(|c| c.archive == id) else { continue };
            let (columns, here, files, wide) = shape(&bytes).unwrap();
            // The first column in a list is the plain files' one.
            let first = bytes.windows(8).position(|w| w == [0x89, 0x09, 0xC5, 0xF2, 0xFA, 0x0D, 0xF7, 0x33]).unwrap();
            let index = first + columns * 24;
            let data = up(index + files * here * wide, 8);
            let list = Owned {
                header: bytes[..HEADER].to_vec(),
                columns: bytes[first..index].to_vec(),
                index: bytes[index..index + files * here * wide].to_vec(),
                data: bytes[data..].to_vec(),
            };
            if !change.added.is_empty() {
                check(&list, &change.added);
            }
            for m in &change.moved {
                let row = &bytes[HEADER + m.row_at..];
                assert_eq!((row[6], row[7]), (8, m.kind));
                assert!(m.chunks.len() / 8 <= u16_at(row, 4).unwrap() as usize);
                assert!(HEADER + m.record_at + m.record.len() <= bytes.len());
            }
            fitted += 1;
            println!("{}: {} files, {} added, {} moved", f.path().display(), files, change.added.len(), change.moved.len());
        }
        assert!(fitted >= 3, "{fitted}");
    }
}
