//! Move sounds.
//!
//! There is no audio crate dependency: we synthesise tiny WAV files once and
//! hand them to a system player (`pw-play`, `paplay`, `aplay` or `ffplay`) on a
//! dedicated thread. If none is present, sound is simply reported unavailable
//! rather than pretending to work.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Move,
    Capture,
    Castle,
    Check,
    GameEnd,
}

pub struct SoundPlayer {
    tx: Option<Sender<Sound>>,
    backend: Option<&'static str>,
}

impl SoundPlayer {
    pub fn new() -> Self {
        let backend = detect_backend();
        let Some(backend) = backend else {
            return Self {
                tx: None,
                backend: None,
            };
        };
        let Some(files) = synth_files() else {
            return Self {
                tx: None,
                backend: None,
            };
        };
        let (tx, rx) = mpsc::channel::<Sound>();
        let worker_files = files.clone();
        let worker_backend = backend;
        std::thread::Builder::new()
            .name("cleopatra-audio".into())
            .spawn(move || {
                while let Ok(sound) = rx.recv() {
                    let path = &worker_files[index(sound)];
                    let mut cmd = std::process::Command::new(worker_backend);
                    match worker_backend {
                        "pw-play" | "paplay" | "aplay" => {
                            cmd.arg(path);
                        }
                        "ffplay" => {
                            cmd.args(["-nodisp", "-autoexit", "-loglevel", "quiet"])
                                .arg(path);
                        }
                        _ => {}
                    }
                    let _ = cmd
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status();
                }
            })
            .ok();
        Self {
            tx: Some(tx),
            backend: Some(backend),
        }
    }

    pub fn backend(&self) -> Option<&'static str> {
        self.backend
    }

    pub fn play(&self, sound: Sound) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(sound);
        }
    }
}

fn index(sound: Sound) -> usize {
    match sound {
        Sound::Move => 0,
        Sound::Capture => 1,
        Sound::Castle => 2,
        Sound::Check => 3,
        Sound::GameEnd => 4,
    }
}

fn detect_backend() -> Option<&'static str> {
    for name in ["pw-play", "paplay", "aplay", "ffplay"] {
        if which(name) {
            return Some(name);
        }
    }
    None
}

fn which(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| {
        let candidate = dir.join(name);
        candidate.is_file()
    })
}

fn synth_files() -> Option<[PathBuf; 5]> {
    let dir = std::env::temp_dir().join("cleopatra-chess-sounds");
    std::fs::create_dir_all(&dir).ok()?;
    let specs: [(&str, Vec<Tone>); 5] = [
        ("move", vec![Tone::new(720.0, 60, 0.20, 0.0)]),
        (
            "capture",
            vec![
                Tone::new(330.0, 70, 0.28, 0.35),
                Tone::new(180.0, 90, 0.24, 0.10),
            ],
        ),
        (
            "castle",
            vec![
                Tone::new(560.0, 60, 0.18, 0.0),
                Tone::new(840.0, 80, 0.18, 0.0),
            ],
        ),
        (
            "check",
            vec![
                Tone::new(880.0, 70, 0.22, 0.0),
                Tone::new(1180.0, 110, 0.20, 0.15),
            ],
        ),
        (
            "end",
            vec![
                Tone::new(523.25, 130, 0.18, 0.0),
                Tone::new(659.25, 130, 0.18, 0.0),
                Tone::new(783.99, 220, 0.18, 0.0),
            ],
        ),
    ];
    let mut paths: Vec<PathBuf> = Vec::with_capacity(5);
    for (name, tones) in specs {
        let path = dir.join(format!("{name}.wav"));
        let bytes = render_wav(&tones);
        std::fs::write(&path, bytes).ok()?;
        paths.push(path);
    }
    Some([
        paths[0].clone(),
        paths[1].clone(),
        paths[2].clone(),
        paths[3].clone(),
        paths[4].clone(),
    ])
}

struct Tone {
    freq: f32,
    ms: u32,
    amp: f32,
    noise: f32,
}

impl Tone {
    fn new(freq: f32, ms: u32, amp: f32, noise: f32) -> Self {
        Self {
            freq,
            ms,
            amp,
            noise,
        }
    }
}

fn render_wav(tones: &[Tone]) -> Vec<u8> {
    const RATE: u32 = 22_050;
    let total_samples: usize = tones.iter().map(|t| (RATE * t.ms / 1000) as usize).sum();
    let mut samples: Vec<i16> = Vec::with_capacity(total_samples);
    let mut noise_state = 0x1234_5678u32;
    for tone in tones {
        let n = (RATE * tone.ms / 1000) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let envelope = (1.0 - i as f32 / n as f32).powf(2.0);
            noise_state = noise_state
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            let noise = ((noise_state >> 16) as f32 / 32768.0 - 1.0) * tone.noise;
            let value = (tone.freq * std::f32::consts::TAU * t).sin() * (1.0 - tone.noise) + noise;
            let sample = (value * tone.amp * envelope * i16::MAX as f32) as i16;
            samples.push(sample);
        }
    }
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    let _ = out.write_all(b"RIFF");
    let _ = out.write_all(&(36 + data_len).to_le_bytes());
    let _ = out.write_all(b"WAVEfmt ");
    let _ = out.write_all(&16u32.to_le_bytes());
    let _ = out.write_all(&1u16.to_le_bytes());
    let _ = out.write_all(&1u16.to_le_bytes());
    let _ = out.write_all(&RATE.to_le_bytes());
    let _ = out.write_all(&(RATE * 2).to_le_bytes());
    let _ = out.write_all(&2u16.to_le_bytes());
    let _ = out.write_all(&16u16.to_le_bytes());
    let _ = out.write_all(b"data");
    let _ = out.write_all(&data_len.to_le_bytes());
    for sample in samples {
        let _ = out.write_all(&sample.to_le_bytes());
    }
    out
}
