//! Play real games on lichess.org through the official Board API.
//!
//!   POST /api/board/seek                      find an opponent (streams gameStart)
//!   GET  /api/board/game/stream/{id}          game events (NDJSON)
//!   POST /api/board/game/{id}/move/{uci}      send a move
//!   POST /api/board/game/{id}/resign          resign
//!   POST /api/board/game/{id}/abort           abort before the first moves
//!
//! The token must carry the `board:play` scope, which the browser sign-in in
//! `lichess_oauth` requests. Nothing here talks to a server we run: the game
//! lives on Lichess, which owns the clocks and the result.

use chess_core::{Color, Move, Position, Square};
use egui::{RichText, Vec2};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::app::{ChessApp, Nav};
use crate::board::{self, BoardView};
use crate::game::GameSource;

const UA: &str = "CleopatraChess/0.1 (free open-source chess app)";
const SEEK: &str = "https://lichess.org/api/board/seek";

#[derive(Clone, Debug)]
pub struct SeekOptions {
    pub rated: bool,
    pub minutes: u32,
    pub increment: u32,
    /// "white", "black" or "random".
    pub color: String,
}

impl SeekOptions {
    fn form(&self) -> Vec<(&'static str, String)> {
        let mut form = vec![
            ("rated", self.rated.to_string()),
            ("time", self.minutes.to_string()),
            ("increment", self.increment.to_string()),
            ("color", self.color.clone()),
        ];
        if self.minutes == 0 {
            // A zero-minute seek means "any speed"; leave the rest default.
            form.retain(|(key, _)| *key != "time");
        }
        form
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Searching,
    Started {
        game_id: String,
        color: Color,
        opponent: String,
        rated: bool,
        speed: String,
    },
    State {
        moves: Vec<String>,
        white_ms: u64,
        black_ms: u64,
        status: String,
    },
    Finished {
        status: String,
    },
    Error(String),
    Closed,
}

#[derive(Clone, Debug)]
enum Command {
    Seek { token: String, options: SeekOptions },
    Move(String),
    Resign,
    Abort,
}

pub struct Service {
    commands: Sender<Command>,
    events: Receiver<Event>,
}

impl Service {
    pub fn spawn() -> Self {
        let (command_tx, command_rx) = mpsc::channel::<Command>();
        let (event_tx, event_rx) = mpsc::channel::<Event>();
        std::thread::Builder::new()
            .name("cleopatra-lichess-board".into())
            .spawn(move || {
                // Streams must not time out mid-game, so they use their own
                // client; the quick posts keep a short timeout.
                let stream_client = match build_client(None) {
                    Ok(client) => client,
                    Err(err) => {
                        let _ = event_tx.send(Event::Error(err));
                        return;
                    }
                };
                let post_client = match build_client(Some(Duration::from_secs(20))) {
                    Ok(client) => client,
                    Err(err) => {
                        let _ = event_tx.send(Event::Error(err));
                        return;
                    }
                };
                let session: Arc<Mutex<Option<(String, String)>>> = Arc::new(Mutex::new(None));
                let session_thread: Arc<Mutex<Option<std::thread::JoinHandle<()>>>> =
                    Arc::new(Mutex::new(None));
                while let Ok(command) = command_rx.recv() {
                    match command {
                        Command::Seek { token, options } => {
                            let events = event_tx.clone();
                            let session = session.clone();
                            let client = stream_client.clone();
                            let handle = std::thread::Builder::new()
                                .name("cleopatra-lichess-game".into())
                                .spawn(move || {
                                    run_session(client, token, options, events, session);
                                });
                            if let Ok(mut slot) = session_thread.lock() {
                                if let Some(previous) = slot.take() {
                                    // The previous game already ended; this
                                    // join is immediate.
                                    let _ = previous.join();
                                }
                                *slot = handle.ok();
                            }
                        }
                        Command::Move(uci) => {
                            if let Some((game_id, token)) = current(&session) {
                                let client = post_client.clone();
                                std::thread::spawn(move || {
                                    let _ = client
                                        .post(format!(
                                            "https://lichess.org/api/board/game/{game_id}/move/{uci}"
                                        ))
                                        .bearer_auth(token)
                                        .send();
                                });
                            }
                        }
                        Command::Resign => {
                            if let Some((game_id, token)) = current(&session) {
                                let client = post_client.clone();
                                std::thread::spawn(move || {
                                    let _ = client
                                        .post(format!(
                                            "https://lichess.org/api/board/game/{game_id}/resign"
                                        ))
                                        .bearer_auth(token)
                                        .send();
                                });
                            }
                        }
                        Command::Abort => {
                            if let Some((game_id, token)) = current(&session) {
                                let client = post_client.clone();
                                std::thread::spawn(move || {
                                    let _ = client
                                        .post(format!(
                                            "https://lichess.org/api/board/game/{game_id}/abort"
                                        ))
                                        .bearer_auth(token)
                                        .send();
                                });
                            }
                        }
                    }
                }
            })
            .ok();
        Self {
            commands: command_tx,
            events: event_rx,
        }
    }

