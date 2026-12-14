//! Pocket TTS (Kyutai, CC BY 4.0) on ONNX Runtime, one model per language.
//! It writes the sound little by little, 80 ms each time, listening to what
//! it has said so far, and stops when it thinks the sentence has ended.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

use ort::session::{Session, SessionInputValue};
use ort::value::{DynValue, Tensor};
use serde::Deserialize;

use crate::{noise::Noise, pace::pace, pieces::Pieces, Open, Say, VoiceError};

/// Steps it can remember: the voice, the text and what it has said.
pub const ROOM: usize = 480;
/// What the files say, before they are made lighter.
const WAS: usize = 1000;
const RATE: u32 = 24_000;
const TEMPERATURE: f32 = 0.7;
/// Pieces of words it can read at once.
const MOST: usize = 50;
/// Steps of sound made together into a wave.
const TOGETHER: usize = 12;
const WIDTH: usize = 1024;

#[derive(Deserialize)]
struct Entry {
    dtype: String,
    fill: String,
    input_name: String,
    output_name: String,
    shape: Vec<usize>,
}

#[derive(Deserialize)]
struct Bundle {
    sample_rate: u32,
    latent_dim: usize,
    conditioning_dim: usize,
    #[serde(default)]
    remove_semicolons: bool,
    #[serde(default)]
    pad_with_spaces_for_short_inputs: bool,
    model_recommended_frames_after_eos: Option<usize>,
    flow_lm_state_manifest: Vec<Entry>,
    mimi_state_manifest: Vec<Entry>,
}

/// What a model remembers, by the name of its input.
type Memory = Vec<DynValue>;

fn blank(entries: &[Entry]) -> Result<Memory, VoiceError> {
    entries
        .iter()
        .map(|e| {
            let n: usize = e.shape.iter().product();
            let shape = e.shape.clone();
            Ok(match e.dtype.as_str() {
                "float32" => tensor(shape, vec![if e.fill == "nan" { f32::NAN } else { f32::from(e.fill == "ones") }; n])?,
                "int64" => Tensor::from_array((shape, vec![i64::from(e.fill == "ones"); n]))?.into_dyn(),
                "bool" => Tensor::from_array((shape, vec![e.fill == "ones"; n]))?.into_dyn(),
                other => return Err(VoiceError::Files(other.into())),
            })
        })
        .collect()
}

/// Empty ones have to be asked for in another way.
fn tensor(shape: Vec<usize>, data: Vec<f32>) -> Result<DynValue, VoiceError> {
    if data.is_empty() {
        return Ok(Tensor::<f32>::new(&ort::memory::Allocator::default(), shape)?.into_dyn());
    }
    Ok(Tensor::from_array((shape, data))?.into_dyn())
}

