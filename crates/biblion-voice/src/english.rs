//! How English sounds: the lists of Misaki (Apache 2.0), and for the words
//! that are not there, its endings and some rules of thumb.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::VoiceError;

pub const LISTS: [&str; 2] = ["us_silver.json", "us_gold.json"];

pub struct English(HashMap<String, Box<str>>);

impl English {
    pub fn load(dir: &Path) -> Result<English, VoiceError> {
        let mut words = HashMap::new();
        // The second list is better: it goes over the first.
        for name in LISTS {
            let list: HashMap<String, Value> = serde_json::from_slice(&fs::read(dir.join(name))?).map_err(|e| VoiceError::Files(e.to_string()))?;
            words.extend(list.into_iter().filter_map(|(k, v)| {
                let sound = v.as_str().or_else(|| v["DEFAULT"].as_str())?;
                Some((k, sound.into()))
            }));
        }
        Ok(English(words))
    }

    fn listed(&self, word: &str) -> Option<String> {
        let low = word.to_lowercase();
        let first: String = low.chars().take(1).flat_map(char::to_uppercase).chain(low.chars().skip(1)).collect();
        [word, &low, &first].iter().find_map(|w| self.0.get(*w)).map(|s| s.to_string())
    }

    /// The word, or the one it comes from with its ending.
    fn known(&self, word: &str) -> Option<String> {
        if let Some(s) = self.listed(word) {
            return Some(s);
        }
        let low = word.to_lowercase();
        let base = |ending: &str| {
            let stem = low.strip_suffix(ending).filter(|s| s.len() > 2)?;
            let twice = stem.as_bytes()[stem.len() - 1] == stem.as_bytes()[stem.len() - 2];
            self.listed(stem).or_else(|| self.listed(&format!("{stem}e"))).or_else(|| stem.get(..stem.len() - 1).filter(|_| twice).and_then(|s| self.listed(s)))
        };
        if let Some(s) = low.strip_suffix("'s").or_else(|| low.strip_suffix("s'")).or_else(|| low.strip_suffix('s')).filter(|s| s.len() > 1).and_then(|s| self.listed(s)) {
            return Some(plural(s));
        }
        if let Some(s) = low.strip_suffix("ies").and_then(|s| self.listed(&format!("{s}y"))) {
            return Some(plural(s));
        }
        if let Some(s) = base("ed") {
            let end = match s.chars().last() {
                Some('t' | 'd') => "ɪd",
                Some(c) if "pkfθʃsʧ".contains(c) => "t",
                _ => "d",
            };
            return Some(s + end);
        }
        if let Some(s) = base("ing") {
            return Some(s + "ɪŋ");
        }
        if let Some(s) = base("ly").filter(|_| !low.ends_with("lly")) {
            return Some(s + "li");
        }
        None
    }

    fn word(&self, word: &str) -> String {
        if let Some(s) = self.known(word) {
            return s;
        }
        // "FBI", "TV".
        let capitals = word.chars().all(char::is_uppercase) && word.chars().count() <= 5;
        if capitals || !word.chars().any(|c| "aeiouyAEIOUYáéíóúàèâêîôûäëïöü".contains(c)) {
            return word.chars().filter_map(|c| self.listed(&c.to_uppercase().to_string())).collect::<Vec<_>>().join(" ");
        }
        // Two words in one: "firelight".
        for cut in 3..word.len().saturating_sub(2) {
            if let Some((a, b)) = word.split_at_checked(cut) {
                if let (Some(a), Some(b)) = (self.listed(a), self.listed(b)) {
                    return a + &b.replace('ˈ', "ˌ");
                }
            }
        }
        guess(&word.to_lowercase())
    }

    pub fn sounds(&self, text: &str) -> String {
        let text = crate::numbers::spell(text, true);
        let chars: Vec<char> = text.chars().collect();
        // Words with their apostrophes, and what is between them.
        let mut parts: Vec<(bool, String)> = Vec::new();
        for (i, &c) in chars.iter().enumerate() {
            let inside = c == '\'' && i > 0 && chars[i - 1].is_alphabetic() && chars.get(i + 1).is_some_and(|c| c.is_alphabetic());
            let letter = c.is_alphabetic() || inside;
            match parts.last_mut() {
                Some((l, p)) if *l == letter => p.push(c),
                _ => parts.push((letter, c.into())),
            }
        }
        let mut out = String::new();
        for (i, (is_word, part)) in parts.iter().enumerate() {
            if !is_word {
                part.chars().for_each(|c| crate::kokoro::mark(&mut out, c));
                continue;
            }
            let vowel = || parts.get(i + 2).is_some_and(|n| self.word(&n.1).trim_start_matches(['ˈ', 'ˌ']).starts_with(|c| "aæɑɔəɛɜɪiʊuʌAIOWYᵊ".contains(c)));
            match part.to_lowercase().as_str() {
                "the" => out.push_str(if vowel() { "ði" } else { "ðə" }),
                "a" if part == "a" || i == 0 || parts.get(i + 1).is_some_and(|p| p.1 == " ") => out.push('ɐ'),
                "to" => out.push_str(if vowel() { "tʊ" } else { "tə" }),
                _ => out.push_str(&self.word(part)),
            }
        }
        out.trim().into()
    }
}

fn plural(s: String) -> String {
    let end = match s.chars().last() {
        Some(c) if "szʃʒʧʤ".contains(c) => "ɪz",
        Some(c) if "ptkfθ".contains(c) => "s",
        _ => "z",
    };
    s + end
}

