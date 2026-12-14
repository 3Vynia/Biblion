//! Reading aloud, on this computer. `Engine` turns a sentence into sound with
//! the Supertonic 3 voices; it lives in a process of its own (`serve`), that
//! `Voice` starts when there is something to say and ends afterwards, so the
//! few hundred megabytes of the model are only in memory while it speaks.

mod client;
mod engine;
mod text;
mod worker;

use serde::{Deserialize, Serialize};

pub use client::{Voice, WORKER};
pub use engine::Engine;
pub use worker::serve;

/// Voices in the model: the first five are women's, the rest men's.
pub const VOICES: usize = 10;
pub const SAMPLE_RATE: u32 = 44_100;
/// Longer texts are cut by whoever asks, at a natural place.
pub const MAX_CHARS: usize = 600;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Say {
    pub text: String,
    /// Two letters: one of `LANGUAGES`.
    pub lang: String,
    /// 0 to `VOICES` − 1.
    pub voice: usize,
    /// More steps sound cleaner and take longer: 5 is quick, 8 is good.
    pub steps: usize,
    /// 1 is the normal pace.
    pub speed: f32,
}

pub const LANGUAGES: [&str; 31] = [
    "ar", "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "hi", "hr", "hu", "id", "it", "ja", "ko", "lt", "lv", "nl", "pl", "pt", "ro", "ru", "sk", "sl", "sv", "tr",
    "uk", "vi",
];

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("the voice files are damaged: {0}")]
    Files(String),
    #[error("the voice failed: {0}")]
    Engine(String),
    /// Something else was asked for before it finished.
    #[error("cancelled")]
    Cancelled,
}

impl<T> From<ort::Error<T>> for VoiceError {
    fn from(e: ort::Error<T>) -> Self {
        VoiceError::Engine(e.to_string())
    }
}
