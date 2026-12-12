//! Chess.com public API client.
//!
//! Only the documented read-only PubAPI is used:
//!   GET https://api.chess.com/pub/player/{username}
//!   GET https://api.chess.com/pub/player/{username}/stats
//!   GET https://api.chess.com/pub/player/{username}/games/archives
//!   GET https://api.chess.com/pub/player/{username}/games/{YYYY}/{MM}
//!
//! There is no login, no write access, no scraping and no impersonation. The
//! username is supplied by the user and everything stays local.

use serde_json::Value;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

const UA: &str = "CleopatraChess/0.1 (free open-source chess app)";

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub username: String,
    pub name: Option<String>,
    pub title: Option<String>,
    pub avatar: Option<String>,
    pub url: Option<String>,
    pub country: Option<String>,
    pub joined: Option<i64>,
    pub last_online: Option<i64>,
    pub status: Option<String>,
    pub followers: Option<u64>,
    pub rapid: Option<u32>,
    pub blitz: Option<u32>,
    pub bullet: Option<u32>,
    pub daily: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct ImportedGame {
    pub pgn: String,
    pub url: String,
    pub time_class: String,
    pub white: String,
    pub black: String,
    pub white_rating: Option<u32>,
    pub black_rating: Option<u32>,
    pub end_time: Option<i64>,
    pub white_result: String,
    pub black_result: String,
}

pub struct ChesscomClient {
    client: reqwest::blocking::Client,
}

impl ChesscomClient {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(UA)
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("could not build HTTP client: {e}"))?;
        Ok(Self { client })
    }

    fn get_json(&self, url: &str) -> Result<Value, String> {
        let response = self
            .client
            .get(url)
            .send()
            .map_err(|e| format!("request failed: {e}"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(match status.as_u16() {
                404 => "Chess.com user not found.".to_string(),
                429 => "Chess.com rate limit reached. Try again later.".to_string(),
                _ => format!("Chess.com returned HTTP {status}."),
            });
        }
        response
            .json::<Value>()
            .map_err(|e| format!("invalid Chess.com response: {e}"))
    }

    pub fn profile(&self, username: &str) -> Result<Profile, String> {
        let user = normalize_username(username)?;
        let base = format!("https://api.chess.com/pub/player/{user}");
        let profile = self.get_json(&base)?;
        let stats = self
            .get_json(&format!("{base}/stats"))
            .unwrap_or(Value::Null);
        Ok(Profile {
            username: profile
                .get("username")
                .and_then(Value::as_str)
                .unwrap_or(&user)
                .to_string(),
            name: profile
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string),
            title: profile
                .get("title")
                .and_then(Value::as_str)
                .map(str::to_string),
            avatar: profile
                .get("avatar")
                .and_then(Value::as_str)
                .map(str::to_string),
            url: profile
                .get("url")
                .and_then(Value::as_str)
                .map(str::to_string),
            country: profile
                .get("country")
                .and_then(Value::as_str)
                .map(str::to_string),
            joined: profile.get("joined").and_then(Value::as_i64),
            last_online: profile.get("last_online").and_then(Value::as_i64),
            status: profile
                .get("status")
                .and_then(Value::as_str)
                .map(str::to_string),
            followers: profile.get("followers").and_then(Value::as_u64),
            rapid: rating(&stats, "chess_rapid"),
            blitz: rating(&stats, "chess_blitz"),
            bullet: rating(&stats, "chess_bullet"),
            daily: rating(&stats, "chess_daily"),
        })
    }

    pub fn recent_games(&self, username: &str, limit: usize) -> Result<Vec<ImportedGame>, String> {
        let user = normalize_username(username)?;
        let base = format!("https://api.chess.com/pub/player/{user}");
        let archives = self.get_json(&format!("{base}/games/archives"))?;
        let Some(list) = archives.get("archives").and_then(Value::as_array) else {
            return Ok(Vec::new());
        };
        let mut games = Vec::new();
        for archive in list.iter().rev().take(3) {
            let Some(url) = archive.as_str() else {
                continue;
            };
            let Ok(month) = self.get_json(url) else {
                continue;
            };
            let Some(batch) = month.get("games").and_then(Value::as_array) else {
                continue;
            };
            for game in batch.iter().rev() {
                let rules = game.get("rules").and_then(Value::as_str).unwrap_or("");
                if rules != "chess" {
                    continue;
                }
                let Some(pgn) = game.get("pgn").and_then(Value::as_str) else {
                    continue;
                };
                let white = game.get("white").cloned().unwrap_or(Value::Null);
                let black = game.get("black").cloned().unwrap_or(Value::Null);
                games.push(ImportedGame {
                    pgn: pgn.to_string(),
                    url: game
                        .get("url")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    time_class: game
                        .get("time_class")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    white: white
                        .get("username")
                        .and_then(Value::as_str)
                        .unwrap_or("White")
                        .to_string(),
                    black: black
                        .get("username")
                        .and_then(Value::as_str)
                        .unwrap_or("Black")
                        .to_string(),
                    white_rating: white
                        .get("rating")
                        .and_then(Value::as_u64)
                        .map(|v| v as u32),
                    black_rating: black
                        .get("rating")
                        .and_then(Value::as_u64)
                        .map(|v| v as u32),
                    end_time: game.get("end_time").and_then(Value::as_i64),
                    white_result: white
                        .get("result")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    black_result: black
                        .get("result")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                });
                if games.len() >= limit {
                    return Ok(games);
                }
            }
        }
        Ok(games)
    }
}

