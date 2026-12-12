//! A small, self-hostable WebSocket server for Cleopatra Chess.
//!
//! Rooms are ephemeral; accounts and ratings persist in a local SQLite
//! database. The server validates every move with `chess-core`, owns the
//! clocks and is the only source of truth for results.

pub mod accounts;

use accounts::{elo_delta, Account, Accounts, AuthError};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use chess_core::{Color, GameResult, Position};
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, Mutex};
use tracing_subscriber::EnvFilter;

pub type Rooms = Arc<Mutex<HashMap<String, Room>>>;
type Outbox = mpsc::UnboundedSender<String>;

#[derive(Clone)]
struct Player {
    name: String,
    /// Set for signed-in players; guests have no account and no rating.
    account_id: Option<i64>,
    rating: u32,
    outbox: Outbox,
}

pub struct Room {
    code: String,
    white: Option<Player>,
    black: Option<Player>,
    position: Position,
    /// Hashes of positions *before* the current one, for threefold repetition.
    history: Vec<u64>,
    started: bool,
    ply: u64,
    minutes: u32,
    increment: u32,
    white_ms: i64,
    black_ms: i64,
    turn_started: Instant,
    result: Option<GameResult>,
    reason: Option<String>,
    /// Ratings after a rated game, and how far each side moved.
    white_after: Option<u32>,
    black_after: Option<u32>,
    white_delta: Option<i64>,
    black_delta: Option<i64>,
}

impl Room {
    fn new(code: String, minutes: u32, increment: u32) -> Self {
        let clock = i64::from(minutes) * 60_000;
        Self {
            code,
            white: None,
            black: None,
            position: Position::startpos(),
            history: Vec::new(),
            started: false,
            ply: 0,
            minutes,
            increment,
            white_ms: clock,
            black_ms: clock,
            turn_started: Instant::now(),
            result: None,
            reason: None,
            white_after: None,
            black_after: None,
            white_delta: None,
            black_delta: None,
        }
    }

    fn clock(&self, side: Color) -> i64 {
        match side {
            Color::White => self.white_ms,
            Color::Black => self.black_ms,
        }
    }

    fn set_clock(&mut self, side: Color, value: i64) {
        match side {
            Color::White => self.white_ms = value.max(0),
            Color::Black => self.black_ms = value.max(0),
        }
    }

    fn player(&self, side: Color) -> Option<&Player> {
        match side {
            Color::White => self.white.as_ref(),
            Color::Black => self.black.as_ref(),
        }
    }

    fn set_player(&mut self, side: Color, player: Option<Player>) {
        match side {
            Color::White => self.white = player,
            Color::Black => self.black = player,
        }
    }

    fn broadcast(&self, text: &str) {
        for player in [self.white.as_ref(), self.black.as_ref()]
            .into_iter()
            .flatten()
        {
            let _ = player.outbox.send(text.to_string());
        }
    }

    fn set_game_over(&mut self, result: GameResult, reason: &str) {
        self.result = Some(result);
        self.reason = Some(reason.to_string());
    }

    fn game_over_json(&self) -> String {
        json!({
            "type": "game_over",
            "result": self.result.map(|r| r.as_pgn()).unwrap_or("*"),
            "reason": self.reason.clone().unwrap_or_else(|| "unknown".to_string()),
            "white_ms": self.white_ms,
            "black_ms": self.black_ms,
            "white_rating": self.white_after,
            "black_rating": self.black_after,
            "white_delta": self.white_delta,
            "black_delta": self.black_delta,
        })
        .to_string()
    }

    fn start_json(&self, side: Color) -> String {
        let opponent = side.opposite();
        let white_rating = self
            .white
            .as_ref()
            .and_then(|p| p.account_id.map(|_| p.rating));
        let black_rating = self
            .black
            .as_ref()
            .and_then(|p| p.account_id.map(|_| p.rating));
        json!({
            "type": "start",
            "room": self.code,
            "color": color_name(side),
            "opponent": self.player(opponent).map(|p| p.name.clone()).unwrap_or_default(),
            "white": self.white.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "White".to_string()),
            "black": self.black.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "Black".to_string()),
            "minutes": self.minutes,
            "increment": self.increment,
            "white_ms": self.white_ms,
            "black_ms": self.black_ms,
            "white_rating": white_rating,
            "black_rating": black_rating,
            "rated": matches!((white_rating, black_rating), (Some(_), Some(_)))
                && self.white.as_ref().and_then(|p| p.account_id)
                    != self.black.as_ref().and_then(|p| p.account_id),
            "fen": self.position.to_fen(),
        })
        .to_string()
    }
}