    pub fn seek(&self, token: String, options: SeekOptions) {
        let _ = self.commands.send(Command::Seek { token, options });
    }

    pub fn play(&self, mv: Move) {
        let _ = self.commands.send(Command::Move(mv.to_uci()));
    }

    pub fn resign(&self) {
        let _ = self.commands.send(Command::Resign);
    }

    pub fn abort(&self) {
        let _ = self.commands.send(Command::Abort);
    }

    pub fn try_recv(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

fn current(session: &Arc<Mutex<Option<(String, String)>>>) -> Option<(String, String)> {
    session.lock().ok().and_then(|slot| slot.clone())
}

fn build_client(timeout: Option<Duration>) -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder().user_agent(UA);
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    builder
        .build()
        .map_err(|e| format!("could not build the Lichess client: {e}"))
}

/// One game: seek, then follow the stream until it ends.
fn run_session(
    client: reqwest::blocking::Client,
    token: String,
    options: SeekOptions,
    events: Sender<Event>,
    session: Arc<Mutex<Option<(String, String)>>>,
) {
    let _ = events.send(Event::Searching);
    let seek = client
        .post(SEEK)
        .bearer_auth(&token)
        .header("Accept", "application/x-ndjson")
        .form(&options.form())
        .send();
    let response = match seek {
        Ok(response) if response.status().is_success() => response,
        Ok(response) => {
            let code = response.status().as_u16();
            let _ = events.send(Event::Error(match code {
                401 => "Lichess rejected the token. Sign in again on the Profile page.".to_string(),
                400 | 403 => {
                    "Lichess refused the seek: the token is probably missing the \
                     board:play permission. Sign out and back in on the Profile page."
                        .to_string()
                }
                _ => format!("Lichess refused the seek (HTTP {code})."),
            }));
            return;
        }
        Err(err) => {
            let _ = events.send(Event::Error(format!("Could not reach Lichess: {err}")));
            return;
        }
    };

    let mut started = None;
    for line in BufReader::new(response).lines() {
        let Ok(line) = line else { break };
        let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if let Some(start) = parse_game_start(&value) {
            started = Some(start);
            break;
        }
    }
    let Some(start) = started else {
        let _ = events.send(Event::Closed);
        return;
    };
    if let Ok(mut slot) = session.lock() {
        *slot = Some((start.game_id.clone(), token.clone()));
    }
    let _ = events.send(Event::Started {
        game_id: start.game_id.clone(),
        color: start.color,
        opponent: start.opponent.clone(),
        rated: start.rated,
        speed: start.speed.clone(),
    });

    let stream = client
        .get(format!(
            "https://lichess.org/api/board/game/stream/{}",
            start.game_id
        ))
        .bearer_auth(&token)
        .header("Accept", "application/x-ndjson")
        .send();
    let response = match stream {
        Ok(response) if response.status().is_success() => response,
        Ok(response) => {
            let _ = events.send(Event::Error(format!(
                "Could not follow the game (HTTP {}).",
                response.status().as_u16()
            )));
            return;
        }
        Err(err) => {
            let _ = events.send(Event::Error(format!("Could not follow the game: {err}")));
            return;
        }
    };
    for line in BufReader::new(response).lines() {
        let Ok(line) = line else { break };
        let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "gameFull" => {
                let state = value.get("state").unwrap_or(&Value::Null);
                let _ = events.send(Event::State {
                    moves: split_moves(state.get("moves")),
                    white_ms: number(state.get("wtime")),
                    black_ms: number(state.get("btime")),
                    status: state
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("started")
                        .to_string(),
                });
            }
            "gameState" => {
                let status = value
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("started")
                    .to_string();
                let _ = events.send(Event::State {
                    moves: split_moves(value.get("moves")),
                    white_ms: number(value.get("wtime")),
                    black_ms: number(value.get("btime")),
                    status: status.clone(),
                });
                if status != "started" && status != "created" {
                    let _ = events.send(Event::Finished { status });
                    break;
                }
            }
            _ => {}
        }
    }
    if let Ok(mut slot) = session.lock() {
        *slot = None;
    }
    let _ = events.send(Event::Closed);
}

#[derive(Clone, Debug)]
pub struct Start {
    pub game_id: String,
    pub color: Color,
    pub opponent: String,
    pub rated: bool,
    pub speed: String,
}

fn number(value: Option<&Value>) -> u64 {
    value.and_then(Value::as_u64).unwrap_or(0)
}

fn split_moves(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_str)
        .map(|moves| moves.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}

/// `{"type":"gameStart","game":{...}}` from the seek stream.
pub fn parse_game_start(value: &Value) -> Option<Start> {
    if value.get("type").and_then(Value::as_str)? != "gameStart" {
        return None;
    }
    let game = value.get("game")?;
    Some(Start {
        game_id: game.get("id").and_then(Value::as_str)?.to_string(),
        color: match game.get("color").and_then(Value::as_str) {
            Some("black") => Color::Black,
            _ => Color::White,
        },
        opponent: game
            .get("opponent")
            .and_then(|o| o.get("username"))
            .and_then(Value::as_str)
            .unwrap_or("Opponent")
            .to_string(),
        rated: game.get("rated").and_then(Value::as_bool).unwrap_or(false),
        speed: game
            .get("speed")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    })
}

/// Replay a Lichess move list onto a fresh board.
pub fn replay(moves: &[String]) -> crate::game::Game {
    let mut game = crate::game::Game::from_position(Position::startpos(), GameSource::Online);
    for uci in moves {
        if let Ok(mv) = game.position().parse_uci(uci) {
            let _ = game.play(mv);
        }
    }
    game
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Idle,
    Searching,
    Playing,
    Finished,
}

pub struct PlayState {
    pub service: Service,
    pub stage: Stage,
    pub rated: bool,
    pub minutes: u32,
    pub increment: u32,
    /// 0 random, 1 white, 2 black.
    pub color_choice: usize,
    pub game: crate::game::Game,
    pub game_id: Option<String>,
    pub color: Option<Color>,
    pub opponent: String,
    pub speed: String,
    pub white_ms: u64,
    pub black_ms: u64,
    pub status: String,
    pub error: Option<String>,
    pub selected: Option<Square>,
    pub flipped: bool,
    pub moves: Vec<String>,
}

impl PlayState {
    pub fn new() -> Self {
        Self {
            service: Service::spawn(),
            stage: Stage::Idle,
            rated: false,
            minutes: 10,
            increment: 0,
            color_choice: 0,
            game: replay(&[]),
            game_id: None,
            color: None,
            opponent: "Opponent".to_string(),
            speed: String::new(),
            white_ms: 0,
            black_ms: 0,
            status: String::new(),
            error: None,
            selected: None,
            flipped: false,
            moves: Vec::new(),
        }
    }

