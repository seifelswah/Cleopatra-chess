//! Online play against the optional self-hosted WebSocket server.
//!
//! The server is authoritative: it validates every move, owns the clocks and
//! broadcasts the resulting FEN. The client never invents a result. There is
//! no central server and no hidden connection; the URL comes from Settings.

use chess_core::{Color, GameResult, Move, Square};
use egui::{Align, Layout, RichText, Sense, Vec2};
use ewebsock::{Options, WsEvent, WsMessage, WsReceiver, WsSender};
use serde_json::{json, Value};

use crate::app::ChessApp;
use crate::board::{self, BoardView};
use crate::game::GameSource;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineStatus {
    Lobby,
    Connecting,
    Waiting,
    Playing,
    Finished,
    Closed,
}

struct Connection {
    sender: WsSender,
    receiver: WsReceiver,
}

impl Connection {
    fn send(&mut self, value: &Value) {
        let _ = self.sender.send(WsMessage::Text(value.to_string()));
    }
}

enum Pending {
    Create {
        name: String,
        color: Color,
        minutes: u32,
        increment: u32,
    },
    Join {
        name: String,
        room: String,
    },
    Register {
        name: String,
        password: String,
    },
    Login {
        name: String,
        password: String,
    },
}

pub enum OnlineEffect {
    Opened,
    Account,
    Waiting,
    Started,
    Move,
    GameOver,
    OpponentLeft,
    Error(String),
    Closed,
}

pub struct OnlineState {
    pub server: String,
    pub name: String,
    /// Session token for the server, replayed after reconnecting.
    pub token: String,
    pub account: Option<String>,
    pub rating: Option<u32>,
    pub auth_name: String,
    pub auth_password: String,
    pub auth_busy: bool,
    pub auth_error: Option<String>,
    pub join_code: String,
    pub create_color: Color,
    pub minutes: u32,
    pub increment: u32,
    pub status: OnlineStatus,
    pub room: Option<String>,
    pub color: Option<Color>,
    pub white: String,
    pub black: String,
    pub opponent: Option<String>,
    pub game: crate::game::Game,
    pub selected: Option<Square>,
    pub flipped: bool,
    pub message: String,
    pub error: Option<String>,
    pub white_ms: u64,
    pub black_ms: u64,
    clock_stamp: std::time::Instant,
    pub awaiting: bool,
    pub result: Option<GameResult>,
    pub reason: String,
    pub saved: bool,
    connection: Option<Connection>,
    pending: Option<Pending>,
}

impl OnlineState {
    pub fn new(settings: &crate::storage::Settings) -> Self {
        Self {
            server: settings.online_server.clone(),
            name: settings.username.clone(),
            token: settings.online_token.clone(),
            account: (!settings.online_account.is_empty()).then(|| settings.online_account.clone()),
            rating: (settings.online_rating > 0).then_some(settings.online_rating),
            auth_name: if settings.online_account.is_empty() {
                settings.username.clone()
            } else {
                settings.online_account.clone()
            },
            auth_password: String::new(),
            auth_busy: false,
            auth_error: None,
            join_code: String::new(),
            create_color: Color::White,
            minutes: 10,
            increment: 0,
            status: OnlineStatus::Lobby,
            room: None,
            color: None,
            white: "White".to_string(),
            black: "Black".to_string(),
            opponent: None,
            game: crate::game::Game::new_standard("White", "Black", GameSource::Online),
            selected: None,
            flipped: false,
            message: String::new(),
            error: None,
            white_ms: 0,
            black_ms: 0,
            clock_stamp: std::time::Instant::now(),
            awaiting: false,
            result: None,
            reason: String::new(),
            saved: false,
            connection: None,
            pending: None,
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            self.status,
            OnlineStatus::Connecting | OnlineStatus::Waiting | OnlineStatus::Playing
        )
    }

    pub fn can_move(&self) -> bool {
        self.status == OnlineStatus::Playing
            && !self.awaiting
            && self.color == Some(self.game.position().side_to_move())
            && self.game.outcome().is_none()
    }

    pub fn create_room(&mut self) {
        let server = self.server.trim().to_string();
        let name = self.name.trim().to_string();
        if self.account.is_none() && name.is_empty() {
            self.error = Some("Choose a display name first.".to_string());
            return;
        }
        if !(server.starts_with("ws://") || server.starts_with("wss://")) {
            self.error = Some("The server address must start with ws:// or wss://.".to_string());
            return;
        }
        self.connect(
            &server,
            Pending::Create {
                name,
                color: self.create_color,
                minutes: self.minutes,
                increment: self.increment,
            },
        );
    }