/// Shared server state: live rooms plus the persistent account database.
#[derive(Clone)]
pub struct ServerState {
    pub rooms: Rooms,
    pub accounts: Arc<Accounts>,
}

fn color_name(color: Color) -> &'static str {
    match color {
        Color::White => "white",
        Color::Black => "black",
    }
}

fn parse_color(text: Option<&str>) -> Option<Color> {
    match text {
        Some("white") | Some("White") => Some(Color::White),
        Some("black") | Some("Black") => Some(Color::Black),
        _ => None,
    }
}

fn result_for(winner: Color) -> GameResult {
    match winner {
        Color::White => GameResult::White,
        Color::Black => GameResult::Black,
    }
}

fn clean_name(value: &Value) -> Option<String> {
    let name: String = value
        .get("name")?
        .as_str()?
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(24)
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn room_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

fn send_error(outbox: &Outbox, message: &str) {
    let _ = outbox.send(
        json!({
            "type": "error",
            "message": message,
        })
        .to_string(),
    );
}

fn send_auth_error(outbox: &Outbox, error: AuthError) {
    let _ = outbox.send(
        json!({
            "type": "auth_failed",
            "message": error.message(),
        })
        .to_string(),
    );
}

/// Build the HTTP router. Exposed so tests (and embedders) can serve it on
/// their own listener without starting the default one.
///
/// Account data is kept in memory; use [`app_with_accounts`] with
/// [`Accounts::open`] to persist it.
pub fn app(rooms: Rooms) -> Router {
    let accounts = Arc::new(Accounts::in_memory().expect("open in-memory account database"));
    app_with_accounts(rooms, accounts)
}

/// Build the HTTP router with a specific account database.
pub fn app_with_accounts(rooms: Rooms, accounts: Arc<Accounts>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/health", get(health))
        .route("/ws", get(ws_handler))
        .with_state(ServerState { rooms, accounts })
}

/// Start the server on `CLEOPATRA_ADDR` (default `127.0.0.1:8080`) with the
/// account database at `CLEOPATRA_DB` (default `cleopatra-server.db`).
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let rooms: Rooms = Arc::new(Mutex::new(HashMap::new()));
    let database =
        std::env::var("CLEOPATRA_DB").unwrap_or_else(|_| "cleopatra-server.db".to_string());
    let accounts = Arc::new(Accounts::open(&database)?);
    let address = std::env::var("CLEOPATRA_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let listener = tokio::net::TcpListener::bind(&address).await?;
    tracing::info!(
        "Cleopatra server listening on {address} (WebSocket: /ws, health: /health, accounts: {database})"
    );
    axum::serve(listener, app_with_accounts(rooms, accounts)).await?;
    Ok(())
}

async fn index() -> &'static str {
    "Cleopatra Chess server\n\
     \n\
     Health:  GET /health\n\
     Socket:  GET /ws  (WebSocket, JSON messages)\n\
     \n\
     Rooms are ephemeral and anonymous play is welcome. Register or log in\n\
     over the socket to keep a rating; results are stored in SQLite.\n"
}

async fn health(State(state): State<ServerState>) -> impl IntoResponse {
    let count = state.rooms.lock().await.len();
    Json(json!({
        "status": "ok",
        "rooms": count,
        "protocol": 1,
        "accounts": true,
    }))
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<ServerState>) -> impl IntoResponse {
    ws.max_message_size(16 * 1024)
        .max_frame_size(16 * 1024)
        .on_upgrade(move |socket| client(socket, state))
}

/// Everything one socket knows about itself.
struct Client {
    outbox: Outbox,
    /// Signed-in account, if any. Guests play anonymously.
    auth: Option<Account>,
    token: Option<String>,
    room: Option<String>,
    color: Option<Color>,
}