    pub fn can_move(&self) -> bool {
        self.stage == Stage::Playing
            && self.status == "started"
            && self.color == Some(self.game.position().side_to_move())
            && self.game.outcome().is_none()
    }

    fn reset(&mut self) {
        self.stage = Stage::Idle;
        self.game = replay(&[]);
        self.game_id = None;
        self.color = None;
        self.opponent = "Opponent".to_string();
        self.moves.clear();
        self.selected = None;
        self.white_ms = 0;
        self.black_ms = 0;
        self.status.clear();
    }
}

impl ChessApp {
    pub fn respond_to_lichess_play(&mut self) {
        while let Some(event) = self.lichess_play.service.try_recv() {
            match event {
                Event::Searching => {
                    self.lichess_play.stage = Stage::Searching;
                    self.lichess_play.error = None;
                }
                Event::Started {
                    game_id,
                    color,
                    opponent,
                    rated,
                    speed,
                } => {
                    let _ = rated;
                    self.lichess_play.game_id = Some(game_id);
                    self.lichess_play.color = Some(color);
                    self.lichess_play.opponent = opponent.clone();
                    self.lichess_play.speed = speed;
                    self.lichess_play.flipped = color == Color::Black;
                    self.lichess_play.flipped = color == Color::Black;
                    self.lichess_play.stage = Stage::Playing;
                    self.lichess_play.status = "started".to_string();
                    self.lichess_play.game = replay(&[]);
                    self.lichess_play.moves.clear();
                    self.notify(format!("Lichess game started against {opponent}."));
                    self.play_sound(crate::sound::Sound::GameEnd);
                }
                Event::State {
                    moves,
                    white_ms,
                    black_ms,
                    status,
                } => {
                    let previous = self.lichess_play.moves.len();
                    if moves.len() > previous {
                        self.lichess_play.game = replay(&moves);
                        self.lichess_play.moves = moves;
                        self.lichess_play.selected = None;
                        self.play_sound(crate::sound::Sound::Move);
                    }
                    self.lichess_play.white_ms = white_ms;
                    self.lichess_play.black_ms = black_ms;
                    self.lichess_play.status = status;
                }
                Event::Finished { status } => {
                    self.lichess_play.stage = Stage::Finished;
                    self.lichess_play.status = status.clone();
                    self.lichess_play.selected = None;
                    self.save_lichess_game();
                    self.play_sound(crate::sound::Sound::GameEnd);
                    self.notify(format!("Lichess game over ({status})."));
                }
                Event::Error(message) => {
                    self.lichess_play.error = Some(message.clone());
                    if self.lichess_play.stage == Stage::Searching {
                        self.lichess_play.stage = Stage::Idle;
                    }
                    self.notify_error(message);
                }
                Event::Closed => {
                    if self.lichess_play.stage == Stage::Searching {
                        self.lichess_play.stage = Stage::Idle;
                    }
                }
            }
        }
    }