    pub fn join_room(&mut self) {
        let server = self.server.trim().to_string();
        let name = self.name.trim().to_string();
        let room = self.join_code.trim().to_uppercase();
        if self.account.is_none() && name.is_empty() {
            self.error = Some("Choose a display name first.".to_string());
            return;
        }
        if room.is_empty() {
            self.error = Some("Enter the room code from your opponent.".to_string());
            return;
        }
        if !(server.starts_with("ws://") || server.starts_with("wss://")) {
            self.error = Some("The server address must start with ws:// or wss://.".to_string());
            return;
        }
        self.connect(&server, Pending::Join { name, room });
    }

    /// Create an account on the server and sign in with it.
    pub fn register(&mut self) {
        self.authenticate(true);
    }

    /// Sign in to an existing server account.
    pub fn login(&mut self) {
        self.authenticate(false);
    }

    fn authenticate(&mut self, register: bool) {
        let server = self.server.trim().to_string();
        let name = self.auth_name.trim().to_string();
        let password = self.auth_password.clone();
        if name.is_empty() || password.is_empty() {
            self.auth_error = Some("Enter a username and password.".to_string());
            return;
        }
        if !(server.starts_with("ws://") || server.starts_with("wss://")) {
            self.auth_error =
                Some("The server address must start with ws:// or wss://.".to_string());
            return;
        }
        self.auth_error = None;
        self.auth_busy = true;
        let pending = if register {
            Pending::Register { name, password }
        } else {
            Pending::Login { name, password }
        };
        self.connect(&server, pending);
    }

    /// Forget the session token locally and revoke it on the server.
    pub fn sign_out(&mut self) {
        if let Some(connection) = &mut self.connection {
            connection.send(&json!({"type": "logout"}));
        }
        self.account = None;
        self.rating = None;
        self.token.clear();
        self.auth_password.clear();
        self.auth_error = None;
        self.auth_busy = false;
        self.message.clear();
    }

    fn connect(&mut self, server: &str, pending: Pending) {
        self.connection = None;
        self.pending = Some(pending);
        self.status = OnlineStatus::Connecting;
        self.error = None;
        self.message = "Connecting to the server…".to_string();
        match ewebsock::connect(server.to_string(), Options::default()) {
            Ok((sender, receiver)) => {
                self.connection = Some(Connection { sender, receiver });
            }
            Err(err) => {
                self.status = OnlineStatus::Closed;
                self.error = Some(format!("Could not start the connection: {err}"));
                self.pending = None;
            }
        }
    }

    pub fn leave(&mut self) {
        if let Some(connection) = &mut self.connection {
            if self.status == OnlineStatus::Playing || self.status == OnlineStatus::Waiting {
                connection.send(&json!({"type": "leave"}));
            }
        }
        self.connection = None;
        self.pending = None;
        self.reset_lobby();
    }

    fn reset_lobby(&mut self) {
        self.status = OnlineStatus::Lobby;
        self.room = None;
        self.color = None;
        self.opponent = None;
        self.selected = None;
        self.awaiting = false;
        self.result = None;
        self.reason.clear();
        self.white_ms = 0;
        self.black_ms = 0;
        self.message.clear();
        self.game = crate::game::Game::new_standard("White", "Black", GameSource::Online);
        self.flipped = false;
    }

    pub fn send_move(&mut self, mv: Move) {
        let Some(connection) = &mut self.connection else {
            self.error = Some("The connection is closed.".to_string());
            return;
        };
        connection.send(&json!({"type": "move", "uci": mv.to_uci()}));
        self.awaiting = true;
        self.selected = None;
    }

    pub fn resign(&mut self) {
        let Some(connection) = &mut self.connection else {
            return;
        };
        connection.send(&json!({"type": "resign"}));
        self.awaiting = true;
        self.message = "Resignation sent.".to_string();
    }