impl Client {
    fn display_name(&self, value: &Value) -> Option<String> {
        match &self.auth {
            Some(account) => Some(account.name.clone()),
            None => clean_name(value),
        }
    }

    fn player(&self, name: String) -> Player {
        Player {
            name,
            account_id: self.auth.as_ref().map(|a| a.id),
            rating: self.auth.as_ref().map(|a| a.rating).unwrap_or_default(),
            outbox: self.outbox.clone(),
        }
    }
}

async fn client(socket: WebSocket, state: ServerState) {
    let (mut sender, mut receiver) = socket.split();
    let (outbox, mut outgoing) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(text) = outgoing.recv().await {
            if sender.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });

    let mut client = Client {
        outbox,
        auth: None,
        token: None,
        room: None,
        color: None,
    };
    while let Some(Ok(message)) = receiver.next().await {
        match message {
            Message::Text(text) => {
                handle_text(&state, &mut client, text.as_str()).await;
            }
            Message::Close(_) => break,
            Message::Binary(_) | Message::Ping(_) | Message::Pong(_) => {}
        }
    }

    if let Some(code) = client.room.take() {
        leave_room(&state, &code, client.color).await;
    }
    drop(client.outbox);
    writer.abort();
}

async fn handle_text(state: &ServerState, client: &mut Client, text: &str) {
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => {
            send_error(&client.outbox, "Messages must be JSON objects.");
            return;
        }
    };
    let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
    let outbox_handle = client.outbox.clone();
    let outbox = &outbox_handle;
    match kind {
        "register" | "login" => {
            let name = value.get("name").and_then(Value::as_str).unwrap_or("");
            let password = value.get("password").and_then(Value::as_str).unwrap_or("");
            let outcome = if kind == "register" {
                state.accounts.register(name, password)
            } else {
                state.accounts.login(name, password)
            };
            let account = match outcome {
                Ok(account) => account,
                Err(error) => {
                    send_auth_error(outbox, error);
                    return;
                }
            };
            let token = match state.accounts.issue_token(account.id) {
                Ok(token) => token,
                Err(error) => {
                    send_auth_error(outbox, error);
                    return;
                }
            };
            if let Some(code) = client.room.take() {
                leave_room(state, &code, client.color).await;
                client.color = None;
            }
            client.auth = Some(account.clone());
            client.token = Some(token.clone());
            let _ = outbox.send(
                json!({
                    "type": "auth",
                    "name": account.name,
                    "rating": account.rating,
                    "token": token,
                })
                .to_string(),
            );
        }
        "auth" => {
            let token = value
                .get("token")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if token.is_empty() {
                send_error(outbox, "Missing session token.");
                return;
            }
            match state.accounts.account_for_token(&token) {
                Ok(Some(account)) => {
                    client.auth = Some(account.clone());
                    client.token = Some(token.clone());
                    let _ = outbox.send(
                        json!({
                            "type": "auth",
                            "name": account.name,
                            "rating": account.rating,
                            "token": token,
                        })
                        .to_string(),
                    );
                }
                Ok(None) => {
                    client.auth = None;
                    client.token = None;
                    let _ = outbox.send(
                        json!({
                            "type": "auth_failed",
                            "message": "Your session expired. Sign in again.",
                        })
                        .to_string(),
                    );
                }
                Err(error) => send_auth_error(outbox, error),
            }
        }
        "logout" => {
            if let Some(token) = client.token.take() {
                let _ = state.accounts.revoke_token(&token);
            }
            client.auth = None;
            let _ = outbox.send(json!({"type": "signed_out"}).to_string());
        }
        "create" => {
            let Some(name) = client.display_name(&value) else {
                send_error(outbox, "Choose a non-empty display name.");
                return;
            };
            if let Some(code) = client.room.take() {
                leave_room(state, &code, client.color).await;
            }
            client.color = None;
            let side =
                parse_color(value.get("color").and_then(Value::as_str)).unwrap_or(Color::White);
            let minutes = value
                .get("minutes")
                .and_then(Value::as_u64)
                .unwrap_or(10)
                .clamp(1, 60) as u32;
            let increment = value
                .get("increment")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .clamp(0, 60) as u32;

            let code = {
                let map = state.rooms.lock().await;
                let mut code = room_code();
                while map.contains_key(&code) {
                    code = room_code();
                }
                code
            };
            let mut new_room = Room::new(code.clone(), minutes, increment);
            new_room.set_player(side, Some(client.player(name)));
            state.rooms.lock().await.insert(code.clone(), new_room);
            client.room = Some(code.clone());
            client.color = Some(side);
            let _ = outbox.send(
                json!({
                    "type": "waiting",
                    "room": code,
                    "color": color_name(side),
                    "minutes": minutes,
                    "increment": increment,
                })
                .to_string(),
            );
        }
        "join" => {
            let Some(name) = client.display_name(&value) else {
                send_error(outbox, "Choose a non-empty display name.");
                return;
            };
            let requested = value
                .get("room")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_uppercase();
            if requested.is_empty() {
                send_error(outbox, "Enter a room code.");
                return;
            }
            if let Some(code) = client.room.take() {
                leave_room(state, &code, client.color).await;
            }
            client.color = None;

            let mut map = state.rooms.lock().await;
            let Some(target) = map.get(&requested) else {
                send_error(outbox, "That room does not exist.");
                return;
            };
            if target.result.is_some() {
                send_error(outbox, "That game is already over.");
                return;
            }
            if target.white.is_some() && target.black.is_some() {
                send_error(outbox, "That room is full.");
                return;
            }
            let side = if target.white.is_none() {
                Color::White
            } else {
                Color::Black
            };
            let player = client.player(name);
            let Some(target) = map.get_mut(&requested) else {
                return;
            };
            target.set_player(side, Some(player));
            target.started = true;
            target.turn_started = Instant::now();
            target.white_ms = i64::from(target.minutes) * 60_000;
            target.black_ms = i64::from(target.minutes) * 60_000;
            target.ply = 0;
            target.history.clear();
            target.position = Position::startpos();
            for side in [Color::White, Color::Black] {
                if let Some(player) = target.player(side) {
                    let _ = player.outbox.send(target.start_json(side));
                }
            }
            let code = requested.clone();
            drop(map);
            client.room = Some(requested);
            client.color = Some(side);
            spawn_timeout(state.clone(), code, 0).await;
        }
        "move" => {
            let Some(code) = client.room.clone() else {
                send_error(outbox, "Join or create a room first.");
                return;
            };
            let Some(side) = client.color else {
                send_error(outbox, "Join or create a room first.");
                return;
            };
            let uci = value
                .get("uci")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let mut timeout = None;
            {
                let mut map = state.rooms.lock().await;
                let Some(room) = map.get_mut(&code) else {
                    send_error(outbox, "That room no longer exists.");
                    return;
                };
                if !room.started {
                    send_error(outbox, "The game has not started yet.");
                    return;
                }
                if room.result.is_some() {
                    send_error(outbox, "The game is already over.");
                    return;
                }
                if room.position.side_to_move() != side {
                    send_error(outbox, "It is not your turn.");
                    return;
                }
                let mv = match room.position.parse_uci(&uci) {
                    Ok(mv) => mv,
                    Err(_) => {
                        send_error(outbox, "That move is not legal in the current position.");
                        return;
                    }
                };
                let elapsed = room.turn_started.elapsed().as_millis() as i64;
                let remaining = room.clock(side) - elapsed;
                if remaining <= 0 {
                    room.set_clock(side, 0);
                    let winner = side.opposite();
                    room.set_game_over(result_for(winner), "timeout");
                    settle(state, room);
                    room.broadcast(&room.game_over_json());
                    return;
                }
                room.set_clock(side, remaining + i64::from(room.increment) * 1000);
                let san = room.position.san(mv);
                let previous_hash = room.position.hash();
                room.position.make_move(mv);
                room.history.push(previous_hash);
                room.ply += 1;
                room.turn_started = Instant::now();
                let turn = room.position.side_to_move();
                let message = json!({
                    "type": "move",
                    "uci": uci,
                    "san": san,
                    "fen": room.position.to_fen(),
                    "turn": color_name(turn),
                    "ply": room.ply,
                    "white_ms": room.white_ms,
                    "black_ms": room.black_ms,
                })
                .to_string();
                room.broadcast(&message);
                if let Some(outcome) = room.position.outcome_with_history(&room.history) {
                    let reason = reason_name(outcome.reason);
                    room.set_game_over(outcome.result, reason);
                    settle(state, room);
                    room.broadcast(&room.game_over_json());
                } else {
                    timeout = Some((room.ply, code.clone()));
                }
            }
            if let Some((ply, code)) = timeout {
                spawn_timeout(state.clone(), code, ply).await;
            }
        }
        "resign" => {
            let Some(code) = client.room.clone() else {
                send_error(outbox, "Join or create a room first.");
                return;
            };
            let Some(side) = client.color else {
                send_error(outbox, "Join or create a room first.");
                return;
            };
            let mut map = state.rooms.lock().await;
            let Some(room) = map.get_mut(&code) else {
                return;
            };
            if room.result.is_some() {
                return;
            }
            let winner = side.opposite();
            room.set_game_over(result_for(winner), "resignation");
            settle(state, room);
            room.broadcast(&room.game_over_json());
        }
        "leave" => {
            if let Some(code) = client.room.take() {
                leave_room(state, &code, client.color).await;
                client.color = None;
            }
        }
        "ping" => {
            let _ = outbox.send(json!({"type": "pong"}).to_string());
        }
        _ => {
            send_error(outbox, "Unknown message type.");
        }
    }
}