    fn save_lichess_game(&mut self) {
        let game = &self.lichess_play.game;
        if game.moves.is_empty() {
            return;
        }
        match self
            .storage
            .save_external_game(game, self.lichess_play.color, &format!(
                "lichess:board:{}",
                self.lichess_play.game_id.clone().unwrap_or_default()
            )) {
            Ok(Some(_)) => self.refresh_history(),
            Ok(None) => {}
            Err(err) => self.notify_error(format!("Could not save the Lichess game: {err}")),
        }
    }

    /// The Lichess tab on the Play page.
    pub fn lichess_play_panel(&mut self, ui: &mut egui::Ui) {
        if self.settings.lichess_token.is_empty() {
            {
                ui.add_space(20.0);
                crate::theme::card(self.palette).show(ui, |ui| {
                    ui.set_width((ui.available_width() - 8.0).max(320.0));
                    ui.label(
                        RichText::new("Play on Lichess")
                            .size(16.0)
                            .strong()
                            .color(self.palette.text),
                    );
                    ui.label(
                        RichText::new(
                            "Sign in with Lichess first. The app then asks Lichess for a game \
                             and relays your moves; Lichess owns the clocks and the result.",
                        )
                        .size(11.5)
                        .color(self.palette.text_dim),
                    );
                    ui.add_space(8.0);
                    if ui.button("Go to Profile and sign in").clicked() {
                        self.navigate(Nav::Profile);
                    }
                });
            }
            return;
        }
        match self.lichess_play.stage {
            Stage::Idle => self.lichess_play_idle(ui),
            Stage::Searching => self.lichess_play_searching(ui),
            Stage::Playing | Stage::Finished => self.lichess_play_game(ui),
        }
    }