    /// Drain raw socket events and apply server messages. Returns effects the
    /// shell should react to (sounds, saving, notifications).
    pub fn poll(&mut self) -> Vec<OnlineEffect> {
        let mut events = Vec::new();
        if let Some(connection) = &self.connection {
            while let Some(event) = connection.receiver.try_recv() {
                events.push(event);
            }
        }
        let mut effects = Vec::new();
        for event in events {
            match event {
                WsEvent::Opened => {
                    let pending = self.pending.take();
                    if let Some(connection) = &mut self.connection {
                        // A stored session is replayed first, so create/join on
                        // this socket are already signed in.
                        let signing_in = matches!(
                            pending,
                            Some(Pending::Register { .. }) | Some(Pending::Login { .. })
                        );
                        if !signing_in && !self.token.is_empty() {
                            connection.send(&json!({"type": "auth", "token": self.token}));
                        }
                        match pending {
                            Some(Pending::Create {
                                name,
                                color,
                                minutes,
                                increment,
                            }) => {
                                connection.send(&json!({
                                    "type": "create",
                                    "name": name,
                                    "color": color_name(color),
                                    "minutes": minutes,
                                    "increment": increment,
                                }));
                                self.status = OnlineStatus::Connecting;
                                self.message = "Handshaking with the server…".to_string();
                            }
                            Some(Pending::Join { name, room }) => {
                                connection.send(&json!({
                                    "type": "join",
                                    "name": name,
                                    "room": room,
                                }));
                                self.status = OnlineStatus::Connecting;
                                self.message = "Handshaking with the server…".to_string();
                            }
                            Some(Pending::Register { name, password }) => {
                                connection.send(&json!({
                                    "type": "register",
                                    "name": name,
                                    "password": password,
                                }));
                                self.status = OnlineStatus::Connecting;
                                self.message = "Creating your account…".to_string();
                            }
                            Some(Pending::Login { name, password }) => {
                                connection.send(&json!({
                                    "type": "login",
                                    "name": name,
                                    "password": password,
                                }));
                                self.status = OnlineStatus::Connecting;
                                self.message = "Signing in…".to_string();
                            }
                            None => {}
                        }
                    }
                    effects.push(OnlineEffect::Opened);
                }
                WsEvent::Message(WsMessage::Text(text)) => {
                    if let Ok(value) = serde_json::from_str::<Value>(&text) {
                        if let Some(effect) = self.handle_message(&value) {
                            effects.push(effect);
                        }
                    }
                }
                WsEvent::Message(_) => {}
                WsEvent::Error(err) => {
                    self.error = Some(err.clone());
                    if self.status == OnlineStatus::Connecting {
                        self.status = OnlineStatus::Closed;
                    }
                    effects.push(OnlineEffect::Error(err));
                }
                WsEvent::Closed => {
                    if self.status != OnlineStatus::Finished {
                        self.status = OnlineStatus::Closed;
                        self.message = "The connection closed.".to_string();
                    }
                    effects.push(OnlineEffect::Closed);
                }
            }
        }
        effects
    }