/// Score both sides against their pre-game ratings and store the result.
/// Guests, games that never started and self-play are left unrated.
fn settle(state: &ServerState, room: &mut Room) {
    if !room.started || room.ply == 0 || room.white_after.is_some() {
        return;
    }
    let Some(result) = room.result else {
        return;
    };
    let (Some(white), Some(black)) = (room.white.as_ref(), room.black.as_ref()) else {
        return;
    };
    let (Some(white_id), Some(black_id)) = (white.account_id, black.account_id) else {
        return;
    };
    if white_id == black_id {
        return;
    }
    let (white_score, black_score) = match result {
        GameResult::White => (1.0, 0.0),
        GameResult::Black => (0.0, 1.0),
        GameResult::Draw => (0.5, 0.5),
    };
    let white_delta = elo_delta(white.rating, black.rating, white_score);
    let black_delta = elo_delta(black.rating, white.rating, black_score);
    let white_after = rating_after(white.rating, white_delta);
    let black_after = rating_after(black.rating, black_delta);
    let _ = state.accounts.set_rating(white_id, white_after);
    let _ = state.accounts.set_rating(black_id, black_after);
    room.white_after = Some(white_after);
    room.black_after = Some(black_after);
    room.white_delta = Some(white_delta);
    room.black_delta = Some(black_delta);
}