    fn lichess_play_idle(&mut self, ui: &mut egui::Ui) {
        {
            ui.add_space(20.0);
            crate::theme::card(self.palette).show(ui, |ui| {
                ui.set_width((ui.available_width() - 8.0).max(360.0));
                ui.label(
                    RichText::new("Find a game on Lichess")
                        .size(16.0)
                        .strong()
                        .color(self.palette.text),
                );
                ui.label(
                    RichText::new(
                        "Lichess pairs you with a real opponent. Time control, colour and \
                         rated/casual are chosen here; the game itself runs on lichess.org.",
                    )
                    .size(11.5)
                    .color(self.palette.text_dim),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(
                        "If you signed in before playing was added, sign out and back in on \
                         the Profile page to grant the board:play permission.",
                    )
                    .size(10.5)
                    .color(self.palette.text_faint),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Time").size(12.0).color(self.palette.text_dim));
                    egui::ComboBox::from_id_salt("lichess_time")
                        .selected_text(format!(
                            "{}+{}",
                            self.lichess_play.minutes, self.lichess_play.increment
                        ))
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            for (minutes, increment) in
                                [(1u32, 0u32), (3, 0), (3, 2), (5, 0), (10, 0), (15, 10)]
                            {
                                if ui
                                    .selectable_label(
                                        self.lichess_play.minutes == minutes
                                            && self.lichess_play.increment == increment,
                                        format!("{minutes}+{increment}"),
                                    )
                                    .clicked()
                                {
                                    self.lichess_play.minutes = minutes;
                                    self.lichess_play.increment = increment;
                                }
                            }
                        });
                    ui.label(RichText::new("Play as").size(12.0).color(self.palette.text_dim));
                    for (index, label) in [(0usize, "Random"), (1, "White"), (2, "Black")] {
                        ui.selectable_value(
                            &mut self.lichess_play.color_choice,
                            index,
                            label,
                        );
                    }
                    ui.checkbox(&mut self.lichess_play.rated, "Rated");
                });
                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Find opponent")
                                .color(self.palette.bg)
                                .strong(),
                        )
                        .fill(self.palette.gold)
                        .min_size(Vec2::new(150.0, 32.0)),
                    )
                    .clicked()
                {
                    let options = SeekOptions {
                        rated: self.lichess_play.rated,
                        minutes: self.lichess_play.minutes,
                        increment: self.lichess_play.increment,
                        color: match self.lichess_play.color_choice {
                            1 => "white".to_string(),
                            2 => "black".to_string(),
                            _ => "random".to_string(),
                        },
                    };
                    self.lichess_play
                        .service
                        .seek(self.settings.lichess_token.clone(), options);
                    self.lichess_play.stage = Stage::Searching;
                }
                if let Some(error) = &self.lichess_play.error {
                    ui.label(RichText::new(error).size(11.5).color(self.palette.danger));
                }
            });
        }
    }

    fn lichess_play_searching(&mut self, ui: &mut egui::Ui) {
        let mut cancel = false;
        {
            ui.add_space(20.0);
            crate::theme::card(self.palette).show(ui, |ui| {
                ui.set_width((ui.available_width() - 8.0).max(320.0));
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    ui.label(
                        RichText::new("Waiting for a Lichess opponent…")
                            .size(13.0)
                            .color(self.palette.text),
                    );
                });
                ui.add_space(6.0);
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        }
        if cancel {
            self.lichess_play.service.abort();
            self.lichess_play.stage = Stage::Idle;
        }
    }

    fn lichess_play_game(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_width();
        let side_w = 300.0;
        let board_w = if avail >= 760.0 {
            (avail - side_w - 14.0).clamp(260.0, 700.0)
        } else {
            avail.min(560.0)
        };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(board_w);
                self.lichess_board(ui);
            });
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.set_width(side_w);
                self.lichess_side(ui);
            });
        });
    }

    fn lichess_board(&mut self, ui: &mut egui::Ui) {
        let position = self.lichess_play.game.position().clone();
        let legal = position.legal_moves();
        let view = BoardView {
            position: &position,
            flipped: self.lichess_play.flipped,
            selected: self.lichess_play.selected,
            legal: &legal,
            last_move: self.lichess_play.game.last_move(),
            piece_set: self.settings.piece_set,
            palette: self.palette,
            show_coordinates: self.settings.show_coordinates,
            highlight_legal: self.settings.highlight_legal,
            show_last_move: self.settings.show_last_move,
            show_check: true,
            arrow: None,
            interactive: self.lichess_play.can_move(),
        };
        if let Some(square) = board::show(ui, &self.assets, view) {
            self.lichess_click(square, &legal);
        }
    }

    fn lichess_click(&mut self, square: Square, legal: &[Move]) {
        let position = self.lichess_play.game.position().clone();
        let own = position
            .piece_at(square)
            .is_some_and(|piece| piece.color == position.side_to_move());
        if let Some(from) = self.lichess_play.selected {
            let candidates: Vec<Move> = legal
                .iter()
                .copied()
                .filter(|mv| mv.from == from && mv.to == square)
                .collect();
            if !candidates.is_empty() {
                let mv = candidates
                    .iter()
                    .find(|mv| mv.promotion == Some(chess_core::PieceKind::Queen))
                    .copied()
                    .unwrap_or(candidates[0]);
                self.lichess_play.service.play(mv);
                self.lichess_play.selected = None;
                return;
            }
        }
        self.lichess_play.selected = own.then_some(square);
    }

    fn lichess_side(&mut self, ui: &mut egui::Ui) {
        let mut resign = false;
        let mut leave = false;
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(format!(
                    "{} · {}",
                    self.lichess_play.speed,
                    if self.lichess_play.rated {
                        "rated"
                    } else {
                        "casual"
                    }
                ))
                .size(10.0)
                .strong()
                .color(self.palette.text_faint),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "vs {} ({})",
                    self.lichess_play.opponent,
                    if self.lichess_play.color == Some(Color::White) {
                        "you are Black"
                    } else {
                        "you are White"
                    }
                ))
                .size(13.0)
                .color(self.palette.text),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "White {}    Black {}",
                    clock(self.lichess_play.white_ms),
                    clock(self.lichess_play.black_ms)
                ))
                .size(12.5)
                .monospace()
                .color(self.palette.text_dim),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(if self.lichess_play.status.is_empty() {
                    "starting…".to_string()
                } else {
                    self.lichess_play.status.clone()
                })
                .size(11.5)
                .color(self.palette.text_faint),
            );
            ui.add_space(10.0);
            if self.lichess_play.stage == Stage::Playing {
                if ui.button("Resign").clicked() {
                    resign = true;
                }
            } else if ui.button("Back to lobby").clicked() {
                leave = true;
            }
        });
        if resign {
            self.lichess_play.service.resign();
        }
        if leave {
            self.lichess_play.reset();
        }
    }
}

