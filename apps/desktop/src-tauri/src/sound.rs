//! Turns sound files into samples: the instruments of the ambience, which
//! come inside Biblion, and the user's own music. The web view could play
//! them too, but on Linux only with packages that many people do not have.

use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::units::Time;

/// Notes recorded one by one, all of them in the public domain (CC0); made
/// by `scripts/instruments.py`.
pub fn instrument(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "piano" => include_bytes!("../instruments/piano.ogg"),
        "guitar" => include_bytes!("../instruments/nylon.ogg"),
        "electric" => include_bytes!("../instruments/emily.ogg"),
        "cello" => include_bytes!("../instruments/cello.ogg"),
        "harp" => include_bytes!("../instruments/harp.ogg"),
        _ => return None,
    })
}

/// Songs left half read: the one that plays, and the next one when they mix.
const OPEN: usize = 2;
/// Nothing is asked for in bigger pieces.
const MOST_SECONDS: f64 = 30.0;
/// Damaged packets in a row, after which a file is given up.
const MOST_ERRORS: usize = 50;

pub struct Song {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    pub rate: u32,
    channels: usize,
    /// Seconds it lasts, when the file says it.
    pub lasts: f64,
    /// Samples already read and not given yet.
    left: Vec<i16>,
    given: u64,
    start: f64,
    ended: bool,
}

impl Song {
    pub fn open(source: Box<dyn MediaSource>, extension: &str) -> Result<Song, String> {
        let mut hint = Hint::new();
        hint.with_extension(extension);
        let stream = MediaSourceStream::new(source, Default::default());
        let format = symphonia::default::get_probe().probe(&hint, stream, Default::default(), Default::default()).map_err(|e| e.to_string())?;
        let track = format.default_track(TrackType::Audio).ok_or("there is no sound in it")?;
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("unknown kind of sound")?;
        let decoder = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
        let lasts = match (track.time_base, track.duration) {
            (Some(base), Some(d)) => base.calc_duration(d).map_or(0.0, |t| t.as_secs_f64()),
            _ => 0.0,
        };
        let (track, rate, channels) = (track.id, params.sample_rate.unwrap_or(0), params.channels.as_ref().map_or(0, |c| c.count()));
        let mut song = Song { format, decoder, track, rate, channels, lasts, left: Vec::new(), given: 0, start: 0.0, ended: false };
        song.more()?;
        if song.rate == 0 || song.channels == 0 || song.left.is_empty() {
            return Err("there is no sound in it".into());
        }
        Ok(song)
    }

    fn seek(&mut self, to: f64) -> Result<(), String> {
        let time = Time::try_from_secs_f64(to).ok_or("no such moment")?;
        let found = self.format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track) }).map_err(|e| e.to_string())?;
        self.decoder.reset();
        (self.left, self.given, self.start, self.ended) = (Vec::new(), 0, to, false);
        // It stops at the beginning of a packet: what comes before is thrown away.
        let base = self.format.tracks().iter().find(|t| t.id == self.track).and_then(|t| t.time_base);
        let early = base.and_then(|b| Some(b.calc_time(found.required_ts)?.as_secs_f64() - b.calc_time(found.actual_ts)?.as_secs_f64())).unwrap_or(0.0);
        let mut extra = (early.clamp(0.0, 10.0) * f64::from(self.rate)).round() as usize * self.channels;
        while extra > 0 && !(self.ended && self.left.is_empty()) {
            if self.left.is_empty() {
                self.more()?;
            }
            let now = extra.min(self.left.len());
            self.left.drain(..now);
            extra -= now;
        }
        Ok(())
    }

    fn at(&self) -> f64 {
        self.start + self.given as f64 / f64::from(self.rate.max(1))
    }

    /// Reads the next packet that has sound.
    fn more(&mut self) -> Result<(), String> {
        let mut errors = 0;
        while !self.ended {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                // Many files are cut at the end: what was read is good.
                Ok(None) | Err(Error::IoError(_)) => {
                    self.ended = true;
                    break;
                }
                Err(Error::ResetRequired) => {
                    self.ended = true;
                    break;
                }
                Err(e) => return Err(e.to_string()),
            };
            if packet.track_id != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(sound) if sound.frames() > 0 => {
                    (self.rate, self.channels) = (sound.spec().rate(), sound.spec().channels().count());
                    let mut samples = Vec::new();
                    sound.copy_to_vec_interleaved::<i16>(&mut samples);
                    self.left.extend(samples);
                    return Ok(());
                }
                Ok(_) => {}
                Err(Error::DecodeError(e)) => {
                    errors += 1;
                    if errors > MOST_ERRORS {
                        return Err(e.into());
                    }
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(())
    }

    /// The next seconds, with the channels it has.
    pub fn read(&mut self, seconds: f64) -> Result<Vec<i16>, String> {
        let want = (seconds * f64::from(self.rate)) as usize * self.channels;
        while self.left.len() < want && !self.ended {
            self.more()?;
        }
        let rest = self.left.split_off(want.min(self.left.len()));
        let out = std::mem::replace(&mut self.left, rest);
        self.given += (out.len() / self.channels) as u64;
        Ok(out)
    }
}

