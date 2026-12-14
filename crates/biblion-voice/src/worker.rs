//! The process that speaks. It reads one request per line and answers each
//! with its number, how it went, and the bytes. It ends when nobody is left
//! to listen, or after a while without work.

use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Engine, Say, VoiceError};

const IDLE: Duration = Duration::from_secs(10 * 60);
/// Enough to be ahead of the voice, and the rest of the computer stays free.
const THREADS: usize = 2;

#[derive(Serialize, Deserialize)]
pub(crate) enum Order {
    Say(u64, Say),
    /// Forget everything up to this number.
    Cancel(u64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Outcome {
    Sound = 0,
    Cancelled = 1,
    Failed = 2,
}

pub(crate) fn write_answer(out: &mut impl Write, id: u64, outcome: Outcome, body: &[u8]) -> io::Result<()> {
    out.write_all(&id.to_le_bytes())?;
    out.write_all(&[outcome as u8])?;
    out.write_all(&(body.len() as u32).to_le_bytes())?;
    out.write_all(body)?;
    out.flush()
}

pub(crate) fn read_answer(from: &mut impl Read) -> io::Result<(u64, Outcome, Vec<u8>)> {
    let mut head = [0; 13];
    from.read_exact(&mut head)?;
    let outcome = match head[8] {
        0 => Outcome::Sound,
        1 => Outcome::Cancelled,
        _ => Outcome::Failed,
    };
    let mut body = vec![0; u32::from_le_bytes(head[9..].try_into().unwrap()) as usize];
    from.read_exact(&mut body)?;
    Ok((u64::from_le_bytes(head[..8].try_into().unwrap()), outcome, body))
}

/// 16 bits a sample: half the size, and nobody can hear the difference.
fn pcm(wave: &[f32]) -> Vec<u8> {
    wave.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect()
}

/// Runs until the other end closes. `dir` has the voice files.
pub fn serve(dir: &Path) {
    let (send, orders) = channel();
    let cancelled = Arc::new(AtomicU64::new(0));
    let floor = cancelled.clone();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            match line.ok().and_then(|l| serde_json::from_str(&l).ok()) {
                Some(Order::Say(id, say)) => {
                    if send.send((id, say)).is_err() {
                        break;
                    }
                }
                Some(Order::Cancel(id)) => {
                    floor.fetch_max(id, Ordering::Relaxed);
                }
                None => break,
            }
        }
        // Nobody is listening: do not finish the sentence.
        std::process::exit(0);
    });
    let mut out = io::stdout().lock();
    let mut engine = None;
    loop {
        let (id, say) = match orders.recv_timeout(IDLE) {
            Ok(order) => order,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
        };
        let mut speak = || -> Result<Vec<u8>, VoiceError> {
            if engine.is_none() {
                engine = Some(Engine::load(dir, THREADS)?);
            }
            Ok(pcm(&engine.as_mut().unwrap().say(&say, &|| cancelled.load(Ordering::Relaxed) >= id)?))
        };
        let sent = match speak() {
            Ok(body) => write_answer(&mut out, id, Outcome::Sound, &body),
            Err(VoiceError::Cancelled) => write_answer(&mut out, id, Outcome::Cancelled, &[]),
            Err(e) => write_answer(&mut out, id, Outcome::Failed, e.to_string().as_bytes()),
        };
        if sent.is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_survive_the_trip() {
        let mut wire = Vec::new();
        write_answer(&mut wire, 7, Outcome::Sound, &pcm(&[0.0, 1.0, -2.0])).unwrap();
        write_answer(&mut wire, 8, Outcome::Cancelled, &[]).unwrap();
        let mut wire = wire.as_slice();
        assert_eq!(read_answer(&mut wire).unwrap(), (7, Outcome::Sound, vec![0, 0, 0xFF, 0x7F, 0x01, 0x80]));
        assert_eq!(read_answer(&mut wire).unwrap(), (8, Outcome::Cancelled, vec![]));
        assert!(read_answer(&mut wire).is_err());
    }
}
