//! The pieces of words a Pocket TTS model reads: a SentencePiece file, of the
//! "unigram" kind. Of all the ways to cut the text, the likeliest one.

use std::collections::HashMap;

pub struct Pieces {
    /// Number and score of each piece.
    known: HashMap<String, (i64, f32)>,
    /// What is not in the list is told byte by byte.
    bytes: [i64; 256],
    longest: usize,
    unknown: f32,
}

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Four([u8; 4]),
}

/// The fields of a protobuf message.
fn fields(mut b: &[u8]) -> Option<Vec<(u64, Field<'_>)>> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let (&x, rest) = b.split_first()?;
            *b = rest;
            n |= u64::from(x & 127) << shift;
            if x < 128 {
                return Some(n);
            }
        }
        None
    }
    let mut out = Vec::new();
    while !b.is_empty() {
        let key = varint(&mut b)?;
        let value = match key & 7 {
            0 => Field::Number(varint(&mut b)?),
            1 => {
                b = b.get(8..)?;
                continue;
            }
            2 => {
                let n = usize::try_from(varint(&mut b)?).ok()?;
                let body = b.get(..n)?;
                b = &b[n..];
                Field::Bytes(body)
            }
            5 => {
                let body = b.get(..4)?.try_into().ok()?;
                b = &b[4..];
                Field::Four(body)
            }
            _ => return None,
        };
        out.push((key >> 3, value));
    }
    Some(out)
}

impl Pieces {
    pub fn read(file: &[u8]) -> Option<Pieces> {
        let mut p = Pieces { known: HashMap::new(), bytes: [0; 256], longest: 1, unknown: 0.0 };
        let mut number = 0;
        for (field, value) in fields(file)? {
            let (1, Field::Bytes(piece)) = (field, value) else { continue };
            let (mut text, mut score, mut kind) = ("", 0.0, 1);
            for f in fields(piece)? {
                match f {
                    (1, Field::Bytes(b)) => text = std::str::from_utf8(b).ok()?,
                    (2, Field::Four(b)) => score = f32::from_le_bytes(b),
                    (3, Field::Number(n)) => kind = n,
                    _ => {}
                }
            }
            match kind {
                1 => {
                    p.longest = p.longest.max(text.chars().count());
                    p.unknown = p.unknown.min(score);
                    p.known.insert(text.into(), (number, score));
                }
                6 => {
                    let byte = u8::from_str_radix(text.strip_prefix("<0x")?.strip_suffix('>')?, 16).ok()?;
                    p.bytes[byte as usize] = number;
                }
                _ => {}
            }
            number += 1;
        }
        p.unknown -= 10.0;
        (!p.known.is_empty()).then_some(p)
    }

    pub fn ids(&self, text: &str) -> Vec<i64> {
        let text = format!("▁{}", text.replace(' ', "▁"));
        let starts: Vec<usize> = text.char_indices().map(|(i, _)| i).chain([text.len()]).collect();
        let n = starts.len() - 1;
        // Best score up to each character, and where its last piece starts.
        let mut best = vec![(f32::NEG_INFINITY, 0, None); n + 1];
        best[0].0 = 0.0;
        for from in 0..n {
            let so_far = best[from].0;
            for to in from + 1..=n.min(from + self.longest) {
                let piece = self.known.get(&text[starts[from]..starts[to]]);
                let score = match piece {
                    Some(&(_, s)) => s,
                    None if to == from + 1 => self.unknown,
                    None => continue,
                };
                if so_far + score > best[to].0 {
                    best[to] = (so_far + score, from, piece.map(|p| p.0));
                }
            }
        }
        let (mut out, mut at) = (Vec::new(), n);
        while at > 0 {
            let (_, from, id) = best[at];
            match id {
                Some(id) => out.push(id),
                None => out.extend(text[starts[from]..starts[at]].bytes().rev().map(|b| self.bytes[b as usize])),
            }
            at = from;
        }
        out.reverse();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str, score: f32, kind: u8) -> Vec<u8> {
        let mut body = vec![10, text.len() as u8];
        body.extend(text.as_bytes());
        body.push(21);
        body.extend(score.to_le_bytes());
        body.extend([24, kind]);
        [vec![10, body.len() as u8], body].concat()
    }

    #[test]
    fn the_likeliest_pieces() {
        let file = [piece("<unk>", 0.0, 2), piece("<0xC3>", 0.0, 6), piece("<0xB1>", 0.0, 6), piece("▁", -3.0, 1), piece("▁ca", -2.0, 1), piece("sa", -2.0, 1), piece("▁casa", -3.0, 1), piece("s", -5.0, 1), piece("a", -5.0, 1)].concat();
        let p = Pieces::read(&file).unwrap();
        assert_eq!(p.ids("casa"), [6]);
        assert_eq!(p.ids("casa sa"), [6, 3, 5]);
        assert_eq!(p.ids("cas"), [4, 7]);
        // "ñ" is not there: its two bytes.
        assert_eq!(p.ids("caña"), [4, 1, 2, 8]);
        assert!(Pieces::read(&file[..9]).is_none() && Pieces::read(b"").is_none());
    }
}
