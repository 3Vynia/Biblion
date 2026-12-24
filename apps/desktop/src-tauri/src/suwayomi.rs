//! The manga engine: Suwayomi-Server (MPL-2.0), which runs manga source
//! extensions. Biblion downloads it when asked, with a Java of its own
//! (Eclipse Temurin), keeps them in its data folder, starts it hidden only
//! while it is used, listening on this computer alone, and stops it after.
//! Both downloads are pinned and checked against their SHA-256.

use std::fs;
use std::io::{self, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::downloads::{fetch, len, Want};
use crate::free::FreeError;
use crate::online::{Http, NetError};

pub const NAME: &str = "Suwayomi";
const JAVA_NAME: &str = "Eclipse Temurin";

/// A file Biblion was tested with, and how to know it.
struct Pinned {
    name: &'static str,
    url: &'static str,
    size: u64,
    sha256: &'static str,
}

pub const VERSION: &str = "v2.4.2373";

const SERVER: Pinned = Pinned {
    name: "server.jar",
    url: "https://github.com/Suwayomi/Suwayomi-Server/releases/download/v2.4.2373/Suwayomi-Server-v2.4.2373.jar",
    size: 182_957_524,
    sha256: "dd05d523cc785b7acf90c9feac0bc84c53d5fb3af5ab2a33653646e2076e5217",
};

/// Java 25 (the engine needs 21 or later), for this system.
fn java() -> Option<Pinned> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some(Pinned {
            name: "java.tar.gz",
            url: "https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jre_x64_linux_hotspot_25.0.5.1_2.tar.gz",
            size: 61_751_939,
            sha256: "2edef9e4f81ec5ee426d023336d4cfbd7b4644e99884e7a73a6a867b70b17acf",
        }),
        ("linux", "aarch64") => Some(Pinned {
            name: "java.tar.gz",
            url: "https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jre_aarch64_linux_hotspot_25.0.5.1_2.tar.gz",
            size: 60_526_698,
            sha256: "c6161dcfb365024fbfbcda265343d562d6f821c78dd8e7aeaeaf294893f6ff8b",
        }),
        ("windows", "x86_64") => Some(Pinned {
            name: "java.zip",
            url: "https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5.1%2B2/OpenJDK25U-jre_x64_windows_hotspot_25.0.5.1_2.zip",
            size: 58_599_439,
            sha256: "3260a1b9899f30ac80d737daafc053042c525249f52d066101fbf81d78d73f25",
        }),
        _ => None,
    }
}

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("suwayomi")
}

/// Bytes of the whole download on this system.
pub fn size() -> u64 {
    SERVER.size + java().map_or(0, |j| j.size)
}

fn java_bin(dir: &Path) -> PathBuf {
    dir.join("java").join("bin").join(if cfg!(windows) { "java.exe" } else { "java" })
}

