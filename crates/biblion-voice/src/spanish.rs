//! How Spanish sounds. It is written almost as it is said, so rules are
//! enough: letters to sounds (in the phonetic alphabet) and the stress.

/// Said without stress, leaning on the word that follows.
const LIGHT: [&str; 50] = [
    "a", "al", "ante", "aunque", "bajo", "como", "con", "cuando", "de", "del", "desde", "donde", "e", "el", "en", "entre", "hacia", "hasta", "la", "las", "le", "les", "lo", "los", "me", "mi", "mis",
    "ni", "nos", "o", "os", "para", "pero", "por", "porque", "pues", "que", "quien", "se", "si", "sin", "sobre", "su", "sus", "te", "tu", "tus", "u", "un", "y",
];

fn strong(c: char) -> bool {
    "aeoáéóíú".contains(c)
}

fn vowel(c: char) -> bool {
    strong(c) || "iuü".contains(c)
}

fn plain(c: char) -> char {
    match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        c => c,
    }
}

/// Where the voice rests: the place of the stressed vowel.
fn stress(w: &[char]) -> Option<usize> {
    if let Some(i) = w.iter().position(|c| "áéíóú".contains(*c)) {
        return Some(i);
    }
    // The main vowel of each syllable.
    let mut centres: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < w.len() {
        // "y" at the end of "muy" is one more vowel; "qu" and "gu" hide theirs.
        let silent = w[i] == 'u' && i > 0 && (w[i - 1] == 'q' || w[i - 1] == 'g') && w.get(i + 1).is_some_and(|c| "eiéí".contains(*c));
        if !vowel(w[i]) || silent {
            i += 1;
            continue;
        }
        let start = i;
        while i < w.len() && vowel(w[i]) {
            i += 1;
        }
        let strong_ones: Vec<usize> = (start..i).filter(|&k| strong(w[k])).collect();
        if strong_ones.is_empty() {
            centres.push(i - 1); // "viuda", "ruido": the second one
        } else {
            centres.extend(strong_ones); // "caer" has two
        }
    }
    let last = *w.last()?;
    let back = if centres.len() > 1 && (vowel(last) || last == 'n' || last == 's') { 2 } else { 1 };
    centres.len().checked_sub(back).map(|k| centres[k])
}

