//! Forgiving search: when a search finds little or nothing, proposes the
//! same words spelled as the library spells them ("marqez" → "márquez").
//!
//! The words come from the titles, authors and series of the user's own
//! books, so nothing is downloaded and names no dictionary knows still work.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::formats::util::fold_diacritics;
use crate::Result;

/// A search spelled as the library spells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Correction {
    pub text: String,
    /// Books the corrected search finds.
    pub total: u64,
}

struct Word {
    /// Lowercase, without accents: what is compared.
    folded: Vec<char>,
    /// The commonest spelling in the library, with its accents.
    shown: String,
    books: u32,
}

/// Every word of the library's titles, authors and series.
pub struct Speller {
    /// Sorted by `folded`, so words starting with a prefix sit together.
    words: Vec<Word>,
}

/// Shorter words have too many neighbours to guess from.
const MIN_LETTERS: usize = 4;
/// A word in this many books or fewer may itself be a typo in a title…
const RARE: u32 = 5;
/// …when a neighbour is this many times more common.
const MUCH_COMMONER: u32 = 20;

fn words_of(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase)
}

impl Speller {
    pub fn load(conn: &Connection) -> Result<Self> {
        let mut spellings: HashMap<String, u32> = HashMap::new();
        let mut stmt = conn.prepare("SELECT title, authors, series FROM books WHERE missing = 0")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            for column in 0..3 {
                for word in row.get_ref(column)?.as_str_or_null().ok().flatten().into_iter().flat_map(words_of) {
                    if !word.chars().any(|c| c.is_ascii_digit()) {
                        *spellings.entry(word).or_default() += 1;
                    }
                }
            }
        }
        Ok(Self::new(spellings))
    }

    fn new(spellings: HashMap<String, u32>) -> Self {
        // "marquez" and "márquez" are one word; the commonest spelling is shown.
        let mut merged: HashMap<String, (String, u32, u32)> = HashMap::new();
        for (spelling, n) in spellings {
            let e = merged.entry(fold_diacritics(&spelling)).or_insert_with(|| (spelling.clone(), 0, 0));
            e.2 += n;
            if n > e.1 || (n == e.1 && spelling < e.0) {
                (e.0, e.1) = (spelling, n);
            }
        }
        let mut words: Vec<Word> =
            merged.into_iter().map(|(folded, (shown, _, books))| Word { folded: folded.chars().collect(), shown, books }).collect();
        words.sort_unstable_by(|a, b| a.folded.cmp(&b.folded));
        Self { words }
    }

    /// Uses of the words that start like this one: the search matches prefixes.
    fn uses(&self, prefix: &[char]) -> u32 {
        let from = self.words.partition_point(|w| w.folded.as_slice() < prefix);
        self.words[from..].iter().take_while(|w| w.folded.starts_with(prefix)).map(|w| w.books).fold(0, u32::saturating_add)
    }

    /// The likeliest intended word: the closest one, then the commonest.
    fn nearest(&self, word: &[char], max: usize) -> Option<&Word> {
        let mut rows = Rows::default();
        self.words
            .iter()
            .filter(|w| w.folded.len().abs_diff(word.len()) <= max)
            .filter_map(|w| Some((edits(word, &w.folded, max, &mut rows)?, w)))
            .filter(|(d, _)| *d > 0)
            // Equal distance: people rarely get the first letter wrong.
            .min_by_key(|(d, w)| (*d, w.folded[0] != word[0], std::cmp::Reverse(w.books)))
            .map(|(_, w)| w)
    }

    /// The text with its misspelled words corrected, or None when every word
    /// is known (or nothing close enough is).
    pub fn correct(&self, text: &str) -> Option<String> {
        let mut changed = false;
        let out: Vec<String> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|typed| {
                let word: Vec<char> = fold_diacritics(&typed.to_lowercase()).chars().collect();
                if word.len() < MIN_LETTERS || word.iter().any(char::is_ascii_digit) {
                    return typed.to_owned();
                }
                let uses = self.uses(&word);
                let max = if uses == 0 && word.len() >= 6 { 2 } else { 1 };
                let better = (uses <= RARE)
                    .then(|| self.nearest(&word, max))
                    .flatten()
                    .filter(|w| uses == 0 || w.books >= uses * MUCH_COMMONER);
                match better {
                    Some(w) => {
                        changed = true;
                        w.shown.clone()
                    }
                    None => typed.to_owned(),
                }
            })
            .collect();
        changed.then(|| out.join(" "))
    }
}

/// Working rows of `edits`, reused between words.
#[derive(Default)]
struct Rows {
    before: Vec<usize>,
    previous: Vec<usize>,
    current: Vec<usize>,
}

/// Letters added, dropped, changed or swapped with their neighbour to get
/// from `a` to `b`; None when more than `max`.
fn edits(a: &[char], b: &[char], max: usize, rows: &mut Rows) -> Option<usize> {
    let Rows { before, previous, current } = rows;
    for row in [&mut *before, &mut *previous, &mut *current] {
        row.clear();
        row.extend(0..=b.len());
    }
    for i in 1..=a.len() {
        current[0] = i;
        let mut best = i;
        for j in 1..=b.len() {
            let mut d = (previous[j] + 1).min(current[j - 1] + 1).min(previous[j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(before[j - 2] + 1);
            }
            current[j] = d;
            best = best.min(d);
        }
        // A swap can still reach back one row, hence the extra one.
        if best > max + 1 {
            return None;
        }
        std::mem::swap(before, previous);
        std::mem::swap(previous, current);
    }
    Some(previous[b.len()]).filter(|d| *d <= max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speller(words: &[(&str, u32)]) -> Speller {
        Speller::new(words.iter().map(|(w, n)| ((*w).to_owned(), *n)).collect())
    }

    #[test]
    fn counts_edits() {
        let d = |a: &str, b: &str, max| {
            let chars = |s: &str| s.chars().collect::<Vec<_>>();
            edits(&chars(a), &chars(b), max, &mut Rows::default())
        };
        assert_eq!(d("asimov", "asimov", 2), Some(0));
        assert_eq!(d("asimvo", "asimov", 1), Some(1), "a swap is one slip");
        assert_eq!(d("marqez", "marquez", 1), Some(1));
        assert_eq!(d("tolstoi", "tolkien", 2), None);
        assert_eq!(d("", "ab", 2), Some(2));
    }

    #[test]
    fn corrects_misspelled_words_only() {
        let s = speller(&[("márquez", 90), ("marquez", 40), ("marques", 150), ("garcía", 800), ("quijote", 45), ("soledad", 60), ("de", 9000)]);
        assert_eq!(s.correct("garcia marqez").as_deref(), Some("garcia márquez"), "the accent of the commonest spelling");
        assert_eq!(s.correct("Qijote").as_deref(), Some("quijote"));
        assert_eq!(s.correct("soldedad").as_deref(), Some("soledad"));
        // Known words, beginnings of words, and words nothing is close to.
        assert_eq!(s.correct("garcía"), None);
        assert_eq!(s.correct("marqu"), None);
        assert_eq!(s.correct("xylophone"), None);
        // Short words and numbers are left alone.
        assert_eq!(s.correct("da 1985"), None);
        assert_eq!(s.correct("  "), None);
    }

    #[test]
    fn a_typo_inside_a_title_still_leads_to_the_right_word() {
        let s = speller(&[("cerbantes", 2), ("cervantes", 160), ("harri", 4), ("harry", 30)]);
        assert_eq!(s.correct("cerbantes").as_deref(), Some("cervantes"));
        assert_eq!(s.correct("harri"), None, "not common enough to overrule a real word");
    }
}
