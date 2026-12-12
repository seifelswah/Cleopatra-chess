//! Tauri 2 shell for Cleopatra Chess.
//!
//! All chess rules, persistence and engine work live in `cleopatra-core`, so
//! the same commands back the Linux desktop app and the Android build. The
//! shell only resolves platform paths (the app data directory) and exposes the
//! domain operations to the React UI.

use chess_core::analysis::{assess_move, Eval};
use chess_core::{Color, GameResult, Move, PieceKind, Position, Square};
use cleopatra_core::chesscom::{self, ChesscomClient};
use cleopatra_core::game::{Game, GameSource};
use cleopatra_core::lessons::{Chapter, CHAPTERS};
use cleopatra_core::lichess::{self, LichessClient};
use cleopatra_core::storage::{GameRecord, Settings, Storage};
use cleopatra_core::theme::{BoardTheme, ThemeKind};
use cleopatra_engine::{search, Level, SearchLimits, SearchOptions, Style};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;
use tauri::{Manager, State};

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

struct Session {
    game: Game,
    bot: Level,
    user_color: Color,
    /// A game is written to the database once, when it ends.
    saved: bool,
}

struct AppState {
    storage: Mutex<Storage>,
    session: Mutex<Option<Session>>,
    puzzle: Mutex<Option<PuzzleSession>>,
}