/// The sounds of a word in lower case. `before` is the last sound said.
fn word(text: &str, america: bool, before: Option<char>) -> String {
    let w: Vec<char> = text.chars().collect();
    // "rápidamente" keeps the stress of "rápida".
    let stem = w.len().checked_sub(5).filter(|&n| n > 2 && w[n..] == ['m', 'e', 'n', 't', 'e']);
    let (first, second) = match stem {
        Some(n) => (Some(n + 1), stress(&w[..n])),
        None => (stress(&w).filter(|_| !LIGHT.contains(&text)), None),
    };
    let at = |i: usize| w.get(i).copied().unwrap_or(' ');
    let soft = |c: char| "eiéí".contains(c);
    let mut out = String::new();
    let mut i = 0;
    while i < w.len() {
        let c = w[i];
        let last = out.chars().last().or(before);
        // "b", "d" and "g" are soft, unless after a rest or a nasal.
        let hard = last.is_none_or(|l| "mnŋɲ,.;:!?—…\"()".contains(l));
        let mut used = 1;
        if vowel(c) {
            let on = |i: usize| first == Some(i) || second == Some(i);
            let weak = |i: usize| "iuü".contains(at(i)) && !on(i);
            let lone_before = i == 0 || !vowel(w[i - 1]) || w[i - 1] == 'u' && i > 1 && (w[i - 2] == 'q' || w[i - 2] == 'g') && soft(c);
            if weak(i) && vowel(at(i + 1)) && lone_before {
                out.push(if c == 'i' { 'j' } else { 'w' });
            } else {
                if on(i) {
                    out.push(if first == Some(i) { 'ˈ' } else { 'ˌ' });
                }
                let next = if at(i + 1) == 'y' && i + 2 == w.len() { 'i' } else { at(i + 1) };
                let glide = (weak(i + 1) || next == 'i' && at(i + 1) == 'y') && !vowel(at(i + 2)) && (strong(c) || on(i));
                used = if glide { 2 } else { 1 };
                match (plain(c), if glide { plain(next) } else { ' ' }) {
                    ('a', 'i') => out.push('I'),
                    ('a', 'u') => out.push('W'),
                    ('e', 'i') => out.push('A'),
                    (v, 'i') => out.extend([v, 'ɪ']),
                    (v, 'u') => out.extend([v, 'ʊ']),
                    (v, _) => out.push(v),
                }
            }
            i += used;
            continue;
        }
        match c {
            'b' | 'v' => out.push(if hard { 'b' } else { 'β' }),
            'c' if at(i + 1) == 'h' => {
                out.push('ʧ');
                used = 2;
            }
            'c' if soft(at(i + 1)) => out.push(if america { 's' } else { 'θ' }),
            'c' | 'k' => out.push('k'),
            'd' => out.push(if hard || last == Some('l') { 'd' } else { 'ð' }),
            'f' => out.push('f'),
            'g' if soft(at(i + 1)) => out.push('x'),
            'g' => {
                out.push(if hard { 'ɡ' } else { 'ɣ' });
                if at(i + 1) == 'u' && soft(at(i + 2)) {
                    used = 2;
                }
            }
            // "hielo", "hueso".
            'h' if at(i + 1) == 'i' && at(i + 2) == 'e' => {
                out.push('ʝ');
                used = 2;
            }
            'h' => {}
            'j' => out.push('x'),
            'l' if at(i + 1) == 'l' => {
                out.push(if america { 'ʝ' } else { 'ʎ' });
                used = 2;
            }
            'l' => out.push('l'),
            'm' => out.push('m'),
            'n' => out.push(match at(i + 1) {
                'c' if at(i + 2) == 'h' || soft(at(i + 2)) => 'n',
                'g' | 'k' | 'q' | 'j' | 'c' => 'ŋ',
                'b' | 'v' | 'p' => 'm',
                _ => 'n',
            }),
            'ñ' => out.push('ɲ'),
            'p' if at(i + 1) == 's' && i == 0 => {}
            'p' if at(i + 1) == 'h' => {
                out.push('f');
                used = 2;
            }
            'p' => out.push('p'),
            'q' => {
                out.push('k');
                if at(i + 1) == 'u' && soft(at(i + 2)) {
                    used = 2;
                }
            }
            'r' if at(i + 1) == 'r' => {
                out.push('r');
                used = 2;
            }
            'r' => out.push(if i == 0 || "lns".contains(w[i - 1]) { 'r' } else { 'ɾ' }),
            's' if i == 0 && at(1) == 'h' => {
                out.push('ʃ');
                used = 2;
            }
            's' | 'ç' => out.push(if "bdglmnv".contains(at(i + 1)) && c == 's' { 'z' } else { 's' }),
            't' => out.push('t'),
            'w' => out.push('w'),
            'x' if i == 0 => out.push('s'),
            'x' => out.push_str("ks"),
            'y' if w.len() == 1 => out.push('i'),
            'y' if vowel(at(i + 1)) => out.push('ʝ'),
            'y' => out.push('i'),
            'z' => out.push(if america { 's' } else { 'θ' }),
            _ => {}
        }
        i += used;
    }
    out
}