/// Two channels, whatever it had.
fn stereo(samples: &[i16], channels: usize) -> Vec<i16> {
    match channels {
        1 => samples.iter().flat_map(|s| [*s, *s]).collect(),
        2 => samples.to_vec(),
        // The first two are always the front ones.
        n => samples.chunks_exact(n).flat_map(|f| [f[0], f[1]]).collect(),
    }
}

fn bytes(head: [u32; 3], samples: &[i16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + samples.len() * 2);
    head.iter().for_each(|n| out.extend(n.to_le_bytes()));
    samples.iter().for_each(|s| out.extend(s.to_le_bytes()));
    out
}

/// A whole instrument: how fast, how many channels, 0, and the samples.
pub fn read_instrument(name: &str) -> Result<Vec<u8>, String> {
    let mut song = Song::open(Box::new(Cursor::new(instrument(name).ok_or("no such instrument")?)), "ogg")?;
    let samples = song.read(1000.0)?;
    Ok(bytes([song.rate, song.channels as u32, 0], &samples))
}

#[derive(Default)]
pub struct Songs(Mutex<Vec<(PathBuf, Song)>>);

impl Songs {
    /// Some seconds of a song in two channels, after three numbers: how fast
    /// they go, thousandths of a second the song lasts (0: no one knows) and
    /// whether it ends here. Reading on from where it was is quick.
    pub fn piece(&self, path: &Path, from: f64, seconds: f64) -> Result<Vec<u8>, String> {
        let known = {
            let mut open = self.0.lock().unwrap();
            open.iter().position(|(p, s)| p == path && (s.at() - from).abs() < 0.05).map(|i| open.remove(i).1)
        };
        let mut song = match known {
            Some(s) => s,
            None => {
                let file = File::open(path).map_err(|e| e.to_string())?;
                let mut s = Song::open(Box::new(file), path.extension().and_then(|e| e.to_str()).unwrap_or_default())?;
                if from > 0.0 {
                    s.seek(from)?;
                }
                s
            }
        };
        let samples = song.read(seconds.clamp(1.0, MOST_SECONDS))?;
        let ended = song.ended && song.left.is_empty();
        let out = bytes([song.rate, (song.lasts * 1000.0) as u32, u32::from(ended)], &stereo(&samples, song.channels));
        if !ended {
            let mut open = self.0.lock().unwrap();
            open.push((path.into(), song));
            let extra = open.len().saturating_sub(OPEN);
            open.drain(..extra);
        }
        Ok(out)
    }