// ---------------------------------------------------------------------------
// Serialisable views
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameView {
    fen: String,
    turn: &'static str,
    status: String,
    result: Option<&'static str>,
    last_move: Option<[String; 2]>,
    history: Vec<String>,
    user_color: &'static str,
    bot_level: &'static str,
    in_check: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameRow {
    id: i64,
    white: String,
    black: String,
    result: Option<&'static str>,
    played_at: String,
    plies: u32,
    user_color: Option<&'static str>,
    source: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatsView {
    games: u32,
    wins: u32,
    losses: u32,
    draws: u32,
    puzzles_attempted: u32,
    puzzles_solved: u32,
    avg_accuracy: Option<f64>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppSettings {
    username: String,
    theme: String,
    board_theme: String,
    show_coordinates: bool,
    highlight_legal: bool,
    show_last_move: bool,
    sound: bool,
    lichess_username: String,
    chesscom_username: String,
}

fn settings_view(settings: &Settings) -> AppSettings {
    AppSettings {
        username: settings.username.clone(),
        theme: settings.theme.key().to_string(),
        board_theme: settings.board_theme.key().to_string(),
        show_coordinates: settings.show_coordinates,
        highlight_legal: settings.highlight_legal,
        show_last_move: settings.show_last_move,
        sound: settings.sound,
        lichess_username: settings.lichess_username.clone(),
        chesscom_username: settings.chesscom_username.clone(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HomeState {
    username: String,
    games: Vec<GameRow>,
    stats: StatsView,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn color_name(color: Color) -> &'static str {
    match color {
        Color::White => "white",
        Color::Black => "black",
    }
}

fn parse_color(name: &str) -> Color {
    match name.to_ascii_lowercase().as_str() {
        "black" => Color::Black,
        _ => Color::White,
    }
}

fn level_from_label(label: &str) -> Level {
    match label.to_ascii_lowercase().as_str() {
        "beginner" => Level::Beginner,
        "advanced" => Level::Advanced,
        "expert" => Level::Expert,
        _ => Level::Intermediate,
    }
}

fn level_label(level: Level) -> &'static str {
    match level {
        Level::Beginner => "Beginner",
        Level::Intermediate => "Intermediate",
        Level::Advanced => "Advanced",
        Level::Expert => "Expert",
    }
}

fn result_name(result: GameResult) -> &'static str {
    match result {
        GameResult::White => "white",
        GameResult::Black => "black",
        GameResult::Draw => "draw",
    }
}

fn view(session: &Session) -> GameView {
    let game = &session.game;
    let position = game.position();
    GameView {
        fen: position.to_fen(),
        turn: color_name(position.side_to_move()),
        status: game.status(),
        result: game.result().map(result_name),
        last_move: game
            .last_move()
            .map(|mv| [mv.from.to_uci(), mv.to.to_uci()]),
        history: game.san_moves(),
        user_color: color_name(session.user_color),
        bot_level: level_label(session.bot),
        in_check: position.in_check(position.side_to_move()),
    }
}

/// Persist a finished game exactly once.
fn persist_if_finished(state: &AppState, session: &mut Session) {
    if session.saved || session.game.result().is_none() {
        return;
    }
    if let Ok(storage) = state.storage.lock() {
        if storage
            .save_game(&session.game, Some(session.user_color), None, None)
            .is_ok()
        {
            session.saved = true;
        }
    }
}

fn require_session(guard: &mut Option<Session>) -> Result<&mut Session, String> {
    guard
        .as_mut()
        .ok_or_else(|| "Start a game first".to_string())
}

fn locked<T>(lock: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>, String> {
    lock.lock()
        .map_err(|_| "App state is unavailable".to_string())
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn app_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let storage = locked(&state.storage)?;
    Ok(settings_view(&storage.load_settings()))
}

#[tauri::command]
fn save_app_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let storage = locked(&state.storage)?;
    let mut current = storage.load_settings();
    let username = settings.username.trim();
    if !username.is_empty() {
        current.username = username.chars().take(32).collect();
    }
    current.theme = ThemeKind::from_key(&settings.theme).unwrap_or(current.theme);
    current.board_theme =
        BoardTheme::from_key(&settings.board_theme).unwrap_or(current.board_theme);
    current.show_coordinates = settings.show_coordinates;
    current.highlight_legal = settings.highlight_legal;
    current.show_last_move = settings.show_last_move;
    current.sound = settings.sound;
    storage.save_settings(&current).map_err(|e| e.to_string())?;
    Ok(settings_view(&current))
}

#[tauri::command]
fn lessons() -> Vec<&'static Chapter> {
    CHAPTERS.iter().collect()
}

#[tauri::command]
fn home_state(state: State<'_, AppState>) -> Result<HomeState, String> {
    let storage = locked(&state.storage)?;
    let settings = storage.load_settings();
    let records = storage.list_games(20).map_err(|e| e.to_string())?;
    let stats = storage.stats();

    let games = records
        .into_iter()
        .map(|record| {
            let result = relative_result(&record);
            GameRow {
                id: record.id,
                white: record.white,
                black: record.black,
                result,
                played_at: record.played_at,
                plies: record.plies.unwrap_or(0),
                user_color: record.user_color.map(color_name),
                source: record.source,
            }
        })
        .collect();

    Ok(HomeState {
        username: settings.username,
        games,
        stats: StatsView {
            games: stats.games,
            wins: stats.wins,
            losses: stats.losses,
            draws: stats.draws,
            puzzles_attempted: stats.puzzles_attempted,
            puzzles_solved: stats.puzzles_solved,
            avg_accuracy: stats.avg_accuracy,
        },
    })
}

fn relative_result(record: &GameRecord) -> Option<&'static str> {
    let result = record.result?;
    if result == GameResult::Draw {
        return Some("draw");
    }
    let user = record.user_color?;
    if result.winner() == Some(user) {
        Some("win")
    } else {
        Some("loss")
    }
}

#[tauri::command]
fn new_bot_game(
    state: State<'_, AppState>,
    bot_level: String,
    user_color: String,
) -> Result<GameView, String> {
    let level = level_from_label(&bot_level);
    let user = parse_color(&user_color);
    let storage = locked(&state.storage)?;
    let settings = storage.load_settings();
    drop(storage);

    let bot_name = format!("Stockfish ({})", level_label(level));
    let (white, black) = match user {
        Color::White => (settings.username.clone(), bot_name),
        Color::Black => (bot_name, settings.username.clone()),
    };
    let mut game = Game::new_standard(&white, &black, GameSource::Local);
    game.headers.event = "Cleopatra Chess".to_string();

    let session = Session {
        game,
        bot: level,
        user_color: user,
        saved: false,
    };
    let snapshot = view(&session);
    let mut guard = locked(&state.session)?;
    *guard = Some(session);
    Ok(snapshot)
}

#[tauri::command]
fn legal_targets(state: State<'_, AppState>, from: String) -> Result<Vec<String>, String> {
    let guard = locked(&state.session)?;
    let session = guard.as_ref().ok_or("Start a game first")?;
    let square = Square::from_uci(&from).ok_or("Unknown square")?;
    let mut targets: Vec<String> = session
        .game
        .position()
        .legal_moves_from(square)
        .into_iter()
        .map(|mv| mv.to.to_uci())
        .collect();
    targets.sort();
    targets.dedup();
    Ok(targets)
}

#[tauri::command]
fn play_move(
    state: State<'_, AppState>,
    from: String,
    to: String,
    promotion: Option<String>,
) -> Result<GameView, String> {
    let mut guard = locked(&state.session)?;
    let session = require_session(&mut guard)?;

    if session.game.result().is_some() {
        return Err("The game is already over".to_string());
    }
    if session.game.position().side_to_move() != session.user_color {
        return Err("It is the bot's turn".to_string());
    }

    let uci = build_uci(session, &from, &to, promotion.as_deref())?;
    session
        .game
        .play_uci(&uci)
        .map_err(|e| format!("Illegal move: {e}"))?;
    persist_if_finished(&state, session);
    Ok(view(session))
}

fn build_uci(
    session: &Session,
    from: &str,
    to: &str,
    promotion: Option<&str>,
) -> Result<String, String> {
    move_uci(session.game.position(), from, to, promotion)
}

fn move_uci(
    position: &Position,
    from: &str,
    to: &str,
    promotion: Option<&str>,
) -> Result<String, String> {
    let origin = Square::from_uci(from).ok_or("Unknown origin square")?;
    let target = Square::from_uci(to).ok_or("Unknown destination square")?;
    let piece = position.piece_at(origin).ok_or("No piece on that square")?;
    let is_pawn = matches!(piece.kind, PieceKind::Pawn);
    let last_rank = target.rank() == 0 || target.rank() == 7;
    let mut uci = format!("{from}{to}");
    if is_pawn && last_rank {
        let kind = promotion
            .and_then(|p| p.chars().next())
            .unwrap_or('q')
            .to_ascii_lowercase();
        uci.push(if "qrbn".contains(kind) { kind } else { 'q' });
    }
    Ok(uci)
}

#[tauri::command]
async fn bot_move(state: State<'_, AppState>) -> Result<GameView, String> {
    let (position, level) = {
        let guard = locked(&state.session)?;
        let session = guard.as_ref().ok_or("Start a game first")?;
        if session.game.result().is_some() {
            return Err("The game is already over".to_string());
        }
        if session.game.position().side_to_move() == session.user_color {
            return Err("It is your turn".to_string());
        }
        (session.game.position().clone(), session.bot)
    };

    let best = tauri::async_runtime::spawn_blocking(move || search(&position, level.options()))
        .await
        .map_err(|e| e.to_string())?
        .best_move
        .ok_or("The bot has no legal move")?;

    let mut guard = locked(&state.session)?;
    let session = require_session(&mut guard)?;
    session.game.play(best);
    persist_if_finished(&state, session);
    Ok(view(session))
}

#[tauri::command]
async fn hint(state: State<'_, AppState>) -> Result<[String; 2], String> {
    let position = {
        let guard = locked(&state.session)?;
        let session = guard.as_ref().ok_or("Start a game first")?;
        session.game.position().clone()
    };

    let options: SearchOptions = Level::Intermediate.options();
    let best = tauri::async_runtime::spawn_blocking(move || search(&position, options))
        .await
        .map_err(|e| e.to_string())?
        .best_move
        .ok_or("No hint available")?;
    Ok([best.from.to_uci(), best.to.to_uci()])
}

#[tauri::command]
fn undo(state: State<'_, AppState>) -> Result<GameView, String> {
    let mut guard = locked(&state.session)?;
    let session = require_session(&mut guard)?;
    if session.game.moves.is_empty() {
        return Err("Nothing to take back".to_string());
    }
    // Step back to the user's turn, so a bot reply is taken back with it.
    session.game.undo();
    while session.game.position().side_to_move() != session.user_color
        && !session.game.moves.is_empty()
    {
        session.game.undo();
    }
    session.game.headers.result_override = None;
    session.saved = false;
    Ok(view(session))
}

#[tauri::command]
fn resign(state: State<'_, AppState>) -> Result<GameView, String> {
    let mut guard = locked(&state.session)?;
    let session = require_session(&mut guard)?;
    if session.game.result().is_some() {
        return Ok(view(session));
    }
    session.game.headers.result_override = Some(match session.user_color {
        Color::White => GameResult::Black,
        Color::Black => GameResult::White,
    });
    persist_if_finished(&state, session);
    Ok(view(session))
}

// ---------------------------------------------------------------------------
// Puzzles
// ---------------------------------------------------------------------------

const PUZZLE_CSV: &str = include_str!("../../assets/data/puzzles.csv");

#[derive(Clone)]
struct PuzzleRow {
    id: String,
    fen: String,
    moves: Vec<String>,
    rating: u32,
    themes: Vec<String>,
    url: String,
}

fn puzzle_rows() -> Vec<PuzzleRow> {
    let mut rows = Vec::new();
    for line in PUZZLE_CSV.lines().skip(1) {
        let fields: Vec<&str> = line.trim_end_matches('\r').split(',').collect();
        if fields.len() < 6 || fields[0].trim().is_empty() {
            continue;
        }
        let mut moves: Vec<String> = fields[2].split_whitespace().map(str::to_string).collect();
        if moves.len() < 2 {
            continue;
        }
        moves.retain(|m| !m.is_empty());
        rows.push(PuzzleRow {
            id: fields[0].to_string(),
            fen: fields[1].to_string(),
            moves,
            rating: fields[3].trim().parse().unwrap_or(0),
            themes: fields[4].split_whitespace().map(str::to_string).collect(),
            url: fields[5].to_string(),
        });
    }
    rows
}

struct PuzzleSession {
    puzzle: PuzzleRow,
    game: Game,
    /// Every move after the opponent's setup move, alternating sides.
    line: Vec<Move>,
    line_san: Vec<String>,
    step: usize,
    /// Side the solver plays.
    user_color: Color,
    status: &'static str,
    message: String,
    recorded: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PuzzleView {
    id: String,
    fen: String,
    turn: &'static str,
    flipped: bool,
    last_move: Option<[String; 2]>,
    history: Vec<String>,
    rating: u32,
    themes: Vec<String>,
    url: String,
    status: &'static str,
    message: String,
    solution: Vec<String>,
    step: usize,
    total: usize,
    in_check: bool,
}

fn puzzle_view(session: &PuzzleSession) -> PuzzleView {
    let position = session.game.position();
    PuzzleView {
        id: session.puzzle.id.clone(),
        fen: position.to_fen(),
        turn: color_name(position.side_to_move()),
        flipped: session.user_color == Color::Black,
        last_move: session
            .game
            .last_move()
            .map(|mv| [mv.from.to_uci(), mv.to.to_uci()]),
        history: session.game.san_moves(),
        rating: session.puzzle.rating,
        themes: session.puzzle.themes.clone(),
        url: session.puzzle.url.clone(),
        status: session.status,
        message: session.message.clone(),
        solution: if session.status == "failed" {
            session.line_san[session.step.min(session.line_san.len())..].to_vec()
        } else {
            Vec::new()
        },
        step: session.step,
        total: session.line.len(),
        in_check: position.in_check(position.side_to_move()),
    }
}

fn build_puzzle(row: &PuzzleRow) -> Result<PuzzleSession, String> {
    let mut game = Game::from_fen(&row.fen, GameSource::Puzzle)
        .map_err(|e| format!("could not read puzzle FEN: {e}"))?;
    let setup = row.moves.first().ok_or("puzzle has no moves")?;
    game.play_uci(setup)
        .map_err(|e| format!("puzzle setup move is illegal: {e}"))?;
    let mut position = game.position().clone();
    let mut line = Vec::new();
    let mut line_san = Vec::new();
    for uci in row.moves.iter().skip(1) {
        let mv = position
            .parse_uci(uci)
            .map_err(|e| format!("puzzle move {uci} is illegal: {e}"))?;
        line_san.push(position.san(mv));
        position.make_move(mv);
        line.push(mv);
    }
    if line.is_empty() || line.len() % 2 == 0 {
        return Err("puzzle has an unexpected move count".to_string());
    }
    Ok(PuzzleSession {
        user_color: game.position().side_to_move(),
        puzzle: row.clone(),
        game,
        line,
        line_san,
        step: 0,
        status: "solving",
        message: "Find the best continuation.".to_string(),
        recorded: false,
    })
}

fn record_puzzle(state: &AppState, session: &PuzzleSession, solved: bool) {
    if let Ok(storage) = state.storage.lock() {
        let _ = storage.record_puzzle(&session.puzzle.id, solved);
    }
}

#[tauri::command]
fn puzzle_new(state: State<'_, AppState>, min_rating: Option<u32>) -> Result<PuzzleView, String> {
    let min_rating = min_rating.unwrap_or(0);
    let rows = puzzle_rows();
    if rows.is_empty() {
        return Err("The bundled puzzle set is empty.".to_string());
    }
    let mut candidates: Vec<&PuzzleRow> = rows.iter().filter(|r| r.rating >= min_rating).collect();
    if candidates.is_empty() {
        candidates = rows.iter().collect();
    }
    let start = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0))
        % candidates.len();
    let mut last_error = String::new();
    for offset in 0..candidates.len() {
        let row = candidates[(start + offset) % candidates.len()];
        match build_puzzle(row) {
            Ok(session) => {
                let view = puzzle_view(&session);
                *locked(&state.puzzle)? = Some(session);
                return Ok(view);
            }
            Err(error) => last_error = error,
        }
    }
    Err(format!("No usable puzzle found: {last_error}"))
}

#[tauri::command]
fn puzzle_targets(state: State<'_, AppState>, from: String) -> Result<Vec<String>, String> {
    let guard = locked(&state.puzzle)?;
    let session = guard.as_ref().ok_or("Load a puzzle first")?;
    let square = Square::from_uci(&from).ok_or("Unknown square")?;
    let mut targets: Vec<String> = session
        .game
        .position()
        .legal_moves_from(square)
        .into_iter()
        .map(|mv| mv.to.to_uci())
        .collect();
    targets.sort();
    targets.dedup();
    Ok(targets)
}

#[tauri::command]
fn puzzle_move(
    state: State<'_, AppState>,
    from: String,
    to: String,
    promotion: Option<String>,
) -> Result<PuzzleView, String> {
    let mut guard = locked(&state.puzzle)?;
    let session = guard.as_mut().ok_or("Load a puzzle first")?;
    if session.status != "solving" {
        return Ok(puzzle_view(session));
    }
    if session.game.position().side_to_move() != session.user_color {
        return Err("Wait for the puzzle to continue.".to_string());
    }
    let expected = *session
        .line
        .get(session.step)
        .ok_or("The puzzle line ended.")?;
    let position = session.game.position().clone();
    let uci = move_uci(&position, &from, &to, promotion.as_deref())?;
    if uci != expected.to_uci() {
        session.status = "failed";
        session.message = format!(
            "Not quite \u{2014} the best move was {}.",
            session.line_san[session.step]
        );
        record_puzzle(&state, session, false);
        session.recorded = true;
        return Ok(puzzle_view(session));
    }
    session
        .game
        .play_uci(&uci)
        .map_err(|e| format!("Illegal move: {e}"))?;
    session.step += 1;
    if session.step >= session.line.len() {
        session.status = "solved";
        session.message = "Solved \u{2014} well played.".to_string();
        if !session.recorded {
            record_puzzle(&state, session, true);
            session.recorded = true;
        }
        return Ok(puzzle_view(session));
    }
    let reply = session.line[session.step];
    session.game.play(reply);
    session.step += 1;
    if session.step >= session.line.len() {
        session.status = "solved";
        session.message = "Solved \u{2014} well played.".to_string();
        if !session.recorded {
            record_puzzle(&state, session, true);
            session.recorded = true;
        }
    }
    Ok(puzzle_view(session))
}

#[tauri::command]
fn puzzle_hint(state: State<'_, AppState>) -> Result<[String; 2], String> {
    let guard = locked(&state.puzzle)?;
    let session = guard.as_ref().ok_or("Load a puzzle first")?;
    let mv = *session
        .line
        .get(session.step)
        .ok_or("The puzzle line ended.")?;
    Ok([mv.from.to_uci(), mv.to.to_uci()])
}

// ---------------------------------------------------------------------------
// Accounts and imported games
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountState {
    lichess_username: String,
    chesscom_username: String,
    /// A personal access token is stored, so Lichess is signed in.
    lichess_signed_in: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LichessProfileView {
    username: String,
    title: Option<String>,
    url: String,
    online: bool,
    verified: bool,
    bullet: Option<u32>,
    blitz: Option<u32>,
    rapid: Option<u32>,
    classical: Option<u32>,
    games: Option<u64>,
    wins: Option<u64>,
    losses: Option<u64>,
    draws: Option<u64>,
}

fn lichess_view(profile: lichess::LichessProfile) -> LichessProfileView {
    LichessProfileView {
        username: profile.username,
        title: profile.title,
        url: profile.url,
        online: profile.online,
        verified: profile.verified,
        bullet: profile.bullet,
        blitz: profile.blitz,
        rapid: profile.rapid,
        classical: profile.classical,
        games: profile.games,
        wins: profile.wins,
        losses: profile.losses,
        draws: profile.draws,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChesscomProfileView {
    username: String,
    name: Option<String>,
    title: Option<String>,
    url: Option<String>,
    status: Option<String>,
    followers: Option<u64>,
    rapid: Option<u32>,
    blitz: Option<u32>,
    bullet: Option<u32>,
    daily: Option<u32>,
}

fn chesscom_view(profile: chesscom::Profile) -> ChesscomProfileView {
    ChesscomProfileView {
        username: profile.username,
        name: profile.name,
        title: profile.title,
        url: profile.url,
        status: profile.status,
        followers: profile.followers,
        rapid: profile.rapid,
        blitz: profile.blitz,
        bullet: profile.bullet,
        daily: profile.daily,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResult {
    source: String,
    imported: u32,
    skipped: u32,
    failed: u32,
}

#[tauri::command]
fn account_state(state: State<'_, AppState>) -> Result<AccountState, String> {
    let settings = locked(&state.storage)?.load_settings();
    Ok(AccountState {
        lichess_username: settings.lichess_username,
        chesscom_username: settings.chesscom_username,
        lichess_signed_in: !settings.lichess_token.is_empty(),
    })
}

#[tauri::command]
async fn connect_lichess(
    state: State<'_, AppState>,
    username: String,
    token: String,
) -> Result<LichessProfileView, String> {
    let token = token.trim().to_string();
    let typed = username.trim().to_string();
    let (resolved, token_for_save) = tauri::async_runtime::spawn_blocking(move || {
        let client = LichessClient::new()?;
        let resolved = if token.is_empty() {
            typed
        } else {
            client.account(&token)?
        };
        let profile = client.profile(&resolved)?;
        Ok::<_, String>((profile, token))
    })
    .await
    .map_err(|e| e.to_string())??;

    let storage = locked(&state.storage)?;
    let mut settings = storage.load_settings();
    settings.lichess_username = resolved.username.clone();
    if !token_for_save.is_empty() {
        settings.lichess_token = token_for_save;
    }
    storage
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    Ok(lichess_view(resolved))
}

#[tauri::command]
async fn connect_chesscom(
    state: State<'_, AppState>,
    username: String,
) -> Result<ChesscomProfileView, String> {
    let typed = username.trim().to_string();
    let profile = tauri::async_runtime::spawn_blocking(move || {
        let client = ChesscomClient::new()?;
        client.profile(&typed)
    })
    .await
    .map_err(|e| e.to_string())??;

    let storage = locked(&state.storage)?;
    let mut settings = storage.load_settings();
    settings.chesscom_username = profile.username.clone();
    storage
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    Ok(chesscom_view(profile))
}

#[tauri::command]
fn disconnect_lichess(state: State<'_, AppState>) -> Result<AccountState, String> {
    let storage = locked(&state.storage)?;
    let mut settings = storage.load_settings();
    settings.lichess_username.clear();
    settings.lichess_token.clear();
    storage
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    Ok(AccountState {
        lichess_username: settings.lichess_username,
        chesscom_username: settings.chesscom_username,
        lichess_signed_in: false,
    })
}

#[tauri::command]
fn disconnect_chesscom(state: State<'_, AppState>) -> Result<AccountState, String> {
    let storage = locked(&state.storage)?;
    let mut settings = storage.load_settings();
    settings.chesscom_username.clear();
    storage
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    Ok(AccountState {
        lichess_username: settings.lichess_username,
        chesscom_username: settings.chesscom_username,
        lichess_signed_in: !settings.lichess_token.is_empty(),
    })
}

/// A parsed imported game, the local user's colour and its public URL.
type ImportedRow = (Game, Option<Color>, String);

#[tauri::command]
async fn import_games(state: State<'_, AppState>, source: String) -> Result<ImportResult, String> {
    let settings = locked(&state.storage)?.load_settings();
    let source = source.to_ascii_lowercase();
    let lichess_user = settings.lichess_username.clone();
    let chesscom_user = settings.chesscom_username.clone();
    let kind = source.clone();

    let (games, failed) =
        tauri::async_runtime::spawn_blocking(move || -> Result<(Vec<ImportedRow>, u32), String> {
            let mut out = Vec::new();
            let mut failed = 0u32;
            if kind == "chesscom" {
                if chesscom_user.is_empty() {
                    return Err("Connect a Chess.com account first.".to_string());
                }
                let client = ChesscomClient::new()?;
                for imported in client.recent_games(&chesscom_user, 30)? {
                    match Game::from_pgn(&imported.pgn, GameSource::Imported) {
                        Ok(game) => {
                            let user = if imported.white.eq_ignore_ascii_case(&chesscom_user) {
                                Some(Color::White)
                            } else if imported.black.eq_ignore_ascii_case(&chesscom_user) {
                                Some(Color::Black)
                            } else {
                                None
                            };
                            out.push((game, user, imported.url));
                        }
                        Err(_) => failed += 1,
                    }
                }
            } else {
                if lichess_user.is_empty() {
                    return Err("Connect a Lichess account first.".to_string());
                }
                let client = LichessClient::new()?;
                for imported in client.recent_games(&lichess_user, 20)? {
                    match Game::from_pgn(&imported.pgn, GameSource::Imported) {
                        Ok(game) => {
                            let user = if imported.white.eq_ignore_ascii_case(&lichess_user) {
                                Some(Color::White)
                            } else if imported.black.eq_ignore_ascii_case(&lichess_user) {
                                Some(Color::Black)
                            } else {
                                None
                            };
                            out.push((game, user, imported.url));
                        }
                        Err(_) => failed += 1,
                    }
                }
            }
            Ok((out, failed))
        })
        .await
        .map_err(|e| e.to_string())??;

    let (imported, skipped) = {
        let storage = locked(&state.storage)?;
        let mut imported = 0u32;
        let mut skipped = 0u32;
        for (game, color, url) in games {
            match storage.save_external_game(&game, color, &url) {
                Ok(Some(_)) => imported += 1,
                Ok(None) => skipped += 1,
                Err(_) => skipped += 1,
            }
        }
        (imported, skipped)
    };

    Ok(ImportResult {
        source,
        imported,
        skipped,
        failed,
    })
}

// ---------------------------------------------------------------------------
// Game review
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewRow {
    id: i64,
    white: String,
    black: String,
    result: Option<&'static str>,
    source: String,
    played_at: String,
    plies: u32,
    user_color: Option<&'static str>,
    accuracy_white: Option<f64>,
    accuracy_black: Option<f64>,
}

#[tauri::command]
fn review_games(state: State<'_, AppState>, limit: Option<u32>) -> Result<Vec<ReviewRow>, String> {
    let storage = locked(&state.storage)?;
    let records = storage
        .list_games(limit.unwrap_or(40))
        .map_err(|e| e.to_string())?;
    Ok(records
        .into_iter()
        .map(|record| ReviewRow {
            id: record.id,
            white: record.white,
            black: record.black,
            result: record.result.map(result_name),
            source: record.source,
            played_at: record.played_at,
            plies: record.plies.unwrap_or(0),
            user_color: record.user_color.map(color_name),
            accuracy_white: record.accuracy_white,
            accuracy_black: record.accuracy_black,
        })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewMove {
    ply: usize,
    number: u32,
    side: &'static str,
    san: String,
    uci: String,
    class: String,
    label: &'static str,
    glyph: &'static str,
    accuracy: f64,
    cp_loss: i32,
    eval_cp: i32,
    eval_text: String,
    best: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewView {
    id: i64,
    white: String,
    black: String,
    result: Option<&'static str>,
    user_color: Option<&'static str>,
    source: String,
    acc_white: Option<f64>,
    acc_black: Option<f64>,
    moves: Vec<ReviewMove>,
    fens: Vec<String>,
    counts: BTreeMap<String, u32>,
}

fn review_options() -> SearchOptions {
    SearchOptions {
        limits: SearchLimits {
            depth: 4,
            movetime_ms: Some(90),
            nodes: None,
        },
        style: Style::Balanced,
        randomness_cp: 0,
        random_chance: 0.0,
    }
}

#[tauri::command]
async fn review_game(state: State<'_, AppState>, id: i64) -> Result<ReviewView, String> {
    let record = {
        let storage = locked(&state.storage)?;
        storage
            .list_games(500)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|record| record.id == id)
            .ok_or("That game is no longer in the history.")?
    };

    let review = tauri::async_runtime::spawn_blocking(move || analyze_record(record))
        .await
        .map_err(|e| e.to_string())??;

    if let Ok(storage) = state.storage.lock() {
        let _ = storage.update_accuracy(id, review.acc_white, review.acc_black);
    }
    Ok(review)
}

fn analyze_record(record: GameRecord) -> Result<ReviewView, String> {
    let game = Game::from_pgn(&record.pgn, GameSource::Imported)
        .map_err(|e| format!("Could not read that game: {e}"))?;
    if game.moves.is_empty() {
        return Err("That game has no moves to review.".to_string());
    }

    let options = review_options();
    let mut evaluations = Vec::with_capacity(game.positions.len());
    let mut best_moves: Vec<Option<Move>> = Vec::with_capacity(game.positions.len());
    for position in &game.positions {
        let result = search(position, options);
        evaluations.push(Eval::from_engine(Some(result.score), result.mate_in));
        best_moves.push(result.best_move);
    }

    let mut moves = Vec::with_capacity(game.moves.len());
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut white_accuracy = Vec::new();
    let mut black_accuracy = Vec::new();

    for (index, entry) in game.moves.iter().enumerate() {
        let mover = game.positions[index].side_to_move();
        let before = evaluations[index];
        let after_for_mover = evaluations[index + 1].negate();
        let best_uci = best_moves[index].map(|mv| mv.to_uci());
        let is_best = best_uci.as_deref() == Some(entry.mv.to_uci().as_str());
        let before_material = game.positions[index].material(mover);
        let after_material = game.positions[index + 1].material(mover);
        let sacrifice = (before_material - after_material).max(0);
        let quality = assess_move(before, after_for_mover, is_best, false, Some(sacrifice));

        if mover == Color::White {
            white_accuracy.push(quality.accuracy);
        } else {
            black_accuracy.push(quality.accuracy);
        }
        *counts.entry(snake_case(quality.class.label())).or_insert(0) += 1;

        let white_eval = if mover == Color::White {
            after_for_mover
        } else {
            after_for_mover.negate()
        };
        moves.push(ReviewMove {
            ply: index + 1,
            number: (index / 2 + 1) as u32,
            side: color_name(mover),
            san: entry.san.clone(),
            uci: entry.mv.to_uci(),
            class: snake_case(quality.class.label()),
            label: quality.class.label(),
            glyph: quality.class.glyph(),
            accuracy: quality.accuracy,
            cp_loss: quality.cp_loss,
            eval_cp: white_eval.cp().clamp(-1200, 1200),
            eval_text: white_eval.display_white(),
            best: best_uci,
        });
    }

    let acc_white = if white_accuracy.is_empty() {
        None
    } else {
        Some(white_accuracy.iter().sum::<f64>() / white_accuracy.len() as f64)
    };
    let acc_black = if black_accuracy.is_empty() {
        None
    } else {
        Some(black_accuracy.iter().sum::<f64>() / black_accuracy.len() as f64)
    };

    Ok(ReviewView {
        id: record.id,
        white: record.white,
        black: record.black,
        result: record.result.map(result_name),
        user_color: record.user_color.map(color_name),
        source: record.source,
        acc_white,
        acc_black,
        moves,
        fens: game.positions.iter().map(|p| p.to_fen()).collect(),
        counts,
    })
}

fn snake_case(label: &str) -> String {
    label.to_ascii_lowercase().replace(' ', "_")
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let storage = match app.path().app_data_dir() {
                Ok(dir) => Storage::open_at(&dir).unwrap_or_else(|_| Storage::in_memory()),
                Err(_) => Storage::in_memory(),
            };
            app.manage(AppState {
                storage: Mutex::new(storage),
                session: Mutex::new(None),
                puzzle: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_settings,
            save_app_settings,
            lessons,
            home_state,
            new_bot_game,
            legal_targets,
            play_move,
            bot_move,
            hint,
            undo,
            resign,
            puzzle_new,
            puzzle_targets,
            puzzle_move,
            puzzle_hint,
            account_state,
            connect_lichess,
            connect_chesscom,
            disconnect_lichess,
            disconnect_chesscom,
            import_games,
            review_games,
            review_game
        ])
        .run(tauri::generate_context!())
        .expect("error while running Cleopatra Chess");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_puzzles_parse_and_set_up() {
        let rows = puzzle_rows();
        assert!(rows.len() > 1000, "only {} puzzles parsed", rows.len());
        let session = build_puzzle(&rows[0]).expect("first puzzle should build");
        assert!(!session.line.is_empty());
        assert_eq!(session.line.len() % 2, 1);
        assert_eq!(session.line_san.len(), session.line.len());
    }

    #[test]
    fn review_scores_every_move() {
        let mut game = Game::new_standard("White", "Black", GameSource::Local);
        for uci in ["e2e4", "e7e5", "g1f3", "b8c6"] {
            game.play_uci(uci).unwrap();
        }
        let record = GameRecord {
            id: 7,
            white: "White".into(),
            black: "Black".into(),
            result: Some(GameResult::Draw),
            reason: None,
            pgn: game.pgn(),
            source: "Local game".into(),
            played_at: String::new(),
            accuracy_white: None,
            accuracy_black: None,
            user_color: Some(Color::White),
            plies: Some(4),
            white_elo: None,
            black_elo: None,
        };
        let review = analyze_record(record).expect("review should run");
        assert_eq!(review.moves.len(), 4);
        assert_eq!(review.fens.len(), 5);
        assert!(review.acc_white.is_some() && review.acc_black.is_some());
        assert_eq!(review.counts.values().sum::<u32>(), 4);
    }
}