/// What is said for a letter alone, or for "DVD".
fn letter(c: char) -> &'static str {
    match c {
        'a' => "a", 'b' => "be", 'c' => "ce", 'd' => "de", 'e' => "e", 'f' => "efe", 'g' => "ge", 'h' => "hache", 'i' => "i", 'j' => "jota", 'k' => "ka", 'l' => "ele", 'm' => "eme", 'n' => "ene",
        'ñ' => "eñe", 'o' => "o", 'p' => "pe", 'q' => "ku", 'r' => "erre", 's' => "ese", 't' => "te", 'u' => "u", 'v' => "uve", 'w' => "uve doble", 'x' => "equis", 'y' => "i griega", 'z' => "zeta",
        _ => "",
    }
}

pub fn sounds(text: &str, america: bool) -> String {
    let text = crate::numbers::spell(text, false);
    let mut out = String::new();
    let mut now = String::new();
    for c in text.chars().chain([' ']) {
        if c.is_alphabetic() || c.is_numeric() {
            now.push(c);
            continue;
        }
        if !now.is_empty() {
            let low = now.to_lowercase();
            let said = |out: &mut String, w: &str| {
                let before = out.chars().rev().find(|c| *c != ' ');
                let w = word(w, america, before);
                out.push_str(&w);
            };
            if low.chars().any(vowel) || low == "y" {
                // Letters of other languages, as the nearest of ours.
                let low: String = low.chars().map(|c| match c { 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a', 'è' | 'ê' | 'ë' => 'e', 'ì' | 'î' | 'ï' => 'i', 'ò' | 'ô' | 'ö' | 'õ' => 'o', 'ù' | 'û' => 'u', c => c }).collect();
                said(&mut out, &low);
            } else {
                for (i, l) in low.chars().flat_map(|c| letter(c).split(' ')).filter(|l| !l.is_empty()).enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    said(&mut out, l);
                }
            }
            now.clear();
        }
        crate::kokoro::mark(&mut out, c);
    }
    out.trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        for (text, spain, america) in [
            ("hola", "ˈola", "ˈola"),
            ("casa", "kˈasa", "kˈasa"),
            ("canción", "kanθjˈon", "kansjˈon"),
            ("guitarra", "ɡitˈara", "ɡitˈara"),
            ("pingüino", "piŋɡwˈino", "piŋɡwˈino"),
            ("queso", "kˈeso", "kˈeso"),
            ("calle", "kˈaʎe", "kˈaʝe"),
            ("muchacho", "muʧˈaʧo", "muʧˈaʧo"),
            ("hidalgo", "iðˈalɣo", "iðˈalɣo"),
            ("hielo", "ʝˈelo", "ʝˈelo"),
            ("hueso", "wˈeso", "wˈeso"),
            ("aire", "ˈIɾe", "ˈIɾe"),
            ("soy", "sˈoɪ", "sˈoɪ"),
            ("muy", "mˈuɪ", "mˈuɪ"),
            ("país", "paˈis", "paˈis"),
            ("ruido", "rwˈiðo", "rwˈiðo"),
            ("causa", "kˈWsa", "kˈWsa"),
            ("examen", "eksˈamen", "eksˈamen"),
            ("mismo", "mˈizmo", "mˈizmo"),
            ("ciudad", "θjuðˈað", "sjuðˈað"),
            ("veintitrés", "bAntitɾˈes", "bAntitɾˈes"),
            ("leer", "leˈeɾ", "leˈeɾ"),
            ("rápidamente", "rˌapiðamˈente", "rˌapiðamˈente"),
            ("enviar", "embjˈaɾ", "embjˈaɾ"),
        ] {
            assert_eq!((sounds(text, false).as_str(), sounds(text, true).as_str()), (spain, america), "{text}");
        }
    }

    #[test]
    fn sentences() {
        assert_eq!(sounds("—¿Quién anda ahí?", false), "— kjˈen ˈanda aˈi?");
        assert_eq!(sounds("En un lugar de la Mancha,", false), "en un luɣˈaɾ ðe la mˈanʧa,");
        assert_eq!(sounds("el DVD y 2", true), "el de ˈuβe ðe i ðˈos");
        assert_eq!(sounds("", false), "");
    }
}
