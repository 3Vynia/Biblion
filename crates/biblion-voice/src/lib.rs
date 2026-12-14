//! Reading aloud, on this computer. `Engine` turns a sentence into sound with
//! one of three models: Supertonic 3, Kokoro or Pocket TTS. It lives in a
//! process of its own (`serve`), that `Voice` starts when there is something
//! to say and ends afterwards, so the few hundred megabytes of the model are
//! only in memory while it speaks.

mod client;
mod engine;
mod english;
mod kokoro;
mod noise;
mod numbers;
mod pace;
mod pieces;
mod pocket;
mod spanish;
mod supertonic;
mod text;
mod worker;

use serde::{Deserialize, Serialize};

pub use client::{Voice, WORKER};
pub use engine::Engine;
pub use pocket::ROOM;
pub use worker::serve;

/// Opens one of the models in the folder.
type Open<'a> = dyn Fn(&str) -> Result<ort::session::Session, VoiceError> + 'a;

/// Longer texts are cut by whoever asks, at a natural place.
pub const MAX_CHARS: usize = 600;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Say {
    pub text: String,
    /// Two letters, or "es-419" for the Spanish of America.
    pub lang: String,
    /// A number in Supertonic, and a name in the others.
    pub voice: String,
    /// More steps sound cleaner and take longer: 5 is quick, 8 is good.
    /// Kokoro has only one way.
    pub steps: usize,
    /// 1 is the normal pace.
    pub speed: f32,
}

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