fn rating_after(rating: u32, delta: i64) -> u32 {
    (i64::from(rating) + delta).clamp(100, 4000) as u32
}

async fn leave_room(state: &ServerState, code: &str, color: Option<Color>) {
    let mut map = state.rooms.lock().await;
    let remove = {
        let Some(room) = map.get_mut(code) else {
            return;
        };
        if room.result.is_none() && (room.white.is_some() || room.black.is_some()) {
            let winner = color.map(|c| c.opposite()).unwrap_or(Color::White);
            room.set_game_over(result_for(winner), "abandoned");
            // Rate before the leaver's seat is cleared.
            settle(state, room);
            room.broadcast(&room.game_over_json());
        }
        if let Some(side) = color {
            room.set_player(side, None);
        }
        if room.white.is_some() || room.black.is_some() {
            room.broadcast(&json!({"type": "opponent_left"}).to_string());
        }
        room.white.is_none() && room.black.is_none()
    };
    if remove {
        map.remove(code);
    }
}

async fn spawn_timeout(state: ServerState, code: String, ply: u64) {
    let sleep_ms = {
        let map = state.rooms.lock().await;
        let Some(room) = map.get(&code) else {
            return;
        };
        if room.result.is_some() || room.ply != ply || !room.started {
            return;
        }
        let side = room.position.side_to_move();
        room.clock(side).max(1) as u64
    };
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
        let mut map = state.rooms.lock().await;
        let Some(room) = map.get_mut(&code) else {
            return;
        };
        if room.result.is_some() || room.ply != ply || !room.started {
            return;
        }
        let side = room.position.side_to_move();
        let elapsed = room.turn_started.elapsed().as_millis() as i64;
        if room.clock(side) > elapsed {
            return;
        }
        room.set_clock(side, 0);
        let winner = side.opposite();
        room.set_game_over(result_for(winner), "timeout");
        settle(&state, room);
        room.broadcast(&room.game_over_json());
    });
}

