//! Raw PCM output through a host media process when one is available.

use std::io::Write;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};

/// Queue capacity in mixed PCM chunks between the game loop and writer thread.
const CHUNK_QUEUE_CAPACITY: usize = 4;

/// Logical PCM sample rate written to external players.
pub(crate) const OUTPUT_SAMPLE_RATE: u32 = 44_100;

/// External player command candidates in preference order.
const PLAYER_CANDIDATES: [(&str, &[&str]); 3] = [
    (
        "ffplay",
        &[
            "-nodisp",
            "-autoexit",
            "-loglevel",
            "quiet",
            "-f",
            "s16le",
            "-ar",
            "44100",
            "-ac",
            "2",
            "-",
        ],
    ),
    (
        "pw-play",
        &["--format=s16", "--rate=44100", "--channels=2", "-"],
    ),
    (
        "paplay",
        &["--raw", "--format=s16le", "--rate=44100", "--channels=2"],
    ),
];

/// Writer handle feeding raw interleaved stereo PCM to one child process.
pub(crate) struct AudioOutput {
    /// Bounded chunk queue to the writer thread.
    sender: SyncSender<Vec<i16>>,
}

impl AudioOutput {
    /// Starts the first available external player process.
    pub(crate) fn start() -> Option<Self> {
        for (program, args) in PLAYER_CANDIDATES {
            let Ok(mut child) = Command::new(program)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            else {
                continue;
            };
            let Some(stdin) = child.stdin.take() else {
                let _ = child.kill();
                let _ = child.wait();

                continue;
            };
            let (sender, receiver) = sync_channel::<Vec<i16>>(CHUNK_QUEUE_CAPACITY);
            let writer = std::thread::Builder::new()
                .name("igix-audio-writer".to_owned())
                .spawn(move || writer_loop(stdin, receiver));
            let waiter = std::thread::Builder::new()
                .name("igix-audio-wait".to_owned())
                .spawn(move || {
                    let _ = child.wait();
                });

            if writer.is_err() || waiter.is_err() {
                continue;
            }

            return Some(Self { sender });
        }

        None
    }

    /// Queues one mixed PCM chunk, dropping it if the output is busy or gone.
    pub(crate) fn write(&mut self, samples: &[i16]) -> bool {
        match self.sender.try_send(samples.to_vec()) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => true,
            Err(TrySendError::Disconnected(_)) => false,
        }
    }
}

/// Writes queued stereo chunks as little-endian bytes until the queue closes.
fn writer_loop(mut stdin: ChildStdin, receiver: std::sync::mpsc::Receiver<Vec<i16>>) {
    while let Ok(chunk) = receiver.recv() {
        let mut bytes = Vec::with_capacity(chunk.len() * 2);

        for sample in chunk {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }

        if stdin.write_all(&bytes).is_err() {
            break;
        }
    }
}
