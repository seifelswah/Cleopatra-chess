//! Background engine service.
//!
//! The UI thread sends requests over a channel and polls responses each frame.
//! It never starts a search, spawns a process or blocks. Requests are handled
//! one at a time; a newer request can cancel an in-flight game analysis between
//! positions.

use chess_core::analysis::Eval;
use chess_core::Position;
use cleopatra_engine::{search, Level, SearchLimits, SearchOptions, Style};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use crate::stockfish::{probe_version, Stockfish};

#[derive(Clone, Debug)]
pub struct EvalPoint {
    pub eval: Eval,
    pub best: Option<String>,
    pub depth: u8,
    pub nodes: u64,
    pub time_ms: u64,
    pub pv: Vec<String>,
}

#[derive(Debug)]
pub enum Request {
    Configure {
        stockfish: Option<PathBuf>,
        threads: u32,
        hash_mb: u32,
    },
    BestMove {
        id: u64,
        fen: String,
        use_stockfish: bool,
        level: Level,
    },
    AnalyseGame {
        id: u64,
        fens: Vec<String>,
        use_stockfish: bool,
        depth: u8,
        movetime_ms: u64,
    },
    /// Explicitly start a binary once to confirm it speaks UCI. Runs on the
    /// worker thread so a slow or broken binary can never freeze the UI.
    Probe { path: PathBuf },
}

/// Compact, honest number formatting for search statistics.
pub fn format_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

/// Milliseconds as a short human duration.
pub fn format_ms(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms} ms")
    } else {
        format!("{:.1} s", ms as f64 / 1_000.0)
    }
}

#[derive(Debug)]
pub enum Response {
    Configured {
        stockfish: Option<String>,
        error: Option<String>,
    },
    BestMove {
        id: u64,
        best_uci: Option<String>,
        eval: Eval,
        depth: u8,
        nodes: u64,
        time_ms: u64,
        pv: Vec<String>,
    },
    Progress {
        id: u64,
        index: usize,
        total: usize,
        point: EvalPoint,
    },
    Done {
        id: u64,
        points: Vec<EvalPoint>,
        elapsed_ms: u64,
    },
    Error {
        id: u64,
        message: String,
    },
    Probed {
        name: Option<String>,
        error: Option<String>,
    },
}

pub struct EngineService {
    tx: Sender<Request>,
    rx: Receiver<Response>,
    cancel: Arc<AtomicBool>,
}

impl EngineService {
    pub fn spawn() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<Request>();
        let (res_tx, res_rx) = mpsc::channel::<Response>();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = cancel.clone();
        std::thread::Builder::new()
            .name("cleopatra-engine".into())
            .spawn(move || {
                let mut worker = Worker {
                    sf: None,
                    sf_label: None,
                    cancel: cancel_worker,
                };
                worker.run(req_rx, res_tx);
            })
            .ok();
        Self {
            tx: req_tx,
            rx: res_rx,
            cancel,
        }
    }

    pub fn send(&self, request: Request) {
        let _ = self.tx.send(request);
    }

    pub fn cancel_current(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn try_recv(&self) -> Option<Response> {
        self.rx.try_recv().ok()
    }
}

struct Worker {
    sf: Option<Stockfish>,
    sf_label: Option<String>,
    cancel: Arc<AtomicBool>,
}

fn skill_for(level: Level) -> u8 {
    match level {
        Level::Beginner => 0,
        Level::Intermediate => 4,
        Level::Advanced => 11,
        Level::Expert => 20,
    }
}

fn movetime_for(level: Level) -> u64 {
    match level {
        Level::Beginner => 120,
        Level::Intermediate => 500,
        Level::Advanced => 1_200,
        Level::Expert => 2_500,
    }
}