/// Runs a model that remembers: takes its memory and leaves the new one.
fn step(model: &mut Session, inputs: Vec<(&'static str, DynValue)>, entries: &[Entry], memory: &mut Memory, wanted: &[&str]) -> Result<Vec<Vec<f32>>, VoiceError> {
    let mut all: Vec<(Cow<'_, str>, SessionInputValue<'_>)> = inputs.into_iter().map(|(k, v)| (k.into(), v.into())).collect();
    all.extend(entries.iter().zip(memory.iter()).map(|(e, m)| (e.input_name.as_str().into(), m.into())));
    let mut out = model.run(all)?;
    let mut answers = Vec::new();
    for name in wanted {
        answers.push(out[*name].try_extract_tensor::<f32>()?.1.to_vec());
    }
    let mut next = Vec::with_capacity(entries.len());
    for e in entries {
        next.push(out.remove(&e.output_name).ok_or_else(|| VoiceError::Files(e.output_name.clone()))?);
    }
    drop(out);
    *memory = next;
    Ok(answers)
}

/// The numbers of a NumPy file, when there are `WIDTH` in each row.
fn npy(file: &[u8]) -> Option<Vec<f32>> {
    let head = u16::from_le_bytes(file.get(8..10)?.try_into().ok()?) as usize + 10;
    if !file.starts_with(b"\x93NUMPY\x01") || !file.get(10..head)?.windows(3).any(|w| w == b"<f4") {
        return None;
    }
    let data: Vec<f32> = file[head..].chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    (!data.is_empty() && data.len() % WIDTH == 0).then_some(data)
}

pub struct Pocket {
    dir: PathBuf,
    bundle: Bundle,
    pieces: Pieces,
    text: Session,
    main: Session,
    flow: Session,
    decoder: Session,
    /// The last voice used, as the model remembers having heard it.
    voice: Option<(String, Memory)>,
    /// Steps of memory the voice takes.
    heard: usize,
}

impl Pocket {
    pub fn load(dir: &Path, open: &Open) -> Result<Pocket, VoiceError> {
        let mut bundle: Bundle = serde_json::from_slice(&fs::read(dir.join("bundle.json"))?).map_err(|e| VoiceError::Files(e.to_string()))?;
        if bundle.sample_rate != RATE || bundle.conditioning_dim != WIDTH {
            return Err(VoiceError::Files("bundle.json".into()));
        }
        for size in bundle.flow_lm_state_manifest.iter_mut().flat_map(|e| &mut e.shape).filter(|s| **s == WAS) {
            *size = ROOM;
        }
        Ok(Pocket {
            pieces: Pieces::read(&fs::read(dir.join("tokenizer.model"))?).ok_or_else(|| VoiceError::Files("tokenizer.model".into()))?,
            text: open("text_conditioner_int8.onnx")?,
            main: open("flow_lm_main.onnx")?,
            flow: open("flow_lm_flow.onnx")?,
            decoder: open("mimi_decoder_int8.onnx")?,
            voice: None,
            heard: 0,
            dir: dir.into(),
            bundle,
        })
    }

    /// Lets the model hear the voice, once.
    fn hear(&mut self, voice: &str) -> Result<(), VoiceError> {
        if self.voice.as_ref().is_some_and(|v| v.0 == voice) {
            return Ok(());
        }
        let file = format!("{voice}.npy");
        let heard = npy(&fs::read(self.dir.join(&file))?).ok_or(VoiceError::Files(file))?;
        self.heard = heard.len() / WIDTH;
        if self.heard + MOST + 250 > ROOM {
            return Err(VoiceError::Files(format!("{voice}.npy")));
        }
        let mut memory = blank(&self.bundle.flow_lm_state_manifest)?;
        let inputs = vec![("sequence", tensor(vec![1, 0, self.bundle.latent_dim], vec![])?), ("text_embeddings", tensor(vec![1, heard.len() / WIDTH, WIDTH], heard)?)];
        step(&mut self.main, inputs, &self.bundle.flow_lm_state_manifest, &mut memory, &[])?;
        self.voice = Some((voice.into(), memory));
        Ok(())
    }

    /// The text in parts short enough, cut at the best places.
    fn parts(&self, text: &str) -> Vec<String> {
        let mut out = vec![String::new()];
        for word in text.split(' ').filter(|w| !w.is_empty()) {
            let now = out.last_mut().unwrap();
            let longer = if now.is_empty() { word.to_owned() } else { format!("{now} {word}") };
            let ids = self.pieces.ids(&longer).len();
            let breath = now.ends_with(['.', '!', '?', '…', ';', ':']) && ids > MOST / 2 || now.ends_with(',') && ids > MOST * 3 / 4;
            if !now.is_empty() && (ids > MOST || breath) {
                out.push(word.into());
            } else {
                *now = longer;
            }
        }
        out
    }

    pub fn say(&mut self, say: &Say, check: &dyn Fn() -> Result<(), VoiceError>) -> Result<Vec<f32>, VoiceError> {
        self.hear(&say.voice)?;
        let mut text = crate::text::plain(&say.text);
        // It is not good with figures.
        if say.lang == "es" || say.lang == "en" {
            text = crate::numbers::spell(&text, say.lang == "en");
        }
        if self.bundle.remove_semicolons {
            text = text.replace(';', ",");
        }
        let mut noise = Noise::default();
        let mut wave = Vec::new();
        for part in self.parts(&text) {
            if part.chars().any(char::is_alphanumeric) {
                let said = self.part(&part, &mut noise, check)?;
                wave.extend(said);
            }
        }
        Ok(pace(&wave, say.speed, RATE))
    }

    fn part(&mut self, part: &str, noise: &mut Noise, check: &dyn Fn() -> Result<(), VoiceError>) -> Result<Vec<f32>, VoiceError> {
        let words = part.split(' ').count();
        let mut text: String = part.chars().take(1).flat_map(char::to_uppercase).chain(part.chars().skip(1)).collect();
        if text.ends_with(char::is_alphanumeric) {
            text.push('.');
        }
        if self.bundle.pad_with_spaces_for_short_inputs && words < 5 {
            text.insert_str(0, "        ");
        }
        let after = self.bundle.model_recommended_frames_after_eos.unwrap_or(if words <= 4 { 5 } else { 3 });
        let ids = self.pieces.ids(&text);
        let n = ids.len();
        // It sometimes thinks it has ended in the middle of a short sentence.
        // No one says 22 letters in a second.
        let least = (part.chars().count() as f32 / 22.0 * 12.5) as usize;
        // Enough for a slow reader, and never more than it can remember.
        let most = (((n as f32 / 3.0 + 2.0) * 12.5) as usize).min(ROOM.saturating_sub(self.heard + n));
        let read = {
            let out = self.text.run(ort::inputs! { "token_ids" => Tensor::from_array(([1, n], ids))? })?;
            out[0].try_extract_tensor::<f32>()?.1.to_vec()
        };
        let entries = &self.bundle.flow_lm_state_manifest;
        let latent = self.bundle.latent_dim;
        // Reading the text leaves the memory of the voice as it was, for the
        // next sentence, and gives one of its own.
        let mut memory = blank(&[])?;
        {
            let heard = &self.voice.as_ref().unwrap().1;
            let mut all: Vec<(Cow<'_, str>, SessionInputValue<'_>)> =
                vec![("sequence".into(), tensor(vec![1, 0, latent], vec![])?.into()), ("text_embeddings".into(), tensor(vec![1, read.len() / WIDTH, WIDTH], read)?.into())];
            all.extend(entries.iter().zip(heard).map(|(e, m)| (e.input_name.as_str().into(), m.into())));
            let mut out = self.main.run(all)?;
            for e in entries {
                memory.push(out.remove(&e.output_name).ok_or_else(|| VoiceError::Files(e.output_name.clone()))?);
            }
        }
        let mut sound = blank(&self.bundle.mimi_state_manifest)?;
        let (mut wave, mut waiting) = (Vec::new(), Vec::new());
        let mut last = vec![f32::NAN; latent];
        let mut ends = None;
        for at in 0..most {
            check()?;
            let inputs = vec![("sequence", tensor(vec![1, 1, latent], last)?), ("text_embeddings", tensor(vec![1, 0, WIDTH], vec![])?)];
            let mut out = step(&mut self.main, inputs, entries, &mut memory, &["conditioning", "eos_logit"])?;
            if ends.is_none() && at >= least && out[1][0] > -4.0 {
                ends = Some(at + after);
            }
            if ends.is_some_and(|e| at >= e) {
                break;
            }
            let guide = Tensor::from_array(([1, WIDTH], std::mem::take(&mut out[0])))?;
            let mut x: Vec<f32> = (0..latent).map(|_| noise.next() * TEMPERATURE.sqrt()).collect();
            let time = |t: f32| Tensor::from_array(([1, 1], vec![t]));
            let out = self.flow.run(ort::inputs! { "c" => &guide, "s" => time(0.0)?, "t" => time(1.0)?, "x" => Tensor::from_array(([1, latent], x.clone()))? })?;
            let way = out[0].try_extract_tensor::<f32>()?.1;
            x.iter_mut().zip(way).for_each(|(x, w)| *x += w);
            waiting.extend_from_slice(&x);
            last = x;
            if waiting.len() == TOGETHER * latent {
                wave.extend(decoded(&mut self.decoder, &self.bundle, &mut waiting, &mut sound)?);
            }
        }
        if !waiting.is_empty() {
            wave.extend(decoded(&mut self.decoder, &self.bundle, &mut waiting, &mut sound)?);
        }
        Ok(wave)
    }
}

fn decoded(decoder: &mut Session, bundle: &Bundle, waiting: &mut Vec<f32>, sound: &mut Memory) -> Result<Vec<f32>, VoiceError> {
    let inputs = vec![("latent", tensor(vec![1, waiting.len() / bundle.latent_dim, bundle.latent_dim], std::mem::take(waiting))?)];
    Ok(step(decoder, inputs, &bundle.mimi_state_manifest, sound, &["audio_frame"])?.remove(0))
}
