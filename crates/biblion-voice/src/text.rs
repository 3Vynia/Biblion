//! What the models read. For Supertonic, plain characters between two marks
//! of language.

use unicode_normalization::UnicodeNormalization;

/// Characters that are not spoken, or have a simpler twin.
fn simple(c: char) -> Option<char> {
    Some(match c {
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        '“' | '”' | '„' | '«' | '»' => '"',
        '‘' | '’' | '‚' | '´' | '`' => '\'',
        '_' | '[' | ']' | '|' | '/' | '#' | '→' | '←' | '*' => ' ',
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{feff}' | '\\' => return None,
        c if c.is_whitespace() => ' ',
        c if c.is_control() => return None,
        c => c,
    })
}

pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 1);
    for c in text.chars().filter_map(simple).flat_map(|c| std::iter::once(c).nfkd()) {
        let last = out.chars().next_back();
        match c {
            ' ' if matches!(last, None | Some(' ')) => continue,
            // No space goes before these, and quotes come once.
            ',' | '.' | '!' | '?' | ';' | ':' if last == Some(' ') => {
                out.pop();
            }
            '"' | '\'' if last == Some(c) => continue,
            _ => {}
        }
        out.push(c);
    }
    out.truncate(out.trim_end().len());
    // Without an end, the last word is cut short.
    if out.chars().next_back().is_some_and(|c| !".!?;:,'\")}。」』】〉》".contains(c)) {
        out.push('.');
    }
    out
}

/// For the other two: the same words, with fewer kinds of quotes and dashes.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.nfkc() {
        let c = match c {
            '«' | '“' | '„' => '“',
            '»' | '”' => '”',
            '‘' | '’' | '‚' | '´' | '`' => '\'',
            '\u{2013}'..='\u{2015}' => '—',
            '\u{2010}'..='\u{2012}' | '\u{2212}' => '-',
            '_' | '[' | ']' | '|' | '/' | '#' | '*' | '\\' => ' ',
            '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{feff}' => continue,
            c if c.is_whitespace() => ' ',
            c if c.is_control() => continue,
            c => c,
        };
        if c != ' ' || !matches!(out.chars().next_back(), None | Some(' ')) {
            out.push(c);
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// The number of each character in the model, without those it does not know.
pub fn ids(text: &str, lang: &str, index: &[i32]) -> Vec<i64> {
    let id = |c: char| index.get(c as usize).copied().filter(|&i| i >= 0).map(i64::from);
    let mark = |s: String| s.chars().filter_map(id).collect::<Vec<_>>();
    let body = mark(clean(text));
    if body.is_empty() {
        return body;
    }
    [mark(format!("<{lang}>")), body, mark(format!("</{lang}>"))].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_made_simple() {
        assert_eq!(clean("  —¿Quién   anda ahí ?  "), "-¿Quie\u{301}n anda ahi\u{301}?");
        assert_eq!(clean("«Hola» , dijo…"), "\"Hola\", dijo...");
        assert_eq!(clean("sin final"), "sin final.");
        assert_eq!(clean("pala\u{ad}bra."), "palabra.");
        assert_eq!(clean(" \n "), "");
    }

    #[test]
    fn the_other_text() {
        assert_eq!(plain(" –«Hola»…  pala\u{ad}bra "), "—“Hola”... palabra");
    }

    #[test]
    fn unknown_characters_are_left_out() {
        let mut index = vec![-1; 128];
        for (i, c) in "<>/esab.".chars().enumerate() {
            index[c as usize] = i as i32;
        }
        // "ñ" is an "n" and a tilde, and neither is known here.
        assert_eq!(ids("añb", "es", &index), [0, 3, 4, 1, 5, 6, 7, 0, 2, 3, 4, 1]);
        assert!(ids("ñ", "es", &[-1; 128]).is_empty());
    }
}
