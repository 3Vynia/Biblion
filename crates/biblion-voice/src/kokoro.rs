//! Kokoro 82M (hexgrad, Apache 2.0) on ONNX Runtime. It does not read
//! letters but sounds, so the text is turned into them first.

use std::fs;
use std::path::{Path, PathBuf};

use ort::session::Session;
use ort::value::Tensor;

use crate::english::English;
use crate::{spanish, Open, Say, VoiceError};

const RATE: u32 = 24_000;
/// Sounds it can say at once.
const MOST: usize = 480;
const STYLE: usize = 256;

/// The sounds it knows, each with its number.
const SOUNDS: [(char, i64); 114] = [
    (';', 1), (':', 2), (',', 3), ('.', 4), ('!', 5), ('?', 6), ('—', 9), ('…', 10), ('"', 11), ('(', 12), (')', 13), ('“', 14), ('”', 15), (' ', 16), ('\u{303}', 17), ('ʣ', 18), ('ʥ', 19),
    ('ʦ', 20), ('ʨ', 21), ('ᵝ', 22), ('\u{ab67}', 23), ('A', 24), ('I', 25), ('O', 31), ('Q', 33), ('S', 35), ('T', 36), ('W', 39), ('Y', 41), ('ᵊ', 42), ('a', 43), ('b', 44), ('c', 45), ('d', 46),
    ('e', 47), ('f', 48), ('h', 50), ('i', 51), ('j', 52), ('k', 53), ('l', 54), ('m', 55), ('n', 56), ('o', 57), ('p', 58), ('q', 59), ('r', 60), ('s', 61), ('t', 62), ('u', 63), ('v', 64),
    ('w', 65), ('x', 66), ('y', 67), ('z', 68), ('ɑ', 69), ('ɐ', 70), ('ɒ', 71), ('æ', 72), ('β', 75), ('ɔ', 76), ('ɕ', 77), ('ç', 78), ('ɖ', 80), ('ð', 81), ('ʤ', 82), ('ə', 83), ('ɚ', 85),
    ('ɛ', 86), ('ɜ', 87), ('ɟ', 90), ('ɡ', 92), ('ɥ', 99), ('ɨ', 101), ('ɪ', 102), ('ʝ', 103), ('ɯ', 110), ('ɰ', 111), ('ŋ', 112), ('ɳ', 113), ('ɲ', 114), ('ɴ', 115), ('ø', 116), ('ɸ', 118),
    ('θ', 119), ('œ', 120), ('ɹ', 123), ('ɾ', 125), ('ɻ', 126), ('ʁ', 128), ('ɽ', 129), ('ʂ', 130), ('ʃ', 131), ('ʈ', 132), ('ʧ', 133), ('ʊ', 135), ('ʋ', 136), ('ʌ', 138), ('ɣ', 139), ('ɤ', 140),
    ('χ', 142), ('ʎ', 143), ('ʒ', 147), ('ʔ', 148), ('ˈ', 156), ('ˌ', 157), ('ː', 158), ('ʰ', 162), ('ʲ', 164), ('↓', 169), ('→', 171), ('↗', 172), ('↘', 173), ('ᵻ', 177),
];

/// Adds what is between the words: the stops it knows, and one space.
pub(crate) fn mark(out: &mut String, c: char) {
    let last = out.chars().next_back();
    match c {
        ',' | '.' | '!' | '?' | ';' | ':' | '…' | ')' | '”' => {
            if last == Some(' ') {
                out.pop();
            }
            // "?!" and "..." are one stop.
            if !out.ends_with([',', '.', '!', '?', ';', ':', '…']) {
                out.push(c);
            }
        }
        '—' => {
            if last.is_some_and(|l| l != ' ') {
                out.push(' ');
            }
            out.push_str("— ");
        }
        '¿' | '¡' => {}
        '(' | '“' => out.push(c),
        _ => {
            if last.is_some_and(|l| l != ' ' && l != '(' && l != '“') {
                out.push(' ');
            }
        }
    }
}