    pub fn close(&self) {
        self.0.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 8000;

    /// Three seconds, each one louder than the one before.
    fn wav(dir: &Path, channels: u16) -> PathBuf {
        let data: Vec<u8> = (0..RATE * 3).flat_map(|i| (0..channels).flat_map(move |_| (((i / RATE + 1) * 1000) as i16).to_le_bytes())).collect();
        let n = data.len() as u32;
        let mut file = [b"RIFF".as_slice(), &(n + 36).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &channels.to_le_bytes()].concat();
        file.extend([RATE.to_le_bytes(), (RATE * u32::from(channels) * 2).to_le_bytes()].concat());
        file.extend([(channels * 2).to_le_bytes(), 16u16.to_le_bytes()].concat());
        file.extend([b"data".as_slice(), &n.to_le_bytes(), &data].concat());
        let path = dir.join(format!("{channels}.wav"));
        std::fs::write(&path, file).unwrap();
        path
    }

    fn parts(b: &[u8]) -> ([u32; 3], Vec<i16>) {
        let n = |i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        ([n(0), n(1), n(2)], b[12..].chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]])).collect())
    }

    #[test]
    fn a_song_is_read_in_pieces() {
        let tmp = tempfile::tempdir().unwrap();
        for channels in [1, 2] {
            let path = wav(tmp.path(), channels);
            let songs = Songs::default();
            let (head, first) = parts(&songs.piece(&path, 0.0, 2.0).unwrap());
            assert_eq!(head, [RATE, 3000, 0]);
            assert_eq!((first.len(), first[0], first[RATE as usize * 4 - 1]), (RATE as usize * 4, 1000, 2000));
            assert_eq!(songs.0.lock().unwrap().len(), 1);
            let (head, last) = parts(&songs.piece(&path, 2.0, 2.0).unwrap());
            assert_eq!((head[2], last.len(), last[0]), (1, RATE as usize * 2, 3000));
            assert!(songs.0.lock().unwrap().is_empty());
            // From the middle, without having read what comes before.
            let (_, middle) = parts(&songs.piece(&path, 1.0, 1.0).unwrap());
            assert_eq!(middle[0], 2000);
        }
    }

    #[test]
    fn what_is_not_sound_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.mp3");
        std::fs::write(&path, vec![7u8; 5000]).unwrap();
        assert!(Songs::default().piece(&path, 0.0, 5.0).is_err());
        assert!(read_instrument("trumpet").is_err());
    }

    /// The lengths are the ones `band.ts` counts with.
    #[test]
    fn the_instruments_are_whole() {
        for (name, notes, seconds, channels) in [("piano", 13, 8, 2), ("guitar", 18, 5, 1), ("electric", 13, 7, 1), ("cello", 12, 6, 1), ("harp", 12, 4, 1)] {
            let (head, samples) = parts(&read_instrument(name).unwrap());
            assert_eq!(head, [24_000, channels, 0], "{name}");
            let expected = notes * seconds * 24_000 * channels as usize;
            assert!(samples.len().abs_diff(expected) < 2000, "{name}: {} and not {expected}", samples.len());
        }
    }

    /// `MUSIC=<folder> cargo test -p biblion-desktop live_music -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_music() {
        for path in crate::music::list(Path::new(&std::env::var("MUSIC").unwrap())) {
            let t = std::time::Instant::now();
            let songs = Songs::default();
            let (mut at, mut loud) = (0.0, 0);
            let end = loop {
                match songs.piece(&path, at, 20.0) {
                    Ok(b) => {
                        let (head, s) = parts(&b);
                        at += s.len() as f64 / 2.0 / f64::from(head[0]);
                        loud = loud.max(s.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0));
                        if head[2] == 1 {
                            break format!("says {} ms", head[1]);
                        }
                    }
                    Err(e) => break e,
                }
            };
            println!("{:?}: {at:.1} s, peak {loud}, {end}, read in {:?}", path.file_name().unwrap(), t.elapsed());
        }
    }
}