    fn handle_message(&mut self, value: &Value) -> Option<OnlineEffect> {
        let kind = value.get("type").and_then(Value::as_str)?;
        match kind {
            "waiting" => {
                self.room = value
                    .get("room")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                self.color = parse_color(value.get("color").and_then(Value::as_str));
                self.status = OnlineStatus::Waiting;
                self.message = format!(
                    "Room {} is open. Share the code with your opponent.",
                    self.room.as_deref().unwrap_or("?")
                );
                Some(OnlineEffect::Waiting)
            }
            "start" => {
                self.room = value
                    .get("room")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                self.color = parse_color(value.get("color").and_then(Value::as_str));
                self.white = value
                    .get("white")
                    .and_then(Value::as_str)
                    .unwrap_or("White")
                    .to_string();
                self.black = value
                    .get("black")
                    .and_then(Value::as_str)
                    .unwrap_or("Black")
                    .to_string();
                self.opponent = value
                    .get("opponent")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                self.minutes = value
                    .get("minutes")
                    .and_then(Value::as_u64)
                    .unwrap_or(self.minutes as u64) as u32;
                self.increment = value.get("increment").and_then(Value::as_u64).unwrap_or(0) as u32;
                self.white_ms = value
                    .get("white_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or((self.minutes as u64) * 60_000);
                self.black_ms = value
                    .get("black_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or((self.minutes as u64) * 60_000);
                let fen = value
                    .get("fen")
                    .and_then(Value::as_str)
                    .unwrap_or("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
                let mut game = match crate::game::Game::from_fen(fen, GameSource::Online) {
                    Ok(game) => game,
                    Err(err) => {
                        self.error = Some(format!("Server sent an invalid position: {err}"));
                        return Some(OnlineEffect::Error(self.error.clone().unwrap()));
                    }
                };
                game.headers.white = self.white.clone();
                game.headers.black = self.black.clone();
                game.headers.event = "Cleopatra online".to_string();
                self.game = game;
                self.flipped = self.color == Some(Color::Black);
                self.status = OnlineStatus::Playing;
                self.awaiting = false;
                self.result = None;
                self.reason.clear();
                self.saved = false;
                self.selected = None;
                self.clock_stamp = std::time::Instant::now();
                self.message = "Game started. Good luck.".to_string();
                Some(OnlineEffect::Started)
            }
            "move" => {
                let uci = value.get("uci").and_then(Value::as_str).unwrap_or("");
                let fen = value.get("fen").and_then(Value::as_str);
                let mut applied = false;
                if !uci.is_empty() {
                    if let Ok(mv) = self.game.play_uci(uci) {
                        let _ = mv;
                        applied = true;
                    }
                }
                if !applied {
                    if let Some(fen) = fen {
                        if let Ok(game) = crate::game::Game::from_fen(fen, GameSource::Online) {
                            self.game = game;
                            self.game.headers.white = self.white.clone();
                            self.game.headers.black = self.black.clone();
                            applied = true;
                        }
                    }
                }
                if !applied {
                    return Some(OnlineEffect::Error(
                        "The server sent a move that could not be applied.".to_string(),
                    ));
                }
                self.awaiting = false;
                self.selected = None;
                self.white_ms = value
                    .get("white_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(self.white_ms);
                self.black_ms = value
                    .get("black_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(self.black_ms);
                self.clock_stamp = std::time::Instant::now();
                self.message = "Your move.".to_string();
                if let Some(result) = self.game.outcome().map(|o| o.result) {
                    self.finish(result, "the game ended");
                    return Some(OnlineEffect::GameOver);
                }
                Some(OnlineEffect::Move)
            }
            "game_over" => {
                let result = value
                    .get("result")
                    .and_then(Value::as_str)
                    .and_then(GameResult::parse);
                let reason = value
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("the game ended")
                    .to_string();
                if let Some(result) = result {
                    self.finish(result, &reason);
                } else {
                    self.status = OnlineStatus::Finished;
                    self.message = format!("Game over: {reason}");
                }
                Some(OnlineEffect::GameOver)
            }
            "opponent_left" => {
                self.message = "Your opponent left the room.".to_string();
                Some(OnlineEffect::OpponentLeft)
            }
            "error" => {
                let message = value
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("The server reported an error.")
                    .to_string();
                self.awaiting = false;
                self.error = Some(message.clone());
                Some(OnlineEffect::Error(message))
            }
            "auth" => {
                let name = value
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if let Some(token) = value.get("token").and_then(Value::as_str) {
                    self.token = token.to_string();
                }
                self.account = (!name.is_empty()).then(|| name.clone());
                self.rating = value
                    .get("rating")
                    .and_then(Value::as_u64)
                    .map(|rating| rating as u32);
                self.auth_name = name.clone();
                self.auth_password.clear();
                self.auth_busy = false;
                self.auth_error = None;
                self.name = name.clone();
                if self.status == OnlineStatus::Connecting {
                    self.status = OnlineStatus::Lobby;
                }
                self.message = format!("Signed in as {name}.");
                Some(OnlineEffect::Account)
            }
            "auth_failed" => {
                let message = value
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Could not sign in.")
                    .to_string();
                self.auth_busy = false;
                self.auth_error = Some(message);
                self.account = None;
                self.rating = None;
                self.token.clear();
                if self.status == OnlineStatus::Connecting {
                    self.status = OnlineStatus::Lobby;
                }
                Some(OnlineEffect::Account)
            }
            "signed_out" => {
                self.auth_busy = false;
                Some(OnlineEffect::Account)
            }
            "pong" => None,
            _ => None,
        }
    }

    fn finish(&mut self, result: GameResult, reason: &str) {
        self.status = OnlineStatus::Finished;
        self.awaiting = false;
        self.result = Some(result);
        self.reason = reason.to_string();
        self.game.headers.result_override = Some(result);
        let text = match result {
            GameResult::White => "White wins",
            GameResult::Black => "Black wins",
            GameResult::Draw => "Draw",
        };
        self.message = format!("{text} by {reason}.");
    }

    pub fn display_ms(&self, color: Color) -> u64 {
        let base = match color {
            Color::White => self.white_ms,
            Color::Black => self.black_ms,
        };
        if self.status == OnlineStatus::Playing
            && self.game.position().side_to_move() == color
            && self.game.outcome().is_none()
        {
            base.saturating_sub(self.clock_stamp.elapsed().as_millis() as u64)
        } else {
            base
        }
    }
}

impl ChessApp {
    /// Copy the signed-in state into settings so it survives a restart.
    fn persist_online_account(&mut self) {
        self.settings.online_token = self.online.token.clone();
        self.settings.online_account = self.online.account.clone().unwrap_or_default();
        self.settings.online_rating = self.online.rating.unwrap_or(0);
        if let Some(account) = &self.online.account {
            self.settings.username = account.clone();
        }
        self.save_settings();
    }

    pub fn poll_online(&mut self, ctx: &egui::Context) {
        let effects = self.online.poll();
        for effect in effects {
            match effect {
                OnlineEffect::Opened => {}
                OnlineEffect::Account => {
                    self.persist_online_account();
                    if let Some(error) = self.online.auth_error.clone() {
                        self.notify_error(error);
                    } else if let Some(account) = &self.online.account {
                        self.notify(format!("Signed in as {account}."));
                    } else {
                        self.notify("Signed out.");
                    }
                    ctx.request_repaint();
                }
                OnlineEffect::Waiting => {
                    self.notify("Room created.");
                }
                OnlineEffect::Started => {
                    self.play_sound(crate::sound::Sound::GameEnd);
                    self.notify("Online game started.");
                    ctx.request_repaint();
                }
                OnlineEffect::Move => {
                    self.play_sound(if self.online.game.position().is_check() {
                        crate::sound::Sound::Check
                    } else {
                        crate::sound::Sound::Move
                    });
                    ctx.request_repaint();
                }
                OnlineEffect::GameOver => {
                    self.play_sound(crate::sound::Sound::GameEnd);
                    if !self.online.saved && !self.online.game.moves.is_empty() {
                        match self.storage.save_game(
                            &self.online.game,
                            self.online.color,
                            None,
                            None,
                        ) {
                            Ok(_) => {
                                self.online.saved = true;
                                self.refresh_history();
                            }
                            Err(err) => {
                                self.notify_error(format!("Could not save the online game: {err}"))
                            }
                        }
                    }
                    self.notify(self.online.message.clone());
                    ctx.request_repaint();
                }
                OnlineEffect::OpponentLeft => {
                    self.notify_error("Your opponent left the room.");
                    ctx.request_repaint();
                }
                OnlineEffect::Error(message) => {
                    self.notify_error(message);
                    ctx.request_repaint();
                }
                OnlineEffect::Closed => {
                    if self.online.status != OnlineStatus::Finished {
                        self.notify_error("The online connection closed.");
                    }
                    ctx.request_repaint();
                }
            }
        }
        if self.online.is_busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    pub fn online_panel(&mut self, ui: &mut egui::Ui) {
        match self.online.status {
            OnlineStatus::Lobby | OnlineStatus::Closed => self.online_lobby(ui),
            OnlineStatus::Connecting => self.online_connecting(ui),
            OnlineStatus::Waiting => self.online_waiting(ui),
            OnlineStatus::Playing | OnlineStatus::Finished => self.online_game(ui),
        }
    }

    fn online_account_card(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.allocate_ui_with_layout(
                Vec2::new((ui.available_width() - 20.0).max(300.0), 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    crate::theme::card(self.palette).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let account = self.online.account.clone();
                        let rating = self.online.rating;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("ACCOUNT")
                                    .size(10.0)
                                    .strong()
                                    .color(self.palette.text_faint),
                            );
                            match &account {
                                Some(account) => {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("Sign out").clicked() {
                                            self.online.sign_out();
                                            self.persist_online_account();
                                        }
                                        let suffix = rating
                                            .map(|rating| format!(" · {rating}"))
                                            .unwrap_or_default();
                                        ui.label(
                                            RichText::new(format!("{account}{suffix}"))
                                                .size(12.0)
                                                .strong()
                                                .color(self.palette.gold),
                                        );
                                    });
                                }
                                None => {
                                    ui.label(
                                        RichText::new(
                                            "Guests can play without an account. Sign in to keep a rating.",
                                        )
                                        .size(11.0)
                                        .color(self.palette.text_dim),
                                    );
                                }
                            }
                        });
                        if account.is_none() {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Username")
                                        .size(12.0)
                                        .color(self.palette.text_dim),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.online.auth_name)
                                        .desired_width(150.0),
                                );
                                ui.label(
                                    RichText::new("Password")
                                        .size(12.0)
                                        .color(self.palette.text_dim),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.online.auth_password)
                                        .password(true)
                                        .desired_width(130.0),
                                );
                                if self.online.auth_busy {
                                    ui.add(egui::Spinner::new().size(12.0));
                                } else {
                                    if ui.button("Log in").clicked() {
                                        self.online.login();
                                    }
                                    if ui.button("Register").clicked() {
                                        self.online.register();
                                    }
                                }
                            });
                            if let Some(error) = &self.online.auth_error {
                                ui.label(
                                    RichText::new(error)
                                        .size(11.0)
                                        .color(self.palette.danger),
                                );
                            }
                        }
                    });
                },
            );
        });
    }

    fn online_lobby(&mut self, ui: &mut egui::Ui) {
        self.online_account_card(ui);
        ui.add_space(10.0);
        let columns = ((ui.available_width() - 60.0) / 2.0).max(300.0);
        ui.horizontal_top(|ui| {
            ui.add_space(20.0);
            ui.allocate_ui_with_layout(
                Vec2::new(columns, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    crate::theme::card(self.palette).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("CREATE A PRIVATE ROOM")
                                .size(10.0)
                                .strong()
                                .color(self.palette.text_faint),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("You choose the colour and time control. The server owns the clocks.")
                                .size(11.5)
                                .color(self.palette.text_dim),
                        );
                        ui.add_space(6.0);
                        match &self.online.account {
                            Some(account) => {
                                let suffix = self
                                    .online
                                    .rating
                                    .map(|rating| format!(" · {rating}"))
                                    .unwrap_or_default();
                                ui.label(
                                    RichText::new(format!("Playing as {account}{suffix}"))
                                        .size(12.0)
                                        .color(self.palette.text_dim),
                                );
                            }
                            None => {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Name")
                                            .size(12.0)
                                            .color(self.palette.text_dim),
                                    );
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.online.name)
                                            .desired_width(190.0),
                                    );
                                });
                            }
                        }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Play as").size(12.0).color(self.palette.text_dim));
                            ui.selectable_value(&mut self.online.create_color, Color::White, "White");
                            ui.selectable_value(&mut self.online.create_color, Color::Black, "Black");
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Time control")
                                    .size(12.0)
                                    .color(self.palette.text_dim),
                            );
                            egui::ComboBox::from_id_salt("online_time")
                                .selected_text(format!(
                                    "{}+{}",
                                    self.online.minutes, self.online.increment
                                ))
                                .width(110.0)
                                .show_ui(ui, |ui| {
                                    for (minutes, increment) in
                                        [(3u32, 0u32), (5, 0), (10, 0), (15, 10), (30, 0)]
                                    {
                                        if ui
                                            .selectable_label(
                                                self.online.minutes == minutes
                                                    && self.online.increment == increment,
                                                format!("{minutes}+{increment}"),
                                            )
                                            .clicked()
                                        {
                                            self.online.minutes = minutes;
                                            self.online.increment = increment;
                                        }
                                    }
                                });
                        });
                        ui.add_space(6.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Create room").color(self.palette.bg).strong(),
                                )
                                .fill(self.palette.gold),
                            )
                            .clicked()
                        {
                            self.online.create_room();
                        }
                    });
                },
            );
            ui.add_space(12.0);
            ui.allocate_ui_with_layout(
                Vec2::new((ui.available_width() - 8.0).max(300.0), 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    crate::theme::card(self.palette).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("JOIN WITH A CODE")
                                .size(10.0)
                                .strong()
                                .color(self.palette.text_faint),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Your opponent creates the room and sends you six characters.")
                                .size(11.5)
                                .color(self.palette.text_dim),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.online.join_code)
                                    .desired_width(150.0)
                                    .hint_text("ABC123")
                                    .char_limit(8),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Join room")
                                            .color(self.palette.bg)
                                            .strong(),
                                    )
                                    .fill(self.palette.gold),
                                )
                                .clicked()
                            {
                                self.online.join_room();
                            }
                        });
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("SERVER")
                                .size(10.0)
                                .strong()
                                .color(self.palette.text_faint),
                        );
                        ui.label(
                            RichText::new(&self.online.server)
                                .size(11.5)
                                .color(self.palette.text_dim)
                                .monospace(),
                        );
                        ui.label(
                            RichText::new(
                                "No central server. Start cleopatra-server yourself, or change \
                                 the address in Settings.",
                            )
                            .size(10.5)
                            .color(self.palette.text_faint),
                        );
                        if ui.small_button("Open server settings").clicked() {
                            self.navigate(crate::app::Nav::Settings);
                        }
                    });
                    if let Some(error) = &self.online.error {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(error)
                                .size(11.5)
                                .color(self.palette.danger),
                        );
                    }
                },
            );
        });
    }

    fn online_connecting(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            crate::theme::card(self.palette).show(ui, |ui| {
                ui.set_width(520.0);
                ui.label(
                    RichText::new("Connecting")
                        .size(18.0)
                        .strong()
                        .color(self.palette.text),
                );
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    ui.label(
                        RichText::new(&self.online.message)
                            .size(12.0)
                            .color(self.palette.text_dim),
                    );
                });
                if let Some(error) = &self.online.error {
                    ui.label(RichText::new(error).size(11.5).color(self.palette.danger));
                }
                ui.add_space(6.0);
                if ui.button("Cancel").clicked() {
                    self.online.leave();
                }
            });
        });
    }

    fn online_waiting(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            crate::theme::card(self.palette).show(ui, |ui| {
                ui.set_width(560.0);
                ui.label(
                    RichText::new("ROOM CODE")
                        .size(10.0)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(self.online.room.clone().unwrap_or_else(|| "??????".into()))
                        .size(44.0)
                        .monospace()
                        .color(self.palette.gold),
                );
                if ui.button("Copy code").clicked() {
                    if let Some(room) = &self.online.room {
                        ui.ctx().copy_text(room.clone());
                        self.notify("Room code copied.");
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    ui.label(
                        RichText::new("Waiting for an opponent to join…")
                            .size(12.5)
                            .color(self.palette.text_dim),
                    );
                });
                ui.add_space(6.0);
                if ui.button("Cancel room").clicked() {
                    self.online.leave();
                }
            });
        });
    }

    fn online_game(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_width();
        if avail < 760.0 {
            let w = avail.min(560.0);
            ui.vertical(|ui| {
                ui.set_width(w);
                self.online_board(ui);
            });
            ui.add_space(12.0);
            self.online_side(ui);
        } else {
            let side_w = 340.0;
            let board_width = (avail - side_w - 14.0).clamp(260.0, 700.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(board_width);
                    self.online_board(ui);
                });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.set_width(side_w);
                    self.online_side(ui);
                });
            });
        }
    }

    fn online_board(&mut self, ui: &mut egui::Ui) {
        let position = self.online.game.position().clone();
        let legal_all = position.legal_moves();
        let can_move = self.online.can_move();
        let view = BoardView {
            position: &position,
            flipped: self.online.flipped,
            selected: self.online.selected,
            legal: &legal_all,
            last_move: self.online.game.last_move(),
            piece_set: self.settings.piece_set,
            palette: self.palette,
            show_coordinates: self.settings.show_coordinates,
            highlight_legal: self.settings.highlight_legal,
            show_last_move: self.settings.show_last_move,
            show_check: true,
            arrow: None,
            interactive: can_move,
        };
        if let Some(clicked) = board::show(ui, &self.assets, view) {
            self.online_click(clicked, &legal_all);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.online.message).size(12.5).color(
                if self.online.status == OnlineStatus::Finished {
                    self.palette.gold
                } else {
                    self.palette.text_dim
                },
            ));
            if self.online.awaiting {
                ui.add(egui::Spinner::new().size(12.0));
                ui.label(
                    RichText::new("waiting for the server…")
                        .size(11.0)
                        .color(self.palette.text_faint),
                );
            }
        });
    }

    fn online_click(&mut self, clicked: Square, legal_all: &[Move]) {
        if !self.online.can_move() {
            return;
        }
        let position = self.online.game.position().clone();
        if let Some(from) = self.online.selected {
            let candidates: Vec<Move> = legal_all
                .iter()
                .copied()
                .filter(|m| m.from == from && m.to == clicked)
                .collect();
            if !candidates.is_empty() {
                let mv = candidates
                    .iter()
                    .find(|m| m.promotion == Some(chess_core::PieceKind::Queen))
                    .copied()
                    .unwrap_or(candidates[0]);
                self.online.send_move(mv);
                return;
            }
        }
        if position
            .piece_at(clicked)
            .is_some_and(|p| p.color == position.side_to_move())
        {
            self.online.selected = Some(clicked);
        } else {
            self.online.selected = None;
        }
    }

    fn online_side(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "ROOM {}",
                        self.online.room.clone().unwrap_or_else(|| "?".into())
                    ))
                    .size(10.0)
                    .strong()
                    .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Copy").clicked() {
                        if let Some(room) = &self.online.room {
                            ui.ctx().copy_text(room.clone());
                            self.notify("Room code copied.");
                        }
                    }
                });
            });
            ui.add_space(6.0);
            let black_ms = self.online.display_ms(Color::Black);
            let white_ms = self.online.display_ms(Color::White);
            clock_row(
                ui,
                self.palette,
                &self.online.black,
                black_ms,
                self.online.game.position().side_to_move() == Color::Black
                    && self.online.status == OnlineStatus::Playing,
            );
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            clock_row(
                ui,
                self.palette,
                &self.online.white,
                white_ms,
                self.online.game.position().side_to_move() == Color::White
                    && self.online.status == OnlineStatus::Playing,
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "You play {}",
                    match self.online.color {
                        Some(Color::White) => "White",
                        Some(Color::Black) => "Black",
                        None => "—",
                    }
                ))
                .size(11.0)
                .color(self.palette.text_faint),
            );
            if self.online.status == OnlineStatus::Playing {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Resign").clicked() {
                        self.online.resign();
                    }
                    if ui.button("Leave room").clicked() {
                        self.online.leave();
                    }
                });
            } else {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Back to lobby").clicked() {
                        self.online.leave();
                    }
                    if ui.button("Analyse this game").clicked() {
                        self.analysis.game = self.online.game.clone();
                        self.analysis.game.headers.source = GameSource::Analysis;
                        self.analysis.reset();
                        self.navigate(crate::app::Nav::Analysis);
                    }
                });
            }
        });
        ui.add_space(8.0);
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("MOVES")
                    .size(10.0)
                    .strong()
                    .color(self.palette.text_faint),
            );
            ui.add_space(4.0);
            let mut text = String::new();
            for (index, entry) in self.online.game.moves.iter().enumerate() {
                if index % 2 == 0 {
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(&format!("{}. ", index / 2 + 1));
                }
                text.push_str(&entry.san);
                text.push(' ');
            }
            if text.is_empty() {
                text = "No moves yet.".to_string();
            }
            ui.label(
                RichText::new(text)
                    .size(12.0)
                    .color(self.palette.text_dim)
                    .monospace(),
            );
        });
        if let Some(error) = &self.online.error {
            ui.add_space(6.0);
            ui.label(RichText::new(error).size(11.5).color(self.palette.danger));
        }
    }
}

fn clock_row(
    ui: &mut egui::Ui,
    palette: crate::theme::Palette,
    name: &str,
    milliseconds: u64,
    active: bool,
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        ui.painter().circle_filled(
            rect.center(),
            4.0,
            if active { palette.teal } else { palette.border },
        );
        ui.label(RichText::new(name).size(13.0).strong().color(if active {
            palette.text
        } else {
            palette.text_dim
        }));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format_clock(milliseconds))
                    .size(15.0)
                    .monospace()
                    .color(if milliseconds < 20_000 {
                        palette.danger
                    } else {
                        palette.text
                    }),
            );
        });
    });
}

fn format_clock(milliseconds: u64) -> String {
    let total = milliseconds / 1000;
    let minutes = total / 60;
    let seconds = total % 60;
    if minutes >= 60 {
        format!("{}:{:02}:{:02}", minutes / 60, minutes % 60, seconds)
    } else {
        format!("{minutes}:{seconds:02}")
    }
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
