//! Serves audio to the web view: the user's music and audiobooks.
//!
//! WebKitGTK does not play media from custom URI schemes (any `<audio>` with
//! one fails with "not supported"), so on Linux a tiny HTTP server does it.
//! It listens on the loopback interface only, on a random port, and every
//! address starts with a secret made up at each start: no other computer can
//! reach it, and no other program can guess what to ask for. Elsewhere the
//! `media://` scheme works and no port is opened.
//!
//! Addresses name a track number or a book id, never a path.

use std::fs::File;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::protocols::parse_range;

/// Finds the file behind an address such as `music/12`.
pub type Resolve = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

const AUDIO: [(&str, &str); 9] = [
    ("mp3", "audio/mpeg"),
    ("m4b", "audio/mp4"),
    ("m4a", "audio/mp4"),
    ("ogg", "audio/ogg"),
    ("oga", "audio/ogg"),
    ("opus", "audio/ogg"),
    ("flac", "audio/flac"),
    ("aac", "audio/aac"),
    ("wav", "audio/wav"),
];

pub fn audio_type(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    AUDIO.iter().find(|(e, _)| *e == ext).map(|(_, t)| *t)
}

/// Starts serving and returns the start of every address (no trailing slash).
pub fn start(resolve: Resolve) -> io::Result<String> {
    if cfg!(windows) {
        return Ok("http://media.localhost".into());
    }
    if !cfg!(target_os = "linux") {
        return Ok("media://localhost".into());
    }
    let (addr, secret) = serve(resolve)?;
    Ok(format!("http://{addr}/{secret}"))
}

/// 128 bits no one can guess: the hasher's keys come from the system's
/// random source.
fn secret() -> String {
    let half = || {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(0x6269_626c_696f_6e);
        h.finish()
    };
    format!("{:016x}{:016x}", half(), half())
}

fn serve(resolve: Resolve) -> io::Result<(SocketAddr, String)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let addr = listener.local_addr()?;
    let secret = secret();
    let prefix = format!("/{secret}/");
    std::thread::Builder::new().name("biblion-media".into()).spawn(move || {
        for stream in listener.incoming().filter_map(Result::ok) {
            let (resolve, prefix) = (resolve.clone(), prefix.clone());
            let _ = std::thread::Builder::new().name("biblion-media-file".into()).spawn(move || {
                // A player that stops or seeks just closes the connection.
                if let Err(e) = answer(stream, &prefix, &resolve) {
                    tracing::debug!("audio connection ended: {e}");
                }
            });
        }
    })?;
    Ok((addr, secret))
}

/// One request per connection.
fn answer(mut stream: TcpStream, prefix: &str, resolve: &Resolve) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    // Paused playback stops reading for as long as the user likes.
    stream.set_write_timeout(None)?;
    let mut lines = BufReader::new(stream.try_clone()?).take(16 * 1024).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    let mut range = None;
    for line in lines {
        let line = line?;
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("range") {
                range = Some(value.trim().to_owned());
            }
        }
    }

    let mut parts = request.split(' ');
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let status = |stream: &mut TcpStream, line: &str| write!(stream, "HTTP/1.1 {line}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    if method != "GET" && method != "HEAD" {
        return status(&mut stream, "405 Method Not Allowed");
    }
    let Some(path) = target.strip_prefix(prefix).and_then(|name| resolve(name)) else {
        return status(&mut stream, "404 Not Found");
    };
    let (mut file, len) = match File::open(&path).and_then(|f| f.metadata().map(|m| (f, m.len()))) {
        Ok(f) => f,
        Err(_) => return status(&mut stream, "404 Not Found"),
    };
    let (line, start, end, content_range) = match range.as_deref().map(|r| parse_range(r, len)) {
        Some(Some((a, b))) => ("206 Partial Content", a, b + 1, format!("Content-Range: bytes {a}-{b}/{len}\r\n")),
        Some(None) => {
            return write!(stream, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        None => ("200 OK", 0, len, String::new()),
    };
    let kind = audio_type(&path).unwrap_or("application/octet-stream");
    // The ambience mixes music with Web Audio, which needs the CORS header.
    write!(
        stream,
        "HTTP/1.1 {line}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{content_range}Accept-Ranges: bytes\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        end - start
    )?;
    if method == "GET" {
        file.seek(SeekFrom::Start(start))?;
        io::copy(&mut file.take(end - start), &mut stream)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(addr: SocketAddr, request: &str) -> (String, Vec<u8>) {
        let mut s = TcpStream::connect(addr).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        let mut all = Vec::new();
        s.read_to_end(&mut all).unwrap();
        let cut = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (String::from_utf8(all[..cut].to_vec()).unwrap(), all[cut + 4..].to_vec())
    }

    #[test]
    fn serves_ranges_only_to_those_who_know_the_secret() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("a b.mp3");
        let data: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
        std::fs::write(&file, &data).unwrap();
        let (addr, secret) = serve(Arc::new(move |name| (name == "music/0").then(|| file.clone()))).unwrap();
        assert!(addr.ip().is_loopback());
        assert_eq!(secret.len(), 32);

        let (head, body) = ask(addr, &format!("GET /{secret}/music/0 HTTP/1.1\r\nHost: x\r\n\r\n"));
        assert!(head.starts_with("HTTP/1.1 200") && head.contains("audio/mpeg") && head.contains("Access-Control-Allow-Origin: *"));
        assert_eq!(body, data);
        let (head, body) = ask(addr, &format!("GET /{secret}/music/0 HTTP/1.1\r\nrange: bytes=100-199\r\n\r\n"));
        assert!(head.starts_with("HTTP/1.1 206") && head.contains("bytes 100-199/200000"));
        assert_eq!(body, &data[100..200]);
        let (_, body) = ask(addr, &format!("GET /{secret}/music/0 HTTP/1.1\r\nRange: bytes=199990-\r\n\r\n"));
        assert_eq!(body, &data[199_990..]);

        for (request, status) in [
            ("GET /music/0 HTTP/1.1\r\n\r\n".to_owned(), "404"),
            ("GET /00000000000000000000000000000000/music/0 HTTP/1.1\r\n\r\n".to_owned(), "404"),
            (format!("GET /{secret}/music/1 HTTP/1.1\r\n\r\n"), "404"),
            (format!("GET /{secret}/../../etc/passwd HTTP/1.1\r\n\r\n"), "404"),
            (format!("POST /{secret}/music/0 HTTP/1.1\r\n\r\n"), "405"),
            (format!("GET /{secret}/music/0 HTTP/1.1\r\nRange: bytes=900000-\r\n\r\n"), "416"),
            ("nonsense\r\n\r\n".to_owned(), "405"),
        ] {
            let (head, body) = ask(addr, &request);
            assert!(head.starts_with(&format!("HTTP/1.1 {status}")), "{request:?} → {head}");
            assert!(body.is_empty());
        }
    }

    #[test]
    fn every_start_has_its_own_secret() {
        assert_ne!(secret(), secret());
    }
}