fn reason_name(reason: chess_core::EndReason) -> &'static str {
    use chess_core::EndReason::*;
    match reason {
        Checkmate => "checkmate",
        Stalemate => "stalemate",
        FiftyMoveRule => "fifty-move rule",
        ThreefoldRepetition => "threefold repetition",
        InsufficientMaterial => "insufficient material",
        Timeout => "timeout",
        Resignation => "resignation",
        Agreement => "agreement",
        Abandoned => "abandoned",
        Unknown => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guest(name: &str) -> Player {
        Player {
            name: name.into(),
            account_id: None,
            rating: 0,
            outbox: mpsc::unbounded_channel().0,
        }
    }

    #[test]
    fn room_codes_are_six_unambiguous_characters() {
        for _ in 0..200 {
            let code = room_code();
            assert_eq!(code.len(), 6);
            assert!(code
                .chars()
                .all(|c| "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(c)));
        }
    }

    #[test]
    fn names_are_trimmed_and_bounded() {
        let value = json!({"name": "  Nefertiti  "});
        assert_eq!(clean_name(&value).as_deref(), Some("Nefertiti"));
        let long = json!({"name": "x".repeat(100)});
        assert_eq!(clean_name(&long).unwrap().chars().count(), 24);
        let empty = json!({"name": "   "});
        assert!(clean_name(&empty).is_none());
    }

    #[test]
    fn game_over_message_uses_pgn_result() {
        let mut room = Room::new("ABC123".into(), 10, 0);
        room.set_game_over(GameResult::White, "checkmate");
        let value: Value = serde_json::from_str(&room.game_over_json()).unwrap();
        assert_eq!(value["result"], "1-0");
        assert_eq!(value["reason"], "checkmate");
    }

    #[test]
    fn start_message_reports_each_side_clock() {
        let mut room = Room::new("ABC123".into(), 5, 3);
        room.white = Some(guest("Alice"));
        room.black = Some(guest("Bob"));
        let for_white: Value = serde_json::from_str(&room.start_json(Color::White)).unwrap();
        assert_eq!(for_white["color"], "white");
        assert_eq!(for_white["opponent"], "Bob");
        assert_eq!(for_white["white_ms"], 300_000);
        assert_eq!(for_white["increment"], 3);
        assert_eq!(for_white["rated"], false);
    }

    #[test]
    fn rated_games_update_both_accounts() {
        let state = ServerState {
            rooms: Arc::new(Mutex::new(HashMap::new())),
            accounts: Arc::new(Accounts::in_memory().unwrap()),
        };
        let white = state.accounts.register("Alice", "hunter22").unwrap();
        let black = state.accounts.register("Bob", "hunter22").unwrap();
        let mut room = Room::new("ABC123".into(), 5, 0);
        room.white = Some(Player {
            name: white.name.clone(),
            account_id: Some(white.id),
            rating: white.rating,
            outbox: mpsc::unbounded_channel().0,
        });
        room.black = Some(Player {
            name: black.name.clone(),
            account_id: Some(black.id),
            rating: black.rating,
            outbox: mpsc::unbounded_channel().0,
        });
        room.started = true;
        room.ply = 1;
        room.set_game_over(GameResult::White, "checkmate");
        settle(&state, &mut room);
        assert!(room.white_after.unwrap() > white.rating);
        assert!(room.black_after.unwrap() < black.rating);
        assert_eq!(
            state.accounts.login("Alice", "hunter22").unwrap().rating,
            room.white_after.unwrap()
        );
        // A second settle must not double-count.
        let first = room.white_after;
        settle(&state, &mut room);
        assert_eq!(room.white_after, first);
    }
}
