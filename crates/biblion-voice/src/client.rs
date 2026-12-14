//! The side of the app: starts the process that speaks, and talks to it.

use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

use crate::worker::{read_answer, Order, Outcome};
use crate::{Say, VoiceError};

type Answer = Result<Vec<u8>, VoiceError>;

struct Running {
    /// The folder of the model that speaks.
    dir: PathBuf,
    child: Child,
    orders: ChildStdin,
    waiting: Arc<Mutex<HashMap<u64, Sender<Answer>>>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Running {
    fn start(mut command: Command, dir: &Path) -> std::io::Result<Running> {
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let (orders, answers) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let waiting: Arc<Mutex<HashMap<u64, Sender<Answer>>>> = Arc::default();
        let who = waiting.clone();
        std::thread::spawn(move || {
            let mut answers = BufReader::new(answers);
            while let Ok((id, outcome, body)) = read_answer(&mut answers) {
                if let Some(to) = who.lock().unwrap().remove(&id) {
                    let _ = to.send(match outcome {
                        Outcome::Sound => Ok(body),
                        Outcome::Cancelled => Err(VoiceError::Cancelled),
                        Outcome::Failed => Err(VoiceError::Engine(String::from_utf8_lossy(&body).into_owned())),
                    });
                }
            }
            // It ended: whoever was waiting is told (their sender is dropped).
            who.lock().unwrap().clear();
        });
        Ok(Running { dir: dir.into(), child, orders, waiting })
    }

    fn order(&mut self, order: &Order) -> std::io::Result<()> {
        let mut line = serde_json::to_vec(order)?;
        line.push(b'\n');
        self.orders.write_all(&line)?;
        self.orders.flush()
    }
}

#[derive(Default)]
pub struct Voice {
    running: Mutex<Option<Running>>,
    last: AtomicU64,
}

impl Voice {
    /// The sound of a sentence, as 16-bit samples. Waits for its turn.
    pub fn say(&self, say: Say, program: &Path, dir: &Path) -> Answer {
        let (send, answer) = channel();
        {
            let mut running = self.running.lock().unwrap();
            if running.as_mut().is_some_and(|r| r.dir != dir || !matches!(r.child.try_wait(), Ok(None))) {
                *running = None;
            }
            if running.is_none() {
                *running = Some(Running::start(command(program, dir), dir)?);
            }
            let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
            let r = running.as_mut().unwrap();
            r.waiting.lock().unwrap().insert(id, send);
            if let Err(e) = r.order(&Order::Say(id, say)) {
                *running = None;
                return Err(e.into());
            }
        }
        answer.recv().unwrap_or(Err(VoiceError::Cancelled))
    }

    /// Drops everything asked for until now, the sentence under way too.
    pub fn cancel(&self) {
        if let Some(r) = &mut *self.running.lock().unwrap() {
            let _ = r.order(&Order::Cancel(self.last.load(Ordering::Relaxed)));
        }
    }

    /// Ends the process and gives its memory back.
    pub fn stop(&self) {
        *self.running.lock().unwrap() = None;
    }
}

/// First argument of the app when it is started only to speak.
pub const WORKER: &str = "--voice-worker";

fn command(program: &Path, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command.arg(WORKER).arg(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}
