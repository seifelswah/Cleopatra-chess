//! Lichess public API client.
//!
//! Only documented read endpoints are used:
//!   GET https://lichess.org/api/user/{username}
//!   GET https://lichess.org/api/games/user/{username}   (NDJSON, one game per line)
//!   GET https://lichess.org/api/account                 (Bearer token, optional)
//!
//! Nothing here writes to Lichess, sends moves, or reads private data. A
//! username is enough for public data; a personal access token is optional and
//! only proves the account belongs to the person at the keyboard. The token is
//! used from memory and is never written to disk.

use serde_json::Value;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

const UA: &str = "CleopatraChess/0.1 (free open-source chess app)";

#[derive(Clone, Debug, Default)]
pub struct LichessProfile {
    pub username: String,
    pub title: Option<String>,
    pub url: String,
    pub country: Option<String>,
    /// Unix seconds.
    pub joined: Option<i64>,
    pub last_online: Option<i64>,
    pub online: bool,
    pub verified: bool,
    pub bullet: Option<u32>,
    pub blitz: Option<u32>,
    pub rapid: Option<u32>,
    pub classical: Option<u32>,
    pub correspondence: Option<u32>,
    pub games: Option<u64>,
    pub wins: Option<u64>,
    pub losses: Option<u64>,
    pub draws: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct LichessGame {
    pub pgn: String,
    pub url: String,
    pub speed: String,
    pub white: String,
    pub black: String,
    pub white_rating: Option<u32>,
    pub black_rating: Option<u32>,
    /// Unix seconds.
    pub played_at: Option<i64>,
    /// "white", "black", or `None` for a draw.
    pub winner: Option<String>,
}

pub struct LichessClient {
    client: reqwest::blocking::Client,
}

impl LichessClient {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(UA)
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("could not build HTTP client: {e}"))?;
        Ok(Self { client })
    }

    fn get(&self, url: &str, token: Option<&str>, accept: &str) -> Result<String, String> {
        let mut request = self.client.get(url).header("Accept", accept);
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let response = request.send().map_err(|e| format!("request failed: {e}"))?;
        match response.status().as_u16() {
            200 => {}
            401 => return Err("Lichess rejected that token.".to_string()),
            404 => return Err("Lichess user not found.".to_string()),
            429 => return Err("Lichess rate limit reached. Try again in a minute.".to_string()),
            code => return Err(format!("Lichess returned HTTP {code}.")),
        }
        response
            .text()
            .map_err(|e| format!("invalid Lichess response: {e}"))
    }

    /// Username behind a personal access token. Used to prove ownership before
    /// the public profile is fetched.
    pub fn account(&self, token: &str) -> Result<String, String> {
        let token = token.trim();
        if token.is_empty() {
            return Err("Paste a Lichess token or leave the field empty.".to_string());
        }
        let body = self.get(
            "https://lichess.org/api/account",
            Some(token),
            "application/json",
        )?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| format!("invalid Lichess response: {e}"))?;
        let username = value
            .get("username")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if username.is_empty() {
            return Err("That token is not attached to a Lichess account.".to_string());
        }
        Ok(username.to_string())
    }

    pub fn profile(&self, username: &str) -> Result<LichessProfile, String> {
        let user = normalize_username(username)?;
        let url = format!("https://lichess.org/api/user/{user}");
        let body = self.get(&url, None, "application/json")?;
        let value: Value =
            serde_json::from_str(&body).map_err(|e| format!("invalid Lichess response: {e}"))?;
        Ok(parse_profile(&value))
    }

    pub fn recent_games(&self, username: &str, limit: usize) -> Result<Vec<LichessGame>, String> {
        let user = normalize_username(username)?;
        // Clocks and evaluations are left out: they shorten the PGN and make
        // importing identical to the games the user sees on Lichess.
        let url = format!(
            "https://lichess.org/api/games/user/{user}?max={limit}\
             &pgnInJson=true&clocks=false&evals=false&opening=false"
        );
        let body = self.get(&url, None, "application/x-ndjson")?;
        Ok(parse_games(&body))
    }
}

