//! Optional Stockfish integration over the UCI protocol.
//!
//! Stockfish is GPL-3.0 and is never bundled. The user points the app at a
//! binary they installed themselves; we only start it as a subprocess and talk
//! UCI. If it is missing or misbehaves, the built-in engine is used instead.

use chess_core::analysis::Eval;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Stockfish {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    pub path: PathBuf,
    id_name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Info {
    pub eval: Eval,
    pub depth: u8,
    pub nodes: u64,
    pub pv: Vec<String>,
    pub best: Option<String>,
    pub time_ms: u64,
}

impl Stockfish {
    pub fn spawn(path: &Path) -> Result<Self, String> {
        let mut child = Command::new(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("could not start {}: {e}", path.display()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Stockfish stdin unavailable".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Stockfish stdout unavailable".to_string())?;
        let mut sf = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            path: path.to_path_buf(),
            id_name: None,
        };
        sf.send("uci")?;
        let started = Instant::now();
        loop {
            if started.elapsed() > Duration::from_secs(10) {
                return Err("Stockfish did not answer 'uci'".to_string());
            }
            let line = sf.read_line()?;
            let trimmed = line.trim();
            if let Some(name) = trimmed.strip_prefix("id name ") {
                sf.id_name = Some(name.to_string());
            }
            if trimmed == "uciok" {
                break;
            }
        }
        Ok(sf)
    }

    /// The `id name` reported during the UCI handshake, if any.
    pub fn name(&self) -> Option<&str> {
        self.id_name.as_deref()
    }

    fn send(&mut self, line: &str) -> Result<(), String> {
        writeln!(self.stdin, "{line}").map_err(|e| format!("write failed: {e}"))?;
        self.stdin.flush().map_err(|e| format!("flush failed: {e}"))
    }

    fn read_line(&mut self) -> Result<String, String> {
        let mut line = String::new();
        let n = self
            .stdout
            .read_line(&mut line)
            .map_err(|e| format!("read failed: {e}"))?;
        if n == 0 {
            return Err("Stockfish closed the connection".to_string());
        }
        Ok(line)
    }

    fn wait_for(&mut self, token: &str, timeout: Duration) -> Result<(), String> {
        let started = Instant::now();
        loop {
            if started.elapsed() > timeout {
                return Err(format!("Stockfish did not answer '{token}'"));
            }
            let line = self.read_line()?;
            if line.trim() == token {
                return Ok(());
            }
        }
    }

    pub fn configure(
        &mut self,
        threads: u32,
        hash_mb: u32,
        skill: Option<u8>,
    ) -> Result<(), String> {
        self.send(&format!(
            "setoption name Threads value {}",
            threads.clamp(1, 64)
        ))?;
        self.send(&format!(
            "setoption name Hash value {}",
            hash_mb.clamp(16, 4096)
        ))?;
        if let Some(skill) = skill {
            self.send(&format!(
                "setoption name Skill Level value {}",
                skill.min(20)
            ))?;
        }
        self.send("isready")?;
        self.wait_for("readyok", Duration::from_secs(10))
    }

    pub fn set_skill(&mut self, skill: u8) -> Result<(), String> {
        self.send(&format!(
            "setoption name Skill Level value {}",
            skill.min(20)
        ))
    }

    /// Ask Stockfish to analyse a FEN. `depth` is a ceiling; `movetime_ms` is
    /// the maximum thinking time. Stockfish stops at whichever comes first.
    pub fn analyse(&mut self, fen: &str, depth: u8, movetime_ms: u64) -> Result<Info, String> {
        let started = Instant::now();
        self.send("ucinewgame")?;
        self.send(&format!("position fen {fen}"))?;
        self.send(&format!(
            "go depth {} movetime {}",
            depth.clamp(1, 40),
            movetime_ms.max(20)
        ))?;

        let mut eval = Eval::Cp(0);
        let mut best_depth = 0u8;
        let mut nodes = 0u64;
        let mut pv: Vec<String> = Vec::new();
        let timeout = Duration::from_millis(movetime_ms.max(20) + 20_000);
        let best = loop {
            if started.elapsed() > timeout {
                let _ = self.send("stop");
                return Err("Stockfish analysis timed out".to_string());
            }
            let line = self.read_line()?;
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("info ") {
                if rest.contains(" pv ") || rest.ends_with(" pv") || rest.starts_with("depth") {
                    if let Some((info_depth, info_nodes, info_eval, info_pv)) = parse_info(rest) {
                        if info_depth >= best_depth {
                            best_depth = info_depth;
                            nodes = info_nodes;
                            eval = info_eval;
                            if !info_pv.is_empty() {
                                pv = info_pv;
                            }
                        }
                    }
                }
            } else if let Some(rest) = trimmed.strip_prefix("bestmove ") {
                break rest.split_whitespace().next().map(str::to_string);
            }
        };
        Ok(Info {
            eval,
            depth: best_depth,
            nodes,
            pv,
            best,
            time_ms: started.elapsed().as_millis() as u64,
        })
    }

    pub fn quit(&mut self) {
        let _ = self.send("quit");
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Stockfish {
    fn drop(&mut self) {
        let _ = self.send("quit");
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Start the binary once, read its advertised name and shut it down. This is
/// only for the explicit "test Stockfish" control; it never runs at startup.
pub fn probe_version(path: &Path) -> Result<String, String> {
    let mut sf = Stockfish::spawn(path)?;
    let name = sf
        .name()
        .map(str::to_string)
        .unwrap_or_else(|| format!("UCI engine at {}", path.display()));
    sf.quit();
    Ok(name)
}

/// Parse a UCI `info` line body into depth/nodes/eval/pv. Returns `None` for
/// lines without a score (e.g. only `currmove`).
fn parse_info(rest: &str) -> Option<(u8, u64, Eval, Vec<String>)> {
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let mut depth = 0u8;
    let mut nodes = 0u64;
    let mut eval: Option<Eval> = None;
    let mut pv = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "depth" => {
                if let Some(v) = tokens.get(i + 1).and_then(|s| s.parse().ok()) {
                    depth = v;
                }
                i += 2;
            }
            "nodes" => {
                if let Some(v) = tokens.get(i + 1).and_then(|s| s.parse().ok()) {
                    nodes = v;
                }
                i += 2;
            }
            "score" => match tokens.get(i + 1).copied() {
                Some("cp") => {
                    let cp = tokens.get(i + 2).and_then(|s| s.parse::<i32>().ok());
                    eval = Some(Eval::Cp(cp.unwrap_or(0)));
                    i += 3;
                }
                Some("mate") => {
                    let m = tokens.get(i + 2).and_then(|s| s.parse::<i32>().ok());
                    eval = Some(Eval::Mate(m.unwrap_or(0)));
                    i += 3;
                }
                _ => i += 1,
            },
            "pv" => {
                pv = tokens[i + 1..].iter().map(|s| s.to_string()).collect();
                break;
            }
            _ => i += 1,
        }
    }
    eval.map(|eval| (depth, nodes, eval, pv))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_info_line() {
        let rest =
            "depth 18 seldepth 24 multipv 1 score cp 34 nodes 123456 nps 900000 pv e2e4 e7e5 g1f3";
        let (depth, nodes, eval, pv) = parse_info(rest).unwrap();
        assert_eq!(depth, 18);
        assert_eq!(nodes, 123456);
        assert_eq!(eval, Eval::Cp(34));
        assert_eq!(pv, vec!["e2e4", "e7e5", "g1f3"]);
    }

    #[test]
    fn parses_mate_score() {
        let rest = "depth 12 score mate -3 nodes 42 pv h7h8q";
        let (_, _, eval, _) = parse_info(rest).unwrap();
        assert_eq!(eval, Eval::Mate(-3));
    }
}
