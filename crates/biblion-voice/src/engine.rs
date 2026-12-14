//! The models that can speak, and which one a folder has.

use std::path::Path;

use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;

use crate::kokoro::Kokoro;
use crate::pocket::Pocket;
use crate::supertonic::Supertonic;
use crate::{Open, Say, VoiceError};

pub enum Engine {
    Supertonic(Box<Supertonic>),
    Kokoro(Box<Kokoro>),
    Pocket(Box<Pocket>),
}

impl Engine {
    pub fn load(dir: &Path, threads: usize) -> Result<Engine, VoiceError> {
        let env = ort::environment::init().with_name("biblion").with_telemetry(false).build()?;
        let open: &Open = &|name| {
            Ok(Session::builder(&env)?
                .with_optimization_level(GraphOptimizationLevel::All)?
                .with_intra_threads(threads)?
                // Threads that wait without resting heat the computer for nothing.
                .with_intra_op_spinning(false)?
                // Every sentence has another length.
                .with_memory_pattern(false)?
                // Older processors lose precision with numbers of 8 bits: here, they do not.
                .with_config_entry("session.x64quantprecision", "1")?
                .commit_from_file(dir.join(name))?)
        };
        Ok(if dir.join("bundle.json").exists() {
            Engine::Pocket(Box::new(Pocket::load(dir, open)?))
        } else if dir.join("model.onnx").exists() {
            Engine::Kokoro(Box::new(Kokoro::load(dir, open)?))
        } else {
            Engine::Supertonic(Box::new(Supertonic::load(dir, open)?))
        })
    }

    /// The sound of a sentence, −1 to 1. `stop` is asked every little while.
    pub fn say(&mut self, say: &Say, stop: &dyn Fn() -> bool) -> Result<Vec<f32>, VoiceError> {
        // It becomes the name of a file.
        if !say.voice.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(VoiceError::Engine("no such voice".into()));
        }
        let check = || if stop() { Err(VoiceError::Cancelled) } else { Ok(()) };
        match self {
            Engine::Supertonic(e) => e.say(say, &check),
            Engine::Kokoro(e) => e.say(say, &check),
            Engine::Pocket(e) => e.say(say, &check),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// `BIBLION_VOICE=<folder> VOICE=lola LANG2=es OUT=<folder> cargo test --release -p biblion-voice live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_engine() {
        let var = |name: &str, or: &str| std::env::var(name).unwrap_or(or.into());
        let t = Instant::now();
        let mut engine = Engine::load(Path::new(&var("BIBLION_VOICE", "")), 2).unwrap();
        println!("loaded in {:?}", t.elapsed());
        let (lang, voice, steps) = (var("LANG2", "es"), var("VOICE", "0"), var("STEPS", "8").parse().unwrap());
        let rate = if matches!(engine, Engine::Supertonic(_)) { 44_100 } else { 24_000 };
        let text = match lang.as_str() {
            "en" => "Alice was beginning to get very tired,\nof sitting by her sister on the bank.\n\"And what is the use of a book,\" thought Alice, \"without pictures or conversations?\"\nIn 1865, the White Rabbit took a watch out of its waistcoat pocket and hurried on.",
            _ => "En un lugar de la Mancha,\nde cuyo nombre no quiero acordarme, no ha mucho tiempo que vivía un hidalgo de los de lanza en astillero, adarga antigua, rocín flaco y galgo corredor.\n—¿Quién anda ahí? —preguntó ella, sin atreverse a abrir la puerta.\nNadie contestó. La lluvia golpeaba los cristales, y el reloj del pasillo dio las 11:45.\nEntonces comprendió que había pasado veintitrés años esperando una carta que, en realidad, nunca se escribió.",
        };
        let (mut all, mut spent, mut spoken) = (Vec::new(), 0.0, 0.0);
        for (i, text) in text.lines().enumerate() {
            let say = Say { text: text.into(), lang: lang.clone(), voice: voice.clone(), steps, speed: var("SPEED", "1").parse().unwrap() };
            let t = Instant::now();
            let wave = engine.say(&say, &|| false).unwrap();
            let (took, long) = (t.elapsed().as_secs_f32(), wave.len() as f32 / rate as f32);
            let loud = (wave.iter().map(|x| x * x).sum::<f32>() / wave.len() as f32).sqrt();
            println!("{took:.2} s for {long:.1} s of speech, loudness {loud:.3}");
            assert!(std::env::var("OUT").is_ok() || long > 0.5 && (0.01..0.5).contains(&loud));
            if i > 0 {
                (spent, spoken) = (spent + took, spoken + long);
            }
            all.extend(wave);
            all.extend(vec![0.0; rate / 3]);
        }
        let memory = std::fs::read_to_string("/proc/self/status").unwrap_or_default().lines().find(|l| l.starts_with("VmHWM")).map(str::to_owned);
        println!("{:.1} times faster than it speaks, {memory:?}", spoken / spent);
        if let Ok(out) = std::env::var("OUT") {
            let data: Vec<u8> = all.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
            let (n, r) = (data.len() as u32, rate as u32);
            let mut wav = [b"RIFF".as_slice(), &(n + 36).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0], &r.to_le_bytes(), &(r * 2).to_le_bytes(), &[2, 0, 16, 0], b"data", &n.to_le_bytes()].concat();
            wav.extend(data);
            std::fs::write(out, wav).unwrap();
        }
        assert!(matches!(engine.say(&Say { text: "Hola.".into(), lang, voice, steps: 8, speed: 1.0 }, &|| true), Err(VoiceError::Cancelled)));
    }
}