fn clock(ms: u64) -> String {
    let total = ms / 1000;
    format!("{:02}:{:02}", total / 60, total % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_game_start_event() {
        let value: Value = serde_json::from_str(
            r#"{"type":"gameStart","game":{"id":"abc123","color":"black",
                "opponent":{"id":"them","username":"Them"},"rated":true,"speed":"blitz"}}"#,
        )
        .unwrap();
        let start = parse_game_start(&value).expect("gameStart should parse");
        assert_eq!(start.game_id, "abc123");
        assert_eq!(start.color, Color::Black);
        assert_eq!(start.opponent, "Them");
        assert!(start.rated);
        assert_eq!(start.speed, "blitz");
    }

    #[test]
    fn ignores_other_events() {
        let value: Value = serde_json::from_str(r#"{"type":"gameState"}"#).unwrap();
        assert!(parse_game_start(&value).is_none());
    }

    #[test]
    fn replays_a_move_list() {
        let game = replay(&["e2e4".to_string(), "e7e5".to_string(), "g1f3".to_string()]);
        assert_eq!(game.moves.len(), 3);
        assert_eq!(game.position().side_to_move(), Color::Black);
        assert!(replay(&[]).moves.is_empty());
    }

    #[test]
    fn clock_formatting() {
        assert_eq!(clock(600_000), "10:00");
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(65_000), "01:05");
    }
}