/// Map a `/api/user/{name}` body.
pub fn parse_profile(value: &Value) -> LichessProfile {
    let perfs = value.get("perfs");
    let rating = |key: &str| {
        perfs
            .and_then(|p| p.get(key))
            .and_then(|p| p.get("rating"))
            .and_then(Value::as_u64)
            .map(|v| v as u32)
    };
    let count = |key: &str| {
        value
            .get("count")
            .and_then(|c| c.get(key))
            .and_then(Value::as_u64)
    };
    let millis = |key: &str| value.get(key).and_then(Value::as_i64).map(|ms| ms / 1000);
    LichessProfile {
        username: value
            .get("username")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        title: value
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_string),
        url: value
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        country: value
            .get("profile")
            .and_then(|p| p.get("flag"))
            .and_then(Value::as_str)
            .map(str::to_string),
        joined: millis("createdAt"),
        last_online: millis("seenAt"),
        online: value
            .get("online")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        verified: value
            .get("verified")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        bullet: rating("bullet"),
        blitz: rating("blitz"),
        rapid: rating("rapid"),
        classical: rating("classical"),
        correspondence: rating("correspondence"),
        games: count("all"),
        wins: count("win"),
        losses: count("loss"),
        draws: count("draw"),
    }
}

/// Map one line of the NDJSON game export.
pub fn parse_game(value: &Value) -> Option<LichessGame> {
    let pgn = value.get("pgn").and_then(Value::as_str)?;
    let player = |side: &str| value.get("players").and_then(|p| p.get(side));
    let name = |side: &str, fallback: &str| {
        player(side)
            .and_then(|p| p.get("user"))
            .and_then(|u| u.get("name"))
            .and_then(Value::as_str)
            .unwrap_or(fallback)
            .to_string()
    };
    let rating = |side: &str| {
        player(side)
            .and_then(|p| p.get("rating"))
            .and_then(Value::as_u64)
            .map(|v| v as u32)
    };
    let id = value.get("id").and_then(Value::as_str).unwrap_or_default();
    Some(LichessGame {
        pgn: pgn.to_string(),
        url: if id.is_empty() {
            String::new()
        } else {
            format!("https://lichess.org/{id}")
        },
        speed: value
            .get("speed")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        white: name("white", "White"),
        black: name("black", "Black"),
        white_rating: rating("white"),
        black_rating: rating("black"),
        played_at: value
            .get("createdAt")
            .and_then(Value::as_i64)
            .map(|ms| ms / 1000),
        winner: value
            .get("winner")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// Parse a whole NDJSON export, skipping lines that are not games.
pub fn parse_games(body: &str) -> Vec<LichessGame> {
    body.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|value| parse_game(&value))
        .collect()
}

fn normalize_username(username: &str) -> Result<String, String> {
    let trimmed = username.trim();
    if trimmed.is_empty() {
        return Err("Enter a Lichess username.".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err("That does not look like a Lichess username.".to_string());
    }
    Ok(trimmed.to_ascii_lowercase())
}

#[derive(Clone, Debug)]
pub enum Request {
    Verify {
        id: u64,
        token: String,
    },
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
    Verified { id: u64, username: String },
    Profile { id: u64, profile: LichessProfile },
    Games { id: u64, games: Vec<LichessGame> },
    Error { id: u64, message: String },
}

pub struct LichessService {
    tx: Sender<Request>,
    rx: Receiver<Response>,
}

impl LichessService {
    pub fn spawn() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<Request>();
        let (res_tx, res_rx) = mpsc::channel::<Response>();
        std::thread::Builder::new()
            .name("cleopatra-lichess".into())
            .spawn(move || {
                let client = match LichessClient::new() {
                    Ok(client) => client,
                    Err(err) => {
                        while let Ok(request) = req_rx.recv() {
                            let id = match &request {
                                Request::Verify { id, .. } => *id,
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
                        Request::Verify { id, token } => match client.account(&token) {
                            Ok(username) => {
                                let _ = res_tx.send(Response::Verified { id, username });
                            }
                            Err(message) => {
                                let _ = res_tx.send(Response::Error { id, message });
                            }
                        },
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
        assert_eq!(normalize_username(" Thibault ").unwrap(), "thibault");
        assert!(normalize_username("a b").is_err());
        assert!(normalize_username("").is_err());
        assert!(normalize_username("a/b").is_err());
    }

    #[test]
    fn reads_a_profile_body() {
        let body = r#"{
            "id": "thibault",
            "username": "thibault",
            "perfs": {
                "bullet": {"games": 7484, "rating": 1807},
                "blitz": {"games": 12015, "rating": 1761},
                "rapid": {"games": 926, "rating": 1838}
            },
            "createdAt": 1290415680000,
            "seenAt": 1796764750794,
            "online": true,
            "verified": true,
            "profile": {"flag": "FR"},
            "url": "https://lichess.org/@/thibault",
            "count": {"all": 21000, "win": 10500, "loss": 9000, "draw": 1500}
        }"#;
        let profile = parse_profile(&serde_json::from_str(body).unwrap());
        assert_eq!(profile.username, "thibault");
        assert_eq!(profile.blitz, Some(1761));
        assert_eq!(profile.rapid, Some(1838));
        assert_eq!(profile.bullet, Some(1807));
        assert_eq!(profile.classical, None);
        assert_eq!(profile.country.as_deref(), Some("FR"));
        assert!(profile.online && profile.verified);
        // Milliseconds become seconds.
        assert_eq!(profile.joined, Some(1290415680));
        assert_eq!(profile.wins, Some(10500));
        assert_eq!(profile.url, "https://lichess.org/@/thibault");
    }

    #[test]
    #[ignore = "hits the live Lichess API"]
    fn live_api_roundtrip() {
        let client = LichessClient::new().unwrap();
        let profile = client.profile("thibault").unwrap();
        assert_eq!(profile.username.to_lowercase(), "thibault");
        assert!(profile.blitz.is_some());
        let games = client.recent_games("thibault", 3).unwrap();
        assert!(!games.is_empty(), "no games returned");
        for game in &games {
            assert!(game.url.starts_with("https://lichess.org/"));
            let parsed = crate::game::Game::from_pgn(&game.pgn, crate::game::GameSource::Imported)
                .expect("imported PGN should parse");
            assert!(!parsed.moves.is_empty());
        }
    }

    #[test]
    fn reads_ndjson_games_and_skips_noise() {
        let body = concat!(
            r#"{"id":"wq96HKNF","speed":"blitz","createdAt":1796508915418,"status":"outoftime","#,
            r#""players":{"white":{"user":{"name":"Now_u5"},"rating":1729},"#,
            r#""black":{"user":{"name":"thibault"},"rating":1755}},"winner":"black","#,
            r#""pgn":"[White \"Now_u5\"]\n[Black \"thibault\"]\n\n1. e4 c5 *"}"#,
            "\n",
            r#"{"id":"abc","speed":"rapid","players":{"white":{"rating":1500},"#,
            r#""black":{"user":{"name":"thibault"}}},"pgn":"[White \"?\"]\n[Black \"thibault\"]\n\n1. d4 *"}"#,
            "\n\ntrailing junk\n"
        );
        let games = parse_games(body);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].url, "https://lichess.org/wq96HKNF");
        assert_eq!(games[0].white, "Now_u5");
        assert_eq!(games[0].black_rating, Some(1755));
        assert_eq!(games[0].winner.as_deref(), Some("black"));
        assert_eq!(games[0].played_at, Some(1796508915));
        assert!(games[0].pgn.contains("1. e4 c5"));
        // A missing username still yields a playable record.
        assert_eq!(games[1].white, "White");
        assert_eq!(games[1].white_rating, Some(1500));
        assert_eq!(games[1].winner, None);
    }
}