fn rating(stats: &Value, key: &str) -> Option<u32> {
    stats
        .get(key)
        .and_then(|v| v.get("last"))
        .and_then(|v| v.get("rating"))
        .and_then(Value::as_u64)
        .map(|v| v as u32)
}

fn normalize_username(username: &str) -> Result<String, String> {
    let trimmed = username.trim();
    if trimmed.is_empty() {
        return Err("Enter a Chess.com username.".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err("That does not look like a Chess.com username.".to_string());
    }
    Ok(trimmed.to_ascii_lowercase())
}

#[derive(Clone, Debug)]
pub enum Request {
    Profile {
        id: u64,
        username: String,
    },
    Games {
        id: u64,
        username: String,
        limit: usize,
    },
}

#[derive(Clone, Debug)]
pub enum Response {
    Profile { id: u64, profile: Profile },
    Games { id: u64, games: Vec<ImportedGame> },
    Error { id: u64, message: String },
}

pub struct ChesscomService {
    tx: Sender<Request>,
    rx: Receiver<Response>,
}

impl ChesscomService {
    pub fn spawn() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<Request>();
        let (res_tx, res_rx) = mpsc::channel::<Response>();
        std::thread::Builder::new()
            .name("cleopatra-chesscom".into())
            .spawn(move || {
                let client = match ChesscomClient::new() {
                    Ok(client) => client,
                    Err(err) => {
                        while let Ok(request) = req_rx.recv() {
                            let id = match &request {
                                Request::Profile { id, .. } => *id,
                                Request::Games { id, .. } => *id,
                            };
                            let _ = res_tx.send(Response::Error {
                                id,
                                message: err.clone(),
                            });
                        }
                        return;
                    }
                };
                while let Ok(request) = req_rx.recv() {
                    match request {
                        Request::Profile { id, username } => match client.profile(&username) {
                            Ok(profile) => {
                                let _ = res_tx.send(Response::Profile { id, profile });
                            }
                            Err(message) => {
                                let _ = res_tx.send(Response::Error { id, message });
                            }
                        },
                        Request::Games {
                            id,
                            username,
                            limit,
                        } => match client.recent_games(&username, limit) {
                            Ok(games) => {
                                let _ = res_tx.send(Response::Games { id, games });
                            }
                            Err(message) => {
                                let _ = res_tx.send(Response::Error { id, message });
                            }
                        },
                    }
                }
            })
            .ok();
        Self {
            tx: req_tx,
            rx: res_rx,
        }
    }

    pub fn send(&self, request: Request) {
        let _ = self.tx.send(request);
    }

    pub fn try_recv(&self) -> Option<Response> {
        self.rx.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_usernames() {
        assert_eq!(normalize_username(" Hikaru ").unwrap(), "hikaru");
        assert!(normalize_username("bad name").is_err());
        assert!(normalize_username("").is_err());
        assert!(normalize_username("a/b").is_err());
    }
}