impl Worker {
    fn run(&mut self, rx: Receiver<Request>, tx: Sender<Response>) {
        while let Ok(request) = rx.recv() {
            match request {
                Request::Configure {
                    stockfish,
                    threads,
                    hash_mb,
                } => {
                    self.sf = None;
                    self.sf_label = None;
                    let mut error = None;
                    if let Some(path) = stockfish {
                        match Stockfish::spawn(&path) {
                            Ok(mut sf) => match sf.configure(threads, hash_mb, None) {
                                Ok(()) => {
                                    let name = sf.name().unwrap_or("Stockfish").to_string();
                                    self.sf_label = Some(format!("{name} · {}", sf.path.display()));
                                    self.sf = Some(sf);
                                }
                                Err(err) => error = Some(err),
                            },
                            Err(err) => error = Some(err),
                        }
                    }
                    let _ = tx.send(Response::Configured {
                        stockfish: self.sf_label.clone(),
                        error,
                    });
                }
                Request::BestMove {
                    id,
                    fen,
                    use_stockfish,
                    level,
                } => {
                    self.cancel.store(false, Ordering::SeqCst);
                    match self.best_move(&fen, use_stockfish, level) {
                        Ok(response) => {
                            let _ = tx.send(Response::BestMove {
                                id,
                                best_uci: response.0,
                                eval: response.1,
                                depth: response.2,
                                nodes: response.3,
                                time_ms: response.4,
                                pv: response.5,
                            });
                        }
                        Err(message) => {
                            let _ = tx.send(Response::Error { id, message });
                        }
                    }
                }
                Request::Probe { path } => {
                    let (name, error) = match probe_version(&path) {
                        Ok(name) => (Some(name), None),
                        Err(err) => (None, Some(err)),
                    };
                    let _ = tx.send(Response::Probed { name, error });
                }
                Request::AnalyseGame {
                    id,
                    fens,
                    use_stockfish,
                    depth,
                    movetime_ms,
                } => {
                    self.cancel.store(false, Ordering::SeqCst);
                    let total = fens.len();
                    let started = std::time::Instant::now();
                    let mut points = Vec::with_capacity(total);
                    let mut failed = None;
                    for (index, fen) in fens.iter().enumerate() {
                        if self.cancel.load(Ordering::SeqCst) {
                            break;
                        }
                        match self.analyse_one(fen, use_stockfish, depth, movetime_ms) {
                            Ok(point) => {
                                let _ = tx.send(Response::Progress {
                                    id,
                                    index,
                                    total,
                                    point: point.clone(),
                                });
                                points.push(point);
                            }
                            Err(message) => {
                                failed = Some(message);
                                break;
                            }
                        }
                    }
                    if self.cancel.load(Ordering::SeqCst) {
                        continue;
                    }
                    match failed {
                        Some(message) => {
                            let _ = tx.send(Response::Error { id, message });
                        }
                        None => {
                            let _ = tx.send(Response::Done {
                                id,
                                points,
                                elapsed_ms: started.elapsed().as_millis() as u64,
                            });
                        }
                    }
                }
            }
        }
    }

    fn best_move(
        &mut self,
        fen: &str,
        use_stockfish: bool,
        level: Level,
    ) -> Result<(Option<String>, Eval, u8, u64, u64, Vec<String>), String> {
        if use_stockfish {
            if let Some(sf) = self.sf.as_mut() {
                sf.set_skill(skill_for(level))?;
                let info = sf.analyse(fen, 22, movetime_for(level))?;
                sf.set_skill(20)?;
                return Ok((
                    info.best,
                    info.eval,
                    info.depth,
                    info.nodes,
                    info.time_ms,
                    info.pv,
                ));
            }
        }
        let pos = Position::from_fen(fen).map_err(|e| e.to_string())?;
        let options = level.options();
        let result = search(&pos, options);
        let eval = match result.mate_in {
            Some(n) => Eval::Mate(n),
            None => Eval::Cp(result.score),
        };
        Ok((
            result.best_move.map(|m| m.to_uci()),
            eval,
            result.depth,
            result.nodes,
            result.time_ms,
            result.pv.iter().map(|m| m.to_uci()).collect(),
        ))
    }

    fn analyse_one(
        &mut self,
        fen: &str,
        use_stockfish: bool,
        depth: u8,
        movetime_ms: u64,
    ) -> Result<EvalPoint, String> {
        if use_stockfish {
            if let Some(sf) = self.sf.as_mut() {
                sf.set_skill(20)?;
                let info = sf.analyse(fen, depth, movetime_ms)?;
                return Ok(EvalPoint {
                    eval: info.eval,
                    best: info.best,
                    depth: info.depth,
                    nodes: info.nodes,
                    time_ms: info.time_ms,
                    pv: info.pv,
                });
            }
        }
        let pos = Position::from_fen(fen).map_err(|e| e.to_string())?;
        let options = SearchOptions {
            limits: SearchLimits {
                depth: depth.clamp(1, 18),
                movetime_ms: Some(movetime_ms.max(20)),
                nodes: None,
            },
            style: Style::Balanced,
            randomness_cp: 0,
            random_chance: 0.0,
        };
        let result = search(&pos, options);
        let eval = match result.mate_in {
            Some(n) => Eval::Mate(n),
            None => Eval::Cp(result.score),
        };
        Ok(EvalPoint {
            eval,
            best: result.best_move.map(|m| m.to_uci()),
            depth: result.depth,
            nodes: result.nodes,
            time_ms: result.time_ms,
            pv: result.pv.iter().map(|m| m.to_uci()).collect(),
        })
    }
}