fn installed(dir: &Path) -> bool {
    fs::read_to_string(dir.join("installed")).is_ok_and(|v| v.trim() == VERSION) && java_bin(dir).is_file() && dir.join(SERVER.name).is_file()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Run {
    Stopped,
    Starting,
    Running,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    /// This system has a Java to download (Linux and Windows on x64).
    pub offered: bool,
    pub installed: bool,
    pub version: &'static str,
    pub size: u64,
    pub run: Run,
    /// Why the last start failed, if it did.
    pub error: Option<String>,
    /// Where the engine and its log are.
    pub folder: PathBuf,
}

// ── Download ─────────────────────────────────────────────────────────────

/// Downloads what is missing, checks it and puts Java in place. Goes on from
/// where a stopped download was.
pub fn install(data_dir: &Path, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
    let dir = dir(data_dir);
    if installed(&dir) {
        progress(size());
        return Ok(());
    }
    let java = java().ok_or_else(|| NetError::Invalid(NAME, "there is no Java for this system".into()))?;
    let files = dir.join("download");
    fs::create_dir_all(&files)?;
    let http = Http::new(NAME, Duration::ZERO);
    let mut before = 0;
    for (f, source) in [(&SERVER, NAME), (&java, JAVA_NAME)] {
        if !(f.name == SERVER.name && dir.join(SERVER.name).is_file() || f.name != SERVER.name && java_bin(&dir).is_file()) {
            get(&files, f, source, &|ask| http.open(ask), cancel, &|n| progress(before + n))?;
        }
        before += f.size;
        progress(before);
    }
    if !dir.join(SERVER.name).is_file() {
        fs::rename(files.join(SERVER.name), dir.join(SERVER.name))?;
    }
    if !java_bin(&dir).is_file() {
        unpack(&files.join(java.name), &dir.join("java"))?;
    }
    let _ = fs::remove_dir_all(&files);
    fs::write(dir.join("installed"), VERSION)?;
    Ok(())
}

fn get(files: &Path, f: &Pinned, source: &'static str, open: crate::downloads::Open, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), FreeError> {
    let path = files.join(f.name);
    fetch(open, &Want { source, url: f.url, magic: b"", checked: true }, &path, cancel, progress)?;
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(&path)?, &mut hash)?;
    if len(&path) != f.size || format!("{:x}", hash.finalize()) != f.sha256 {
        let _ = fs::remove_file(&path);
        return Err(NetError::Invalid(source, "the file is damaged".into()).into());
    }
    Ok(())
}

/// Opens Java's archive into `to`, without the folder it comes in.
fn unpack(archive: &Path, to: &Path) -> io::Result<()> {
    let tmp = to.with_extension("new");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    if archive.extension().is_some_and(|e| e == "zip") {
        zip::ZipArchive::new(fs::File::open(archive)?).map_err(io::Error::other)?.extract(&tmp).map_err(io::Error::other)?;
    } else {
        // `unpack` keeps every file inside `tmp`, whatever its name says.
        tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(archive)?)).unpack(&tmp)?;
    }
    let mut inside = fs::read_dir(&tmp)?.filter_map(Result::ok).filter(|e| e.path().is_dir());
    let top = inside.next().map(|e| e.path()).ok_or_else(|| io::Error::other("the Java archive is empty"))?;
    let _ = fs::remove_dir_all(to);
    fs::rename(top, to)?;
    let _ = fs::remove_dir_all(&tmp);
    Ok(())
}

pub fn remove(data_dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir(data_dir)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

// ── Running ──────────────────────────────────────────────────────────────

/// The settings Biblion keeps for the engine: on this computer only, no
/// browser, no tray icon, no web interface or Chromium to download, its own
/// backups off (Biblion makes its own), chapters kept as CBZ.
fn settings(port: u16) -> String {
    let password = secret();
    format!(
        "\n# Set by Biblion each time it starts the engine.\n\
         server.ip = \"127.0.0.1\"\n\
         server.port = {port}\n\
         server.authMode = BASIC_AUTH\n\
         server.authUsername = \"{USER}\"\n\
         server.authPassword = \"{password}\"\n\
         server.webUIEnabled = false\n\
         server.initialOpenInBrowserEnabled = false\n\
         server.systemTrayEnabled = false\n\
         server.kcefEnabled = false\n\
         server.webUIUpdateCheckInterval = 0\n\
         server.backupInterval = 0\n\
         server.downloadAsCbz = true\n"
    )
}

const USER: &str = "biblion";

/// A new password each time Biblion opens, so no other program on this
/// computer can use the engine while it runs.
fn secret() -> &'static str {
    static SECRET: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SECRET.get_or_init(|| {
        let mut bytes = [0u8; 24];
        getrandom::fill(&mut bytes).expect("the system gives no random numbers");
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    })
}

/// What goes with every request to the engine.
fn authorization() -> String {
    use base64::Engine as _;
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{USER}:{}", secret())))
}

/// Writes Biblion's settings at the end of the engine's, where they win.
fn write_settings(root: &Path, port: u16) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let path = root.join("server.conf");
    let before = fs::read_to_string(&path).unwrap_or_default();
    let mine = settings(port);
    // Only the last block of Biblion's is kept.
    let kept = before.split("\n# Set by Biblion").next().unwrap_or_default().trim_end().to_string();
    let mut f = fs::File::create(&path)?;
    // It holds the password: only for the user.
    #[cfg(unix)]
    f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    f.write_all(kept.as_bytes())?;
    f.write_all(mine.as_bytes())
}