pub struct Kokoro {
    dir: PathBuf,
    model: Session,
    /// Big, so only there once something in English is read.
    english: Option<English>,
    voice: (String, Vec<f32>),
}

impl Kokoro {
    pub fn load(dir: &Path, open: &Open) -> Result<Kokoro, VoiceError> {
        Ok(Kokoro { dir: dir.into(), model: open("model.onnx")?, english: None, voice: Default::default() })
    }

    pub fn say(&mut self, say: &Say, check: &dyn Fn() -> Result<(), VoiceError>) -> Result<Vec<f32>, VoiceError> {
        let text = crate::text::plain(&say.text);
        let sounds = match say.lang.as_str() {
            "en" => {
                if self.english.is_none() {
                    self.english = Some(English::load(&self.dir)?);
                }
                self.english.as_ref().unwrap().sounds(&text)
            }
            lang => spanish::sounds(&text, lang == "es-419"),
        };
        if self.voice.0 != say.voice {
            let name = format!("{}.bin", say.voice);
            let style: Vec<f32> = fs::read(self.dir.join(&name))?.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
            if style.len() < STYLE * (MOST + 2) {
                return Err(VoiceError::Files(name));
            }
            self.voice = (say.voice.clone(), style);
        }
        let mut wave = Vec::new();
        let mut part: Vec<i64> = Vec::new();
        for word in sounds.split_inclusive(' ') {
            let ids: Vec<i64> = word.chars().filter_map(|c| SOUNDS.iter().find(|s| s.0 == c)).map(|s| s.1).take(MOST).collect();
            if part.len() + ids.len() > MOST {
                check()?;
                wave.extend(self.part(std::mem::take(&mut part), say.speed)?);
            }
            part.extend(ids);
        }
        // Only stops: nothing to say.
        if part.iter().any(|&i| i > 16) {
            check()?;
            wave.extend(self.part(part, say.speed)?);
        }
        Ok(wave)
    }

    fn part(&mut self, ids: Vec<i64>, speed: f32) -> Result<Vec<f32>, VoiceError> {
        // How it says things depends on how long they are.
        let style = self.voice.1[(ids.len() - 1) * STYLE..][..STYLE].to_vec();
        let ids = [vec![0], ids, vec![0]].concat();
        let out = self.model.run(ort::inputs! {
            "input_ids" => Tensor::from_array(([1, ids.len()], ids))?,
            "style" => Tensor::from_array(([1, STYLE], style))?,
            "speed" => Tensor::from_array(([1], vec![speed.clamp(0.5, 2.0)]))?,
        })?;
        Ok(trimmed(out[0].try_extract_tensor::<f32>()?.1, RATE))
    }
}

/// Without the silence at both ends, which is long: the pauses are put by
/// whoever asks.
fn trimmed(wave: &[f32], rate: u32) -> Vec<f32> {
    let (loud, edge) = (|s: &f32| s.abs() > 0.008, rate as usize / 25);
    match (wave.iter().position(loud), wave.iter().rposition(loud)) {
        (Some(a), Some(b)) => wave[a.saturating_sub(edge)..(b + edge).min(wave.len())].to_vec(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_known() {
        let text = "—¡Jamás! —gritó el niño; ¿qué haría, «hoy», sin guerra, yegua, chorizo, llave ni reloj…? (Nada.)";
        for america in [false, true] {
            let sounds = spanish::sounds(&crate::text::plain(text), america);
            assert!(sounds.chars().all(|c| SOUNDS.iter().any(|s| s.0 == c)), "{sounds}");
        }
        assert!(SOUNDS.windows(2).all(|w| w[0].1 < w[1].1));
    }

    #[test]
    fn silence_is_left_out() {
        assert_eq!(trimmed(&[[0.0; 100], [0.5; 100], [0.0; 100]].concat(), 1000).len(), 179);
        assert!(trimmed(&[0.0; 50], 1000).is_empty());
    }
}