/// Letters to sounds, the longest rule first. Good enough for names.
const RULES: [(&str, &str); 92] = [
    ("tion", "ʃən"), ("sion", "ʒən"), ("ough", "O"), ("augh", "ɔ"), ("eigh", "A"), ("ture", "ʧəɹ"), ("ight", "It"), ("tch", "ʧ"), ("sch", "sk"), ("igh", "I"), ("eau", "O"), ("ear", "ɪɹ"),
    ("eer", "ɪɹ"), ("air", "ɛɹ"), ("our", "ɔɹ"), ("oor", "ɔɹ"), ("dge", "ʤ"), ("que", "k"), ("ch", "ʧ"), ("sh", "ʃ"), ("th", "θ"), ("ph", "f"), ("wh", "w"), ("gh", "ɡ"),
    ("ck", "k"), ("ng", "ŋ"), ("qu", "kw"), ("kn", "n"), ("wr", "ɹ"), ("ai", "A"), ("ay", "A"), ("ei", "A"), ("ey", "i"), ("ea", "i"), ("ee", "i"), ("ie", "i"),
    ("oa", "O"), ("ow", "O"), ("oe", "O"), ("oi", "Y"), ("oy", "Y"), ("ou", "W"), ("oo", "u"), ("au", "ɔ"), ("aw", "ɔ"), ("eu", "ju"), ("ew", "u"), ("ue", "u"),
    ("ar", "ɑɹ"), ("er", "əɹ"), ("ir", "ɜɹ"), ("or", "ɔɹ"), ("ur", "ɜɹ"), ("bb", "b"), ("cc", "k"), ("dd", "d"), ("ff", "f"), ("gg", "ɡ"), ("ll", "l"), ("mm", "m"),
    ("nn", "n"), ("pp", "p"), ("rr", "ɹ"), ("ss", "s"), ("tt", "t"), ("zz", "z"), ("a", "æ"), ("b", "b"), ("c", "k"), ("d", "d"), ("e", "ɛ"), ("f", "f"),
    ("g", "ɡ"), ("h", "h"), ("i", "ɪ"), ("j", "ʤ"), ("k", "k"), ("l", "l"), ("m", "m"), ("n", "n"), ("o", "ɑ"), ("p", "p"), ("q", "k"), ("r", "ɹ"),
    ("s", "s"), ("t", "t"), ("u", "ʌ"), ("v", "v"), ("w", "w"), ("x", "ks"), ("y", "i"), ("z", "z"),
];

fn guess(word: &str) -> String {
    let plain: String = word.chars().map(|c| match c { 'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'í' | 'ì' | 'î' | 'ï' => 'i', 'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o', 'ú' | 'ù' | 'û' | 'ü' => 'u', 'ñ' => 'n', 'ç' => 's', c => c }).collect();
    let is_vowel = |c: char| "aeiouy".contains(c);
    let vowels = plain.chars().filter(|&c| is_vowel(c)).count();
    let mut out = String::new();
    let mut rest = plain.as_str();
    let mut stressed = false;
    while let Some(c) = rest.chars().next() {
        // A last "e" is silent and makes the vowel before it long.
        if rest == "e" && vowels > 1 {
            break;
        }
        let mut after = rest.chars().skip(1);
        let (next, then) = (after.next(), after.next());
        let long = rest.len() == 3 && rest.ends_with('e') && next.is_some_and(|n| !is_vowel(n) && n != 'r');
        let (used, sound) = match c {
            'a' if long => (1, "A"),
            'i' if long => (1, "I"),
            'o' if long || rest == "o" => (1, "O"),
            'u' if long => (1, "u"),
            'a' if rest == "a" && stressed => (1, "ə"),
            'i' if rest == "i" => (1, "i"),
            'c' if next.is_some_and(|n| "eiy".contains(n)) => (1, "s"),
            'g' if next.is_some_and(|n| "eiy".contains(n)) && then.is_some() => (1, "ʤ"),
            'y' if out.is_empty() => (1, "j"),
            _ => RULES.iter().find(|(from, _)| rest.starts_with(from)).map_or((c.len_utf8(), ""), |(from, to)| (from.len(), *to)),
        };
        if !stressed && sound.starts_with(|c| "æɛɪɑʌAIOWYiuɔɜə".contains(c)) {
            out.push('ˈ');
            stressed = true;
        }
        out.push_str(sound);
        rest = &rest[used..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english() -> English {
        let words = [("cat", "kˈæt"), ("walk", "wˈɔk"), ("apple", "ˈæpᵊl"), ("fire", "fˈIəɹ"), ("light", "lˈIt"), ("stop", "stˈɑp"), ("city", "sˈɪTi"), ("T", "tˈi"), ("V", "vˈi"), ("don't", "dˈOnt")];
        English(words.into_iter().map(|(a, b)| (a.to_owned(), b.into())).collect())
    }

    #[test]
    fn words_and_their_endings() {
        let e = english();
        assert_eq!(e.sounds("The cat walked to the apple."), "ðə kˈæt wˈɔkt tə ði ˈæpᵊl.");
        assert_eq!(e.sounds("Cats, cities, stopping"), "kˈæts, sˈɪTiz, stˈɑpɪŋ");
        assert_eq!(e.sounds("the cat's firelight"), "ðə kˈæts fˈIəɹlˌIt");
        assert_eq!(e.sounds("TV don't"), "tˈi vˈi dˈOnt");
    }

    #[test]
    fn unknown_names_are_guessed() {
        for (name, sound) in [("Bilbo", "bˈɪlbO"), ("Gandalf", "ɡˈændælf"), ("Drake", "dɹˈAk")] {
            assert_eq!(english().sounds(name), sound);
        }
        assert_eq!(english().sounds("…"), "…");
    }
}