/// How a start went wrong: the engine stopped by itself while starting, or
/// anything else (said as it is).
enum Failed {
    Early,
    Late(String),
}
use Failed::{Early, Late};

impl Failed {
    fn said(self) -> String {
        match self {
            Early => "The manga engine stopped while starting".into(),
            Late(e) => e,
        }
    }
}

/// The part of the engine that is damaged, if one is: then it is taken away,
/// so that it is downloaded again.
fn damaged(dir: &Path) -> Option<&'static str> {
    let jar = dir.join(SERVER.name);
    let sound = || -> io::Result<bool> {
        let mut hash = Sha256::new();
        io::copy(&mut fs::File::open(&jar)?, &mut hash)?;
        Ok(len(&jar) == SERVER.size && format!("{:x}", hash.finalize()) == SERVER.sha256)
    };
    let bad = if !sound().unwrap_or(false) {
        let _ = fs::remove_file(&jar);
        "server"
    } else if !java_runs(dir) {
        let _ = fs::remove_dir_all(dir.join("java"));
        "java"
    } else {
        return None;
    };
    let _ = fs::remove_file(dir.join("installed"));
    Some(bad)
}

/// Whether Biblion's Java starts at all.
fn java_runs(dir: &Path) -> bool {
    let mut cmd = Command::new(java_bin(dir));
    cmd.arg("-version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.status().is_ok_and(|s| s.success())
}

/// Why the engine stopped, from the end of its log: the last line that names
/// an error, or else the last line.
fn reason(log: &Path) -> String {
    let text = fs::read(log).map(|b| String::from_utf8_lossy(&b[b.len().saturating_sub(64 * 1024)..]).into_owned()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let named = |l: &&&str| ["Exception", "Error", "error", "Caused by", "denied", "FATAL"].iter().any(|w| l.contains(w)) && !l.starts_with("at ");
    let line = lines.iter().rev().find(named).or(lines.last()).copied().unwrap_or("it left no log");
    let line = line.split_once(" - ").filter(|(head, _)| head.contains('[')).map_or(line, |(_, rest)| rest);
    let mut short: String = line.chars().take(240).collect();
    if line.chars().count() > 240 {
        short.push('…');
    }
    short
}

/// A path as Java understands it. On Windows a path may come written as
/// `\\?\C:\…`, which Java refuses (and then the engine cannot open its
/// database), so that beginning is left out.
fn java_path(path: &Path) -> String {
    let p = path.display().to_string();
    if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        p.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(p)
    }
}

fn free_port() -> io::Result<u16> {
    Ok(TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

struct Process {
    child: Child,
    port: u16,
    ready: bool,
}

/// Without use for this long, the engine is stopped to give its memory back.
pub const IDLE: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
pub struct Engine {
    process: Mutex<Option<Process>>,
    error: Mutex<Option<String>>,
    used: Mutex<Option<Instant>>,
    watching: AtomicBool,
}

impl Engine {
    /// Something used the engine: its rest is put off.
    pub fn touch(&self) {
        *self.used.lock().unwrap() = Some(Instant::now());
    }

    pub fn idle_for(&self) -> Duration {
        self.used.lock().unwrap().map_or(Duration::MAX, |t| t.elapsed())
    }

    /// True for the one who should watch over the engine's rest.
    pub fn begin_watch(&self) -> bool {
        !self.watching.swap(true, std::sync::atomic::Ordering::SeqCst)
    }

    pub fn end_watch(&self) {
        self.watching.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn running(&self) -> bool {
        self.process.lock().unwrap().as_mut().is_some_and(|p| matches!(p.child.try_wait(), Ok(None)))
    }

    pub fn status(&self, data_dir: &Path) -> Status {
        let mut process = self.process.lock().unwrap();
        // Gone on its own (it crashed, or was ended from outside).
        if process.as_mut().is_some_and(|p| !matches!(p.child.try_wait(), Ok(None))) {
            *process = None;
        }
        let run = match process.as_ref() {
            None => Run::Stopped,
            Some(p) if p.ready => Run::Running,
            Some(_) => Run::Starting,
        };
        Status {
            offered: java().is_some(),
            installed: installed(&dir(data_dir)),
            version: VERSION,
            size: size(),
            run,
            error: self.error.lock().unwrap().clone(),
            folder: dir(data_dir),
        }
    }

    /// The engine's address once it answers, starting it if needed. Waits
    /// until it is ready, or says why not.
    pub fn start(&self, data_dir: &Path) -> Result<u16, String> {
        let dir = dir(data_dir);
        if !installed(&dir) {
            return Err("The manga engine is not downloaded yet".into());
        }
        match self.try_start(&dir) {
            Err(Early) => {}
            done => return done.map_err(Failed::said),
        }
        // It stopped while starting. Damaged files are downloaded again;
        // otherwise it may have been a moment's trouble, so once more.
        if let Some(bad) = damaged(&dir) {
            tracing::warn!(bad, "the manga engine is damaged; it will be downloaded again");
            let e = "The manga engine was damaged, so Biblion downloads it again".to_string();
            *self.error.lock().unwrap() = Some(e.clone());
            return Err(e);
        }
        tracing::warn!("the manga engine stopped while starting; trying once more");
        match self.try_start(&dir) {
            Err(Early) => {
                let e = format!("The manga engine stopped while starting: {}", reason(&dir.join("engine.log")));
                tracing::warn!("{e}");
                *self.error.lock().unwrap() = Some(e.clone());
                Err(e)
            }
            done => done.map_err(Failed::said),
        }
    }

    fn try_start(&self, dir: &Path) -> Result<u16, Failed> {
        let port = {
            let mut process = self.process.lock().unwrap();
            if let Some(p) = process.as_mut() {
                if matches!(p.child.try_wait(), Ok(None)) {
                    if p.ready {
                        return Ok(p.port);
                    }
                    p.port
                } else {
                    *process = None;
                    self.spawn(dir, &mut process).map_err(Late)?
                }
            } else {
                self.spawn(dir, &mut process).map_err(Late)?
            }
        };
        self.wait(port)
    }

    fn spawn(&self, dir: &Path, slot: &mut Option<Process>) -> Result<u16, String> {
        let fail = |e: io::Error| format!("The manga engine could not start: {e}");
        let root = dir.join("data");
        end_leftover(dir);
        let port = free_port().map_err(fail)?;
        write_settings(&root, port).map_err(fail)?;
        let log = fs::File::create(dir.join("engine.log")).map_err(fail)?;
        let mut cmd = Command::new(java_bin(dir));
        cmd.args([
            // Little memory, and given back when idle.
            "-Xms32m",
            "-Xmx768m",
            "-XX:+UseSerialGC",
            "-Djava.awt.headless=true",
        ])
        .arg(format!("-Dsuwayomi.tachidesk.config.server.rootDir={}", java_path(&root)))
        .arg(format!("-Djava.io.tmpdir={}", java_path(&dir.join("tmp"))))
        .arg("-jar")
        .arg(dir.join(SERVER.name))
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(fail)?)
        .stderr(log);
        let _ = fs::create_dir_all(dir.join("tmp"));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let child = cmd.spawn().map_err(fail)?;
        let _ = fs::write(dir.join(PID_FILE), child.id().to_string());
        *self.error.lock().unwrap() = None;
        *slot = Some(Process { child, port, ready: false });
        Ok(port)
    }

    /// Asks the engine who it is until it answers.
    fn wait(&self, port: u16) -> Result<u16, Failed> {
        let agent: ureq::Agent = ureq::Agent::config_builder().proxy(None).timeout_global(Some(Duration::from_secs(5))).build().into();
        let url = format!("http://127.0.0.1:{port}/api/graphql");
        let started = Instant::now();
        loop {
            let answer = agent.post(&url).header("Content-Type", "application/json").header("Authorization", authorization()).send(r#"{"query":"{ aboutServer { version } }"}"#);
            if answer.is_ok_and(|r| r.status() == 200) {
                if let Some(p) = self.process.lock().unwrap().as_mut().filter(|p| p.port == port) {
                    p.ready = true;
                }
                return Ok(port);
            }
            {
                let mut process = self.process.lock().unwrap();
                let Some(p) = process.as_mut().filter(|p| p.port == port) else {
                    return Err(Late("The manga engine was stopped".into()));
                };
                if !matches!(p.child.try_wait(), Ok(None)) {
                    *process = None;
                    return Err(Early);
                }
            }
            if started.elapsed() > Duration::from_secs(180) {
                self.stop();
                let e = "The manga engine took too long to start".to_string();
                *self.error.lock().unwrap() = Some(e.clone());
                return Err(Late(e));
            }
            std::thread::sleep(Duration::from_millis(400));
        }
    }

    /// Asks the engine to close (so its database is left in order), and ends
    /// it if it has not after a few seconds.
    pub fn stop(&self) {
        let Some(mut p) = self.process.lock().unwrap().take() else { return };
        let pid = p.child.id();
        #[cfg(unix)]
        {
            let _ = Command::new("kill").args(["-TERM", &p.child.id().to_string()]).status();
            let until = Instant::now() + Duration::from_secs(8);
            while Instant::now() < until && matches!(p.child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        let _ = p.child.kill();
        let _ = p.child.wait();
        forget_pid(pid);
    }

    /// Answers the engine's GraphQL, once it is running.
    #[allow(dead_code)]
    pub fn port(&self) -> Option<u16> {
        self.process.lock().unwrap().as_ref().filter(|p| p.ready).map(|p| p.port)
    }
}

/// The engine's answers, read on this computer only.
fn local() -> ureq::Agent {
    ureq::Agent::config_builder().proxy(None).http_status_as_error(false).timeout_global(Some(Duration::from_secs(90))).build().into()
}

/// Asks the engine's GraphQL; gives its `data`, or the first error it tells.
pub fn query(port: u16, body: &serde_json::Value) -> Result<serde_json::Value, String> {
    let url = format!("http://127.0.0.1:{port}/api/graphql");
    let mut res = local().post(&url).header("Content-Type", "application/json").header("Authorization", authorization()).send(body.to_string()).map_err(|e| format!("The manga engine did not answer: {e}"))?;
    let text = res.body_mut().with_config().limit(32 << 20).read_to_string().map_err(|e| format!("The manga engine did not answer: {e}"))?;
    let answer: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("The manga engine did not answer: {e}"))?;
    if let Some(message) = answer.pointer("/errors/0/message").and_then(|m| m.as_str()) {
        return Err(plain(message));
    }
    Ok(answer.get("data").cloned().unwrap_or_default())
}

/// The engine's errors come with Java's whole trace: only what a person
/// can act on is kept.
pub fn plain(message: &str) -> String {
    let first = message.lines().next().unwrap_or_default();
    let text = match first.find(") : ") {
        Some(i) if first.starts_with("Exception while fetching data") => &first[i + 4..],
        _ => first,
    };
    // "Cloudflare bypass currently disabled  java.io.IOException: …"
    let cut = [text.find("  "), text.find(" java."), text.find(" kotlin."), text.find(" eu.kanade.")].into_iter().flatten().min();
    let text = cut.map_or(text, |i| &text[..i]).trim();
    let text = text.rsplit_once("Exception: ").map_or(text, |(_, rest)| rest).trim();
    let lower = text.to_lowercase();
    if lower.contains("cloudflare") {
        return "This site checks for robots (Cloudflare), and the manga engine cannot pass that check".into();
    }
    if let Some(code) = lower.strip_prefix("http error ") {
        return format!("The site answered with an error ({})", code.trim());
    }
    if lower.contains("url is not valid") {
        return "That address is not a list of extensions".into();
    }
    if lower.contains("timeout") || lower.contains("timed out") {
        return "The site took too long to answer".into();
    }
    if lower.contains("unknownhost") || lower.contains("unable to resolve host") {
        return "The site could not be reached".into();
    }
    if text.is_empty() { "The manga engine could not do that".into() } else { text.to_string() }
}

/// A picture the engine serves (a cover, an icon): only its own addresses.
pub fn image(port: u16, path: &str) -> Result<Vec<u8>, String> {
    if !path.starts_with("/api/") || path.contains("..") {
        return Err("Not a picture of the manga engine".into());
    }
    let mut res = local().get(&format!("http://127.0.0.1:{port}{path}")).header("Authorization", authorization()).call().map_err(|e| e.to_string())?;
    if res.status() != 200 {
        return Err(format!("No picture ({})", res.status()));
    }
    res.body_mut().with_config().limit(16 << 20).read_to_vec().map_err(|e| e.to_string())
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
    }
}


/// Where the running engine's process number is kept, so one left behind
/// (Biblion ended without closing it) is found and closed next time.
const PID_FILE: &str = "engine.pid";

fn forget_pid(_pid: u32) {
    if let Some(dir) = LAST_DIR.lock().unwrap().as_ref() {
        let _ = fs::remove_file(dir.join(PID_FILE));
    }
}

static LAST_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Closes an engine an earlier Biblion left running: it holds the engine's
/// database, and a new one cannot start while it does. Only ours is touched:
/// the process must be running our own server file.
fn end_leftover(dir: &Path) {
    *LAST_DIR.lock().unwrap() = Some(dir.to_path_buf());
    let Some(pid) = fs::read_to_string(dir.join(PID_FILE)).ok().and_then(|s| s.trim().parse::<u32>().ok()) else { return };
    let _ = fs::remove_file(dir.join(PID_FILE));
    if !is_our_engine(pid, dir) {
        return;
    }
    tracing::info!(pid, "closing a manga engine left running");
    #[cfg(unix)]
    {
        let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
        let until = Instant::now() + Duration::from_secs(8);
        while Instant::now() < until && is_our_engine(pid, dir) {
            std::thread::sleep(Duration::from_millis(100));
        }
        if is_our_engine(pid, dir) {
            let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).status();
            std::thread::sleep(Duration::from_millis(300));
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(0x0800_0000).status();
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(target_os = "linux")]
fn is_our_engine(pid: u32, dir: &Path) -> bool {
    fs::read(format!("/proc/{pid}/cmdline"))
        .map(|c| String::from_utf8_lossy(&c).contains(&dir.join(SERVER.name).to_string_lossy().to_string()))
        .unwrap_or(false)
}

#[cfg(all(unix, not(target_os = "linux")))]
fn is_our_engine(pid: u32, dir: &Path) -> bool {
    Command::new("ps")
        .args(["-o", "command=", "-p", &pid.to_string()])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(&dir.join(SERVER.name).to_string_lossy().to_string()))
        .unwrap_or(false)
}

#[cfg(windows)]
fn is_our_engine(pid: u32, _dir: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("java"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_long_paths_are_given_plainly() {
        assert_eq!(java_path(Path::new(r"\\?\C:\Users\matia\Biblion\Data\suwayomi\data")), r"C:\Users\matia\Biblion\Data\suwayomi\data");
        assert_eq!(java_path(Path::new(r"\\?\UNC\server\share\Biblion")), r"\\server\share\Biblion");
        assert_eq!(java_path(Path::new("/home/ana/Biblion/Data")), "/home/ana/Biblion/Data");
    }

    #[test]
    fn errors_are_said_plainly() {
        let trace = "Exception while fetching data (/fetchSourceManga) : Cloudflare bypass currently disabled  java.io.IOException: Cloudflare bypass currently disabled\n\tat keiyoushi.b.v.a(Unknown Source)";
        assert_eq!(plain(trace), "This site checks for robots (Cloudflare), and the manga engine cannot pass that check");
        assert_eq!(plain("Exception while fetching data (/addExtensionStore) : HTTP error 404\r\n\r\neu.kanade.tachiyomi.network.HttpException: HTTP error 404"), "The site answered with an error (404)");
        assert_eq!(plain("Exception while fetching data (/x) : java.lang.IllegalArgumentException: Provided legacy store url is not valid\n\tat"), "That address is not a list of extensions");
        assert_eq!(plain("Exception while fetching data (/x) : java.lang.IllegalStateException: Source is gone\n\tat"), "Source is gone");
    }

    #[test]
    fn biblions_settings_win_and_do_not_pile_up() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("server.conf"), "server.port = 4567\nserver.extensionRepos = [\"x\"]\n").unwrap();
        write_settings(tmp.path(), 5000).unwrap();
        write_settings(tmp.path(), 5001).unwrap();
        let conf = fs::read_to_string(tmp.path().join("server.conf")).unwrap();
        assert!(conf.starts_with("server.port = 4567\nserver.extensionRepos = [\"x\"]"));
        assert_eq!(conf.matches("# Set by Biblion").count(), 1);
        assert!(conf.trim_end().ends_with("server.downloadAsCbz = true"));
        assert!(conf.contains("server.port = 5001") && conf.contains("server.ip = \"127.0.0.1\""));
        assert!(conf.contains("server.authMode = BASIC_AUTH") && conf.contains(secret()) && secret().len() == 48);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(tmp.path().join("server.conf")).unwrap().permissions()) & 0o777, 0o600);
    }

    #[test]
    fn java_is_taken_out_of_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join("java.tar.gz");
        let mut b = tar::Builder::new(flate2::write::GzEncoder::new(fs::File::create(&archive).unwrap(), flate2::Compression::fast()));
        let mut h = tar::Header::new_gnu();
        h.set_size(2);
        h.set_mode(0o755);
        b.append_data(&mut h, "jdk-25-jre/bin/java", &b"hi"[..]).unwrap();
        b.into_inner().unwrap().finish().unwrap();
        unpack(&archive, &tmp.path().join("java")).unwrap();
        assert_eq!(fs::read(tmp.path().join("java/bin/java")).unwrap(), b"hi");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(tmp.path().join("java/bin/java")).unwrap().permissions().mode() & 0o111, 0o111);
        }
    }

    #[test]
    fn nothing_runs_before_it_is_there() {
        let tmp = tempfile::tempdir().unwrap();
        let e = Engine::default();
        assert!(e.start(tmp.path()).is_err());
        let s = e.status(tmp.path());
        assert_eq!((s.installed, s.run), (false, Run::Stopped));
    }

    /// Downloads ~245 MB and starts the real engine. With BIBLION_ENGINE set
    /// to an engine folder already downloaded, a copy of it is used instead.
    #[test]
    #[ignore]
    fn live_engine() {
        let tmp = tempfile::tempdir().unwrap();
        match std::env::var_os("BIBLION_ENGINE") {
            Some(from) => assert!(std::process::Command::new("cp").arg("-a").arg(from).arg(dir(tmp.path())).status().unwrap().success()),
            None => install(tmp.path(), &AtomicBool::new(false), &|_| {}).unwrap(),
        }
        let e = Engine::default();
        let port = e.start(tmp.path()).unwrap();
        assert_eq!(e.status(tmp.path()).run, Run::Running);
        assert_eq!(e.port(), Some(port));
        // Biblion gets in; anyone else without the password does not.
        assert!(query(port, &serde_json::json!({ "query": "{ aboutServer { version } }" })).is_ok());
        let ask = |auth: Option<String>| {
            let mut req = local().post(&format!("http://127.0.0.1:{port}/api/graphql")).header("Content-Type", "application/json");
            if let Some(a) = auth {
                req = req.header("Authorization", a);
            }
            req.send(r#"{"query":"{ aboutServer { version } }"}"#).unwrap().status()
        };
        assert_ne!(ask(None), 200);
        assert_ne!(ask(Some("Basic YmlibGlvbjp3cm9uZw==".into())), 200); // biblion:wrong
        assert_eq!(ask(Some(authorization())), 200);
        e.stop();
        assert_eq!(e.status(tmp.path()).run, Run::Stopped);
    }
}
