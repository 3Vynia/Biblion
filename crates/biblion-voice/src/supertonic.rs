//! Supertonic 3 (Supertone, OpenRAIL-M) on ONNX Runtime. Four models, one
//! after another: how long the sentence lasts, what it says, the sound taken
//! out of noise step by step, and the wave itself.

use std::fs;
use std::path::Path;

use ort::session::Session;
use ort::value::Tensor;
use serde_json::Value;

use crate::{noise::Noise, text, Open, Say, VoiceError};

const SAMPLE_RATE: u32 = 44_100;
/// Voices in the model: the first five are women's, the rest men's.
const VOICES: usize = 10;

/// Longest sound of one request, so a mistake cannot fill the memory.
const MAX_SECONDS: f32 = 90.0;

struct Style {
    shape: [usize; 3],
    data: Vec<f32>,
}

impl Style {
    fn of(&self, voice: usize) -> Result<Tensor<f32>, VoiceError> {
        let n = self.shape[1] * self.shape[2];
        Ok(Tensor::from_array(([1, self.shape[1], self.shape[2]], self.data[voice * n..][..n].to_vec()))?)
    }
}

pub struct Supertonic {
    duration: Session,
    encoder: Session,
    estimator: Session,
    vocoder: Session,
    /// The number of every character.
    index: Vec<i32>,
    /// How each voice sounds, and its rhythm.
    sound: Style,
    rhythm: Style,
    /// Samples in each column of the latent, and its rows.
    chunk: usize,
    rows: usize,
}

impl Supertonic {
    pub fn load(dir: &Path, open: &Open) -> Result<Supertonic, VoiceError> {
        let config: Value = serde_json::from_slice(&fs::read(dir.join("tts.json"))?).map_err(|e| VoiceError::Files(e.to_string()))?;
        let number = |v: &Value| v.as_u64().map(|n| n as usize).filter(|n| (1..100_000).contains(n)).ok_or_else(|| VoiceError::Files("tts.json".into()));
        if number(&config["ae"]["sample_rate"])? != SAMPLE_RATE as usize {
            return Err(VoiceError::Files("another sample rate".into()));
        }
        let compress = number(&config["ttl"]["chunk_compress_factor"])?;
        let index: Vec<i32> = fs::read(dir.join("unicode_indexer.bin"))?.chunks_exact(4).map(|b| i32::from_le_bytes(b.try_into().unwrap())).collect();
        let (sound, rhythm) = styles(&fs::read(dir.join("voice.bin"))?).ok_or_else(|| VoiceError::Files("voice.bin".into()))?;
        Ok(Supertonic {
            duration: open("duration_predictor.int8.onnx")?,
            encoder: open("text_encoder.int8.onnx")?,
            estimator: open("vector_estimator.int8.onnx")?,
            vocoder: open("vocoder.int8.onnx")?,
            index,
            sound,
            rhythm,
            chunk: number(&config["ae"]["base_chunk_size"])? * compress,
            rows: number(&config["ttl"]["latent_dim"])? * compress,
        })
    }

    pub fn say(&mut self, say: &Say, check: &dyn Fn() -> Result<(), VoiceError>) -> Result<Vec<f32>, VoiceError> {
        let voice = say.voice.parse().ok().filter(|v| *v < VOICES).ok_or_else(|| VoiceError::Engine("no such voice".into()))?;
        check()?;
        let ids = text::ids(&say.text, &say.lang, &self.index);
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let n = ids.len();
        let ids = Tensor::from_array(([1, n], ids))?;
        let text_mask = Tensor::from_array(([1, 1, n], vec![1f32; n]))?;
        let sound = self.sound.of(voice)?;

        let seconds = {
            let rhythm = self.rhythm.of(voice)?;
            let out = self.duration.run(ort::inputs! { "text_ids" => &ids, "style_dp" => &rhythm, "text_mask" => &text_mask })?;
            let (_, d) = out["duration"].try_extract_tensor::<f32>()?;
            (d.first().copied().unwrap_or(0.0) / say.speed.clamp(0.5, 2.0)).clamp(0.0, MAX_SECONDS)
        };
        let samples = (seconds * SAMPLE_RATE as f32) as usize;
        let cols = samples.div_ceil(self.chunk);
        if cols == 0 {
            return Ok(Vec::new());
        }

        let encoded = self.encoder.run(ort::inputs! { "text_ids" => &ids, "style_ttl" => &sound, "text_mask" => &text_mask })?;
        let mut noise = Noise::default();
        let mut latent: Vec<f32> = (0..self.rows * cols).map(|_| noise.next()).collect();
        let latent_mask = Tensor::from_array(([1, 1, cols], vec![1f32; cols]))?;
        let steps = say.steps.clamp(2, 16);
        let total = Tensor::from_array(([1], vec![steps as f32]))?;
        for step in 0..steps {
            check()?;
            let out = self.estimator.run(ort::inputs! {
                "noisy_latent" => Tensor::from_array(([1, self.rows, cols], latent))?,
                "text_emb" => &encoded["text_emb"],
                "style_ttl" => &sound,
                "latent_mask" => &latent_mask,
                "text_mask" => &text_mask,
                "current_step" => Tensor::from_array(([1], vec![step as f32]))?,
                "total_step" => &total,
            })?;
            latent = out["denoised_latent"].try_extract_tensor::<f32>()?.1.to_vec();
        }
        check()?;
        let out = self.vocoder.run(ort::inputs! { "latent" => Tensor::from_array(([1, self.rows, cols], latent))? })?;
        let (_, wave) = out["wav_tts"].try_extract_tensor::<f32>()?;
        Ok(wave[..samples.min(wave.len())].to_vec())
    }
}

/// Six sizes (voices, rows, columns, twice) and then the numbers of both.
fn styles(bytes: &[u8]) -> Option<(Style, Style)> {
    let size = |i: usize| Some(u64::from_le_bytes(bytes.get(i * 8..i * 8 + 8)?.try_into().ok()?) as usize).filter(|n| (1..10_000).contains(n));
    let (a, b) = ([size(0)?, size(1)?, size(2)?], [size(3)?, size(4)?, size(5)?]);
    let (na, nb): (usize, usize) = (a.iter().product(), b.iter().product());
    let data: Vec<f32> = bytes[48..].chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    if a[0] != VOICES || b[0] != VOICES || data.len() != na + nb {
        return None;
    }
    let (first, second) = data.split_at(na);
    Some((Style { shape: a, data: first.to_vec() }, Style { shape: b, data: second.to_vec() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_must_fit() {
        assert!(styles(&[]).is_none() && styles(&[1; 48]).is_none());
        let mut file: Vec<u8> = [10u64, 2, 3, 10, 1, 2].iter().flat_map(|n| n.to_le_bytes()).collect();
        file.extend((0..80).flat_map(|i| (i as f32).to_le_bytes()));
        let (a, b) = styles(&file).unwrap();
        assert_eq!((a.data.len(), b.data.len(), b.data[0]), (60, 20, 60.0));
        file.pop();
        assert!(styles(&file).is_none());
    }
}
