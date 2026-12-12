//! Application shell: state, navigation, workers and page dispatch.

use crate::assets::Assets;
use crate::game::GameSource;

use crate::pages::analysis::AnalysisState;
use crate::pages::endgames::EndgamesState;
use crate::pages::history::HistoryState;
use crate::pages::learn::LearnState;
use crate::pages::online::OnlineState;
use crate::pages::openings::OpeningsState;
use crate::pages::play::PlayState;
use crate::pages::profile::ProfileState;
use crate::pages::puzzles::PuzzlesState;
use crate::sound::SoundPlayer;
use crate::storage::Storage;
use crate::theme::{self, Palette};
use crate::worker::{EngineService, Request, Response};
use chess_core::Color;
use egui::{Align2, CornerRadius, FontId, Rect, Sense, Stroke, Vec2};
use std::time::{Duration, Instant};

/// Toast animation: fade in over ENTER_TOAST using the enter curve, then a
/// brief linear fade out over EXIT_TOAST once the message expires.
const ENTER_TOAST: Duration = Duration::from_millis(220);
const EXIT_TOAST: Duration = Duration::from_millis(150);
/// How far (px) the toast starts below its resting position while the
/// enter animation has not finished.
const TOAST_SLIDE: f32 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Home,
    Play,
    Bots,
    Analysis,
    Openings,
    Endgames,
    Puzzles,
    Learn,
    History,
    Profile,
    Settings,
}

impl Nav {
    pub fn label(self) -> &'static str {
        match self {
            Nav::Home => "Home",
            Nav::Play => "Play",
            Nav::Bots => "Play Bots",
            Nav::Analysis => "Analysis",
            Nav::Openings => "Opening Trainer",
            Nav::Endgames => "Endgame Trainer",
            Nav::Puzzles => "Puzzles",
            Nav::Learn => "Learn Chess",
            Nav::History => "Game History",
            Nav::Profile => "Profile",
            Nav::Settings => "Settings",
        }
    }

    /// Debug helper for `CLEOPATRA_START_NAV`.
    pub fn from_key(key: &str) -> Option<Nav> {
        Some(match key.to_ascii_lowercase().as_str() {
            "home" => Nav::Home,
            "play" => Nav::Play,
            "bots" => Nav::Bots,
            "analysis" => Nav::Analysis,
            "openings" => Nav::Openings,
            "endgames" => Nav::Endgames,
            "puzzles" => Nav::Puzzles,
            "learn" => Nav::Learn,
            "history" => Nav::History,
            "profile" => Nav::Profile,
            "settings" => Nav::Settings,
            _ => return None,
        })
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Nav::Home => "Your training dashboard",
            Nav::Play => "A board, a clock and a game",
            Nav::Bots => "Challenge the Cleopatra Engine",
            Nav::Analysis => "Review a game move by move",
            Nav::Openings => "Learn named opening lines",
            Nav::Endgames => "Practise theoretical endings",
            Nav::Puzzles => "Tactics from bundled positions",
            Nav::Learn => "Lessons from the basics up",
            Nav::History => "Every game saved on this device",
            Nav::Profile => "Local identity, Lichess and Chess.com accounts",
            Nav::Settings => "Appearance, board and engine",
        }
    }
}

pub struct Toast {
    pub text: String,
    pub until: Instant,
    pub at: Instant,
    pub error: bool,
}

pub struct ChessApp {
    pub settings: crate::storage::Settings,
    pub storage: Storage,
    pub storage_error: Option<String>,
    pub assets: Assets,
    pub asset_errors: Vec<String>,
    pub engine: EngineService,
    pub sound: SoundPlayer,
    pub nav: Nav,
    pub palette: Palette,
    pub theme: crate::theme::Theme,
    pub play: PlayState,
    pub analysis: AnalysisState,
    pub openings: OpeningsState,
    pub endgames: EndgamesState,
    pub puzzles: PuzzlesState,
    pub learn: LearnState,
    pub history: HistoryState,
    pub profile: ProfileState,
    pub online: OnlineState,
    pub lichess_play: crate::lichess_play::PlayState,
    pub engine_status: String,
    pub stockfish_available: bool,
    pub toast: Option<Toast>,
    next_request: u64,
    pub confirm_delete: Option<i64>,
    /// Top-bar search query.
    pub search: String,
    pub search_anchor: Option<Rect>,
    pub show_notifications: bool,
    pub show_help: bool,
    // Debug screenshot capture (env CLEOPATRA_SCREENSHOT).
    pub screenshot_path: Option<std::path::PathBuf>,
    pub screenshot_done: bool,
    screenshot_started: Option<Instant>,
}

impl ChessApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let data_dir = directories::ProjectDirs::from("org", "Cleopatra", "CleopatraChess")
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let (storage, storage_error) = match Storage::open_at(&data_dir) {
            Ok(storage) => (storage, None),
            Err(err) => {
                let fallback = Storage::in_memory();
                (
                    fallback,
                    Some(format!(
                        "Could not open the game database: {err}. Games will not be saved."
                    )),
                )
            }
        };
        let mut settings = storage.load_settings();
        // Test hook: CLEOPATRA_THEME=<name> forces a theme for screenshots.
        if let Ok(key) = std::env::var("CLEOPATRA_THEME") {
            if let Some(kind) = crate::theme::ThemeKind::from_key(key.trim()) {
                settings.theme = kind;
            }
        }
        let theme = crate::theme::theme_for(settings.theme).with_board(settings.board_theme);
        theme::apply(
            &cc.egui_ctx,
            settings.theme,
            settings.board_theme,
            settings.scale,
        );
        let assets = Assets::new(&cc.egui_ctx);
        let asset_errors = assets.load_errors.clone();
        let engine = EngineService::spawn();
        engine.send(Request::Configure {
            stockfish: settings
                .stockfish_path
                .clone()
                .map(std::path::PathBuf::from),
            threads: settings.engine_threads,
            hash_mb: settings.engine_hash_mb,
        });
        let play = PlayState::new(&settings);
        let analysis = AnalysisState::new();
        let puzzles = PuzzlesState::load();
        let openings = OpeningsState::new();
        // Indexing the 3,800-line ECO book takes ~1.5 s. Build it on a worker
        // thread so the window appears immediately; pages that need it show a
        // short "indexing" state until it is ready.
        std::thread::spawn(|| {
            let _ = chess_core::openings::book();
        });
        let endgames = EndgamesState::new();
        let learn = LearnState::new();
        let history = HistoryState::new();
        let profile = ProfileState::new(&settings);
        let online = OnlineState::new(&settings);
        let lichess_play = crate::lichess_play::PlayState::new();
        let palette = theme.palette();
        let mut app = Self {
            settings,
            storage,
            storage_error,
            assets,
            asset_errors,
            engine,
            sound: SoundPlayer::new(),
            nav: std::env::var("CLEOPATRA_START_NAV")
                .ok()
                .and_then(|key| Nav::from_key(&key))
                .unwrap_or(Nav::Home),
            palette,
            theme,
            play,
            analysis,
            openings,
            endgames,
            puzzles,
            learn,
            history,
            profile,
            online,
            lichess_play,
            engine_status: "Built-in engine ready".to_string(),
            stockfish_available: false,
            toast: None,
            next_request: 1,
            confirm_delete: None,
            search: String::new(),
            search_anchor: None,
            show_notifications: false,
            show_help: false,
            screenshot_path: std::env::var("CLEOPATRA_SCREENSHOT")
                .ok()
                .map(std::path::PathBuf::from),
            screenshot_done: false,
            screenshot_started: None,
        };
        app.refresh_history();
        app
    }

    pub fn request_id(&mut self) -> u64 {
        self.next_request += 1;
        self.next_request
    }

    pub fn use_stockfish(&self) -> bool {
        self.settings.prefer_stockfish && self.stockfish_available
    }

    pub fn configure_engine(&self) {
        self.engine.send(Request::Configure {
            stockfish: self
                .settings
                .stockfish_path
                .clone()
                .map(std::path::PathBuf::from),
            threads: self.settings.engine_threads,
            hash_mb: self.settings.engine_hash_mb,
        });
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast {
            text: text.into(),
            until: Instant::now() + Duration::from_secs(4),
            at: Instant::now(),
            error: false,
        });
    }

    pub fn notify_error(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast {
            text: text.into(),
            until: Instant::now() + Duration::from_secs(7),
            at: Instant::now(),
            error: true,
        });
    }

    pub fn save_settings(&mut self) {
        if let Err(err) = self.storage.save_settings(&self.settings) {
            self.notify_error(format!("Could not save settings: {err}"));
        }
    }

    pub fn refresh_history(&mut self) {
        match self.storage.list_games(200) {
            Ok(games) => self.history.games = games,
            Err(err) => self.notify_error(format!("Could not read game history: {err}")),
        }
    }

    pub fn play_sound(&self, sound: crate::sound::Sound) {
        if self.settings.sound {
            self.sound.play(sound);
        }
    }

    /// Save the current play game when it has ended or the user asks.
    pub fn save_play_game(&mut self, force: bool) -> bool {
        if self.play.saved_id.is_some() && !force {
            return false;
        }
        if self.play.game.moves.is_empty() {
            if force {
                self.notify_error("There are no moves to save yet.");
            }
            return false;
        }
        let user_color = self.play.user_color();
        let acc = (self.play.accuracy_white, self.play.accuracy_black);
        match self
            .storage
            .save_game(&self.play.game, user_color, acc.0, acc.1)
        {
            Ok(id) => {
                self.play.saved_id = Some(id);
                self.play.saved_ply = self.play.game.moves.len();
                self.refresh_history();
                true
            }
            Err(err) => {
                self.notify_error(format!("Could not save the game: {err}"));
                false
            }
        }
    }

    pub fn start_local_game(&mut self) {
        self.play = PlayState::new(&self.settings);
        self.play.game =
            crate::game::Game::new_standard(&self.settings.username, "Opponent", GameSource::Local);
        self.play.flipped = false;
    }

    pub fn start_bot_game(&mut self, level: cleopatra_engine::Level, user_color: Color) {
        let bot_name = format!("Cleopatra Engine ({})", level_label(level));
        let (white, black) = if user_color == Color::White {
            (self.settings.username.clone(), bot_name)
        } else {
            (bot_name, self.settings.username.clone())
        };
        self.play = PlayState::new(&self.settings);
        self.play.game = crate::game::Game::new_standard(&white, &black, GameSource::Bot);
        self.play.bot_color = Some(user_color.opposite());
        self.play.bot_level = level;
        self.play.flipped = user_color == Color::Black;
        self.play.user_color_override = Some(user_color);
        self.engine.cancel_current();
    }

    pub fn respond_to_engine(&mut self, response: Response) {
        match response {
            Response::Configured { stockfish, error } => {
                self.stockfish_available = stockfish.is_some();
                self.engine_status = match &stockfish {
                    Some(name) => format!("{name} · UCI"),
                    None => "Built-in engine ready".to_string(),
                };
                if let Some(error) = error {
                    self.notify_error(format!("Stockfish: {error}"));
                }
            }
            Response::BestMove {
                id,
                best_uci,
                eval,
                depth,
                nodes,
                time_ms,
                pv,
            } => {
                let point = crate::worker::EvalPoint {
                    eval,
                    best: best_uci.clone(),
                    depth,
                    nodes,
                    time_ms,
                    pv,
                };
                if self
                    .analysis
                    .practise
                    .as_ref()
                    .is_some_and(|practise| practise.request == Some(id))
                {
                    self.analysis.practise_on_best(best_uci.clone());
                }
                if self.play.bot_request == Some(id) {
                    self.play.bot_request = None;
                    self.play.bot_thinking = false;
                    self.play.last_engine = Some(point);
                    if let Some(uci) = best_uci {
                        if let Ok(mv) = self.play.game.play_uci(&uci) {
                            let _ = mv;
                            self.after_play_move();
                        } else {
                            self.notify_error(
                                "The engine returned an illegal move; it has been ignored.",
                            );
                        }
                    } else {
                        self.notify("The engine has no legal moves.");
                    }
                } else if self.endgames.pending == Some(id) {
                    self.endgames.apply_engine_move(best_uci.as_deref());
                }
            }
            Response::Progress {
                id,
                index,
                total,
                point,
            } => {
                if self.analysis.running == Some(id) {
                    self.analysis.progress = Some((index + 1, total));
                    if self.analysis.points.len() <= index {
                        self.analysis.points.resize(index + 1, None);
                    }
                    self.analysis.points[index] = Some(point);
                }
            }
            Response::Done {
                id,
                points,
                elapsed_ms,
            } => {
                if self.analysis.running == Some(id) {
                    self.analysis.running = None;
                    self.analysis.progress = None;
                    self.analysis.finish(points, elapsed_ms);
                }
            }
            Response::Error { id, message } => {
                if self.play.bot_request == Some(id) {
                    self.play.bot_request = None;
                    self.play.bot_thinking = false;
                }
                if self.analysis.running == Some(id) {
                    self.analysis.running = None;
                    self.analysis.progress = None;
                    self.analysis.error = Some(message.clone());
                }
                if self.endgames.pending == Some(id) {
                    self.endgames.pending = None;
                    self.endgames.error = Some(message.clone());
                }
                self.notify_error(message);
            }
            Response::Probed { name, error } => {
                if let Some(name) = name {
                    self.notify(format!("{name} answered the UCI handshake."));
                } else if let Some(error) = error {
                    self.notify_error(format!("Stockfish test failed: {error}"));
                }
            }
        }
    }

    pub fn after_play_move(&mut self) {
        self.play.selected = None;
        self.play.pending_promotion = None;
        let pos = self.play.game.position().clone();
        let last = self.play.game.last_move();
        if pos.is_check() {
            self.play_sound(crate::sound::Sound::Check);
            if pos.legal_moves().is_empty() {
                self.play_sound(crate::sound::Sound::GameEnd);
            }
        } else if let Some(mv) = last {
            if mv.is_castle() {
                self.play_sound(crate::sound::Sound::Castle);
            } else if mv.is_capture() {
                self.play_sound(crate::sound::Sound::Capture);
            } else {
                self.play_sound(crate::sound::Sound::Move);
            }
        }
        if self.play.game.outcome().is_some() {
            self.play_sound(crate::sound::Sound::GameEnd);
            self.play.bot_thinking = false;
            self.engine.cancel_current();
            self.save_play_game(false);
        }
    }

    pub fn maybe_start_bot(&mut self) {
        let Some(bot) = self.play.bot_color else {
            return;
        };
        if !self.play.game.is_at_end()
            || self.play.bot_thinking
            || self.play.bot_request.is_some()
            || self.play.game.outcome().is_some()
        {
            return;
        }
        if self.play.game.position().side_to_move() != bot {
            return;
        }
        let id = self.request_id();
        self.play.bot_request = Some(id);
        self.play.bot_thinking = true;
        self.engine.send(Request::BestMove {
            id,
            fen: self.play.game.position().to_fen(),
            use_stockfish: self.use_stockfish(),
            level: self.play.bot_level,
        });
    }

    pub fn navigate(&mut self, nav: Nav) {
        if nav != self.nav {
            self.nav = nav;
            if nav == Nav::History {
                self.refresh_history();
            }
            if nav == Nav::Profile {
                self.profile.username_edit = self.settings.username.clone();
            }
        }
    }
}

impl eframe::App for ChessApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Advance the theme lerp (200 ms) and refresh the palette.
        crate::theme::apply_theme(ctx, &self.theme);
        self.palette = crate::theme::resolved_theme().palette();
        while let Some(response) = self.engine.try_recv() {
            self.respond_to_engine(response);
        }
        self.poll_online(ctx);
        self.respond_to_chesscom();
        self.respond_to_lichess();
        self.respond_to_lichess_play();
        self.maybe_start_bot();
        self.maybe_start_endgame();

        // Keyboard shortcuts for browsing.
        ctx.input(|i| {
            if self.nav == Nav::Analysis {
                if i.key_pressed(egui::Key::ArrowLeft) {
                    self.analysis.game.back();
                }
                if i.key_pressed(egui::Key::ArrowRight) {
                    self.analysis.game.forward();
                }
                if i.key_pressed(egui::Key::Home) {
                    self.analysis.game.first();
                }
                if i.key_pressed(egui::Key::End) {
                    self.analysis.game.last();
                }
                if i.key_pressed(egui::Key::F) {
                    self.analysis.flipped = !self.analysis.flipped;
                }
            } else {
                if i.key_pressed(egui::Key::ArrowLeft) {
                    self.play.game.back();
                }
                if i.key_pressed(egui::Key::ArrowRight) {
                    self.play.game.forward();
                }
                if i.key_pressed(egui::Key::Home) {
                    self.play.game.first();
                }
                if i.key_pressed(egui::Key::End) {
                    self.play.game.last();
                }
            }
            if i.key_pressed(egui::Key::Escape) {
                self.play.selected = None;
                self.play.pending_promotion = None;
            }
        });

        if let Some(toast) = &self.toast {
            // Keep the toast in state until its exit fade has played.
            if Instant::now() > toast.until + EXIT_TOAST {
                self.toast = None;
            }
        }
        if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // Chrome first: the rail owns the full height, the top bar spans the
        // rest, and the page column scrolls inside what is left.
        let compact = crate::shell::is_compact(ctx.screen_rect().width());
        let c = self.chrome_colors();
        egui::SidePanel::left("nav-rail")
            .resizable(false)
            .exact_width(if compact {
                crate::shell::SIDEBAR_COMPACT_W
            } else {
                crate::shell::SIDEBAR_W
            })
            .frame(egui::Frame::NONE.fill(c.side))
            .show(ctx, |ui| self.sidebar(ui, compact));
        egui::TopBottomPanel::top("top-bar")
            .exact_height(crate::shell::TOPBAR_H)
            .frame(egui::Frame::NONE.fill(c.win))
            .show(ctx, |ui| self.top_bar(ui, compact));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(c.win))
            .show(ctx, |ui| self.page_body(ui));

        self.search_popup(ctx);
        self.notifications_popup(ctx);
        self.help_popup(ctx);
        self.toast_ui(ctx);

        // Debug screenshot capture (env CLEOPATRA_SCREENSHOT).
        if let Some(path) = self.screenshot_path.clone() {
            if !self.screenshot_done {
                // Keep animating so the capture fires at a predictable moment,
                // after the window manager has had time to place the window.
                let started = *self.screenshot_started.get_or_insert_with(Instant::now);
                ctx.request_repaint();
                if started.elapsed() >= Duration::from_millis(2500) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                        egui::UserData::default(),
                    ));
                    self.screenshot_done = true;
                }
            } else {
                let mut saved = false;
                ctx.input(|i| {
                    for e in &i.events {
                        if let egui::Event::Screenshot { image, .. } = e {
                            let w = image.size[0];
                            let h = image.size[1];
                            let mut rgba = image::RgbaImage::new(w as u32, h as u32);
                            for y in 0..h {
                                for x in 0..w {
                                    let c = image.pixels[y * w + x];
                                    rgba.put_pixel(
                                        x as u32,
                                        y as u32,
                                        image::Rgba([c.r(), c.g(), c.b(), c.a()]),
                                    );
                                }
                            }
                            if let Err(e) = rgba.save(&path) {
                                eprintln!("screenshot save failed: {e}");
                            } else {
                                eprintln!("screenshot saved: {}", path.display());
                                saved = true;
                            }
                        }
                    }
                });
                if saved && std::env::var("CLEOPATRA_EXIT_AFTER_SCREENSHOT").is_ok() {
                    std::process::exit(0);
                }
            }
        }
    }
}

impl ChessApp {
    /// The scrolling page column: header, alerts and the page content. The
    /// column is capped so text does not stretch across an ultra-wide window.
    fn page_body(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt(("page", self.nav as usize))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail = ui.available_width();
                let inner = (avail - 56.0).clamp(240.0, 1120.0);
                let gutter = ((avail - inner) * 0.5).max(28.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(gutter);
                    ui.vertical(|ui| {
                        ui.set_width(inner);
                        ui.add_space(26.0);
                        self.page_header(ui);
                        self.banners(ui);
                        self.page_content(ui);
                        ui.add_space(40.0);
                    });
                });
            });
    }

    fn page_content(&mut self, ui: &mut egui::Ui) {
        match self.nav {
            Nav::Home => self.home_page(ui),
            Nav::Play => self.play_page(ui),
            Nav::Bots => self.bots_page(ui),
            Nav::Analysis => self.analysis_page(ui),
            Nav::Openings => self.openings_page(ui),
            Nav::Endgames => self.endgames_page(ui),
            Nav::Puzzles => self.puzzles_page(ui),
            Nav::Learn => self.learn_page(ui),
            Nav::History => self.history_page(ui),
            Nav::Profile => self.profile_page(ui),
            Nav::Settings => self.settings_page(ui),
        }
    }

    fn page_header(&mut self, ui: &mut egui::Ui) {
        ui.label(theme::display(self.nav.label(), 28.0).color(self.palette.text));
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(self.nav.subtitle())
                .size(13.0)
                .color(self.palette.text_faint),
        );
        ui.add_space(14.0);
        theme::divider(ui, self.palette);
        ui.add_space(18.0);
    }

    fn banners(&mut self, ui: &mut egui::Ui) {
        let mut messages: Vec<(String, egui::Color32)> = Vec::new();
        if let Some(error) = self.storage_error.clone() {
            messages.push((error, self.palette.danger));
        }
        if !self.asset_errors.is_empty() {
            messages.push((
                format!(
                    "Some bundled piece images could not be decoded ({}). The board falls back to the Chessnut set.",
                    self.asset_errors.join("; ")
                ),
                self.palette.danger,
            ));
        }
        if messages.is_empty() {
            return;
        }
        for (text, color) in messages {
            egui::Frame::NONE
                .fill(self.palette.input)
                .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.55)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width() - 24.0);
                    ui.label(egui::RichText::new(text).color(color).size(12.0));
                });
            ui.add_space(8.0);
        }
        ui.add_space(4.0);
    }

    /// Search, help, notifications and the account chip.
    fn search_popup(&mut self, ctx: &egui::Context) {
        if self.search.trim().is_empty() {
            return;
        }
        let Some(anchor) = self.search_anchor else {
            return;
        };
        let query = self.search.to_lowercase();
        let mut hits: Vec<Nav> = ALL_NAV
            .iter()
            .copied()
            .filter(|nav| nav.label().to_lowercase().contains(&query))
            .collect();
        if hits.is_empty() {
            hits = ALL_NAV
                .iter()
                .copied()
                .filter(|nav| nav.subtitle().to_lowercase().contains(&query))
                .collect();
        }
        let mut navigate = None;
        egui::Area::new("search-results".into())
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(anchor.left(), anchor.bottom() + 6.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(self.palette.card)
                    .stroke(Stroke::new(1.0_f32, self.palette.border))
                    .corner_radius(CornerRadius::same(theme::RADIUS_CARD))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(anchor.width());
                        if hits.is_empty() {
                            ui.label(
                                egui::RichText::new("No page matches that search")
                                    .size(12.0)
                                    .color(self.palette.text_faint),
                            );
                        }
                        for nav in hits.iter().copied() {
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 30.0),
                                Sense::click(),
                            );
                            if response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    self.palette.card_hover,
                                );
                            }
                            ui.painter().text(
                                egui::pos2(rect.left() + 8.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                nav.label(),
                                FontId::proportional(12.5),
                                self.palette.text,
                            );
                            if response.clicked() {
                                navigate = Some(nav);
                            }
                        }
                    });
            });
        if let Some(nav) = navigate {
            self.navigate(nav);
            self.search.clear();
        } else if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            if let Some(nav) = hits.first().copied() {
                self.navigate(nav);
                self.search.clear();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.search.clear();
        }
    }

    fn notifications_popup(&mut self, ctx: &egui::Context) {
        if !self.show_notifications {
            return;
        }
        let Some(anchor) = self.search_anchor else {
            return;
        };
        let mut close = false;
        let right = ctx.screen_rect().right() - 24.0;
        egui::Area::new("notifications".into())
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(right - 320.0, anchor.bottom() + 8.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(self.palette.card)
                    .stroke(Stroke::new(1.0_f32, self.palette.border))
                    .corner_radius(CornerRadius::same(theme::RADIUS_CARD))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(300.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Notifications")
                                    .size(13.0)
                                    .strong()
                                    .color(self.palette.text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if theme::ghost(ui, self.palette, "Close").clicked() {
                                        close = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);
                        theme::divider(ui, self.palette);
                        ui.add_space(6.0);
                        let mut any = false;
                        if let Some(error) = &self.storage_error {
                            any = true;
                            ui.label(
                                egui::RichText::new(error)
                                    .size(12.0)
                                    .color(self.palette.danger),
                            );
                        }
                        if let Some(toast) = &self.toast {
                            any = true;
                            ui.label(egui::RichText::new(toast.text.clone()).size(12.0).color(
                                if toast.error {
                                    self.palette.danger
                                } else {
                                    self.palette.text_dim
                                },
                            ));
                        }
                        if !self.asset_errors.is_empty() {
                            any = true;
                            ui.label(
                                egui::RichText::new("Some bundled piece images failed to decode.")
                                    .size(12.0)
                                    .color(self.palette.warning),
                            );
                        }
                        ui.label(
                            egui::RichText::new(format!("Engine · {}", self.engine_status))
                                .size(12.0)
                                .color(self.palette.text_dim),
                        );
                        if !any {
                            ui.label(
                                egui::RichText::new("Nothing needs your attention.")
                                    .size(12.0)
                                    .color(self.palette.text_faint),
                            );
                        }
                    });
            });
        if close {
            self.show_notifications = false;
        }
    }

    fn help_popup(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let Some(anchor) = self.search_anchor else {
            return;
        };
        let mut close = false;
        let right = ctx.screen_rect().right() - 24.0;
        egui::Area::new("help".into())
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(right - 340.0, anchor.bottom() + 8.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(self.palette.card)
                    .stroke(Stroke::new(1.0_f32, self.palette.border))
                    .corner_radius(CornerRadius::same(theme::RADIUS_CARD))
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(320.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Keyboard")
                                    .size(13.0)
                                    .strong()
                                    .color(self.palette.text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if theme::ghost(ui, self.palette, "Close").clicked() {
                                        close = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);
                        for (keys, action) in [
                            ("← / →", "Previous / next move"),
                            ("Home / End", "Start / end of the game"),
                            ("Esc", "Clear the selection"),
                            ("Ctrl+F", "Focus the search field"),
                            ("F", "Flip the board (analysis)"),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(keys)
                                        .size(11.5)
                                        .monospace()
                                        .color(self.palette.gold),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(action)
                                                .size(12.0)
                                                .color(self.palette.text_dim),
                                        );
                                    },
                                );
                            });
                        }
                        ui.add_space(8.0);
                        theme::divider(ui, self.palette);
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(
                                "Cleopatra Chess runs entirely on this machine. Nothing is uploaded.",
                            )
                            .size(11.5)
                            .color(self.palette.text_faint),
                        );
                    });
            });
        if close {
            self.show_help = false;
        }
    }

    pub fn apply_theme(&mut self, ctx: &egui::Context) {
        theme::apply(
            ctx,
            self.settings.theme,
            self.settings.board_theme,
            self.settings.scale,
        );
        self.theme =
            crate::theme::theme_for(self.settings.theme).with_board(self.settings.board_theme);
        self.palette = self.theme.palette();
        self.save_settings();
    }

    fn toast_ui(&self, ctx: &egui::Context) {
        let Some(toast) = &self.toast else { return };
        // Enter: slide up and fade in over ENTER_TOAST (enter curve). Once
        // the message expires, a brief linear fade out over EXIT_TOAST.
        let now = Instant::now();
        let at = toast.at;
        let until = toast.until;
        let enter_t = ((now - at).as_secs_f64() / ENTER_TOAST.as_secs_f64()).clamp(0.0, 1.0);
        let alpha_in = crate::anim::ease_enter(enter_t as f32);
        let alpha = if now < until {
            alpha_in
        } else {
            let t =
                (((now - until).as_secs_f64() / EXIT_TOAST.as_secs_f64()) as f32).clamp(0.0, 1.0);
            1.0 - t
        };
        if alpha <= 0.0 {
            return;
        }
        // Slide: the toast starts below its resting position while the
        // enter animation has not finished.
        let slide = (1.0 - alpha_in) * TOAST_SLIDE;
        let offset = Vec2::new(0.0, -24.0 + slide);
        let color = if toast.error {
            self.palette.danger
        } else {
            self.palette.teal
        };
        egui::Area::new("toast".into())
            .anchor(egui::Align2::CENTER_BOTTOM, offset)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(crate::anim::fade_color(self.palette.card, alpha))
                    .stroke(Stroke::new(1.0_f32, crate::anim::fade_color(color, alpha)))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&toast.text)
                                .color(crate::anim::fade_color(self.palette.text, alpha)),
                        );
                    });
            });
    }
}

/// Every destination, in sidebar order. Used by the search field.
pub const ALL_NAV: [Nav; 11] = [
    Nav::Home,
    Nav::Play,
    Nav::Bots,
    Nav::Puzzles,
    Nav::Analysis,
    Nav::Learn,
    Nav::Openings,
    Nav::Endgames,
    Nav::History,
    Nav::Profile,
    Nav::Settings,
];

pub fn truncate_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn level_label(level: cleopatra_engine::Level) -> &'static str {
    match level {
        cleopatra_engine::Level::Beginner => "Beginner",
        cleopatra_engine::Level::Intermediate => "Intermediate",
        cleopatra_engine::Level::Advanced => "Advanced",
        cleopatra_engine::Level::Expert => "Expert",
    }
}

pub fn level_from_label(label: &str) -> cleopatra_engine::Level {
    match label {
        "Beginner" => cleopatra_engine::Level::Beginner,
        "Advanced" => cleopatra_engine::Level::Advanced,
        "Expert" => cleopatra_engine::Level::Expert,
        _ => cleopatra_engine::Level::Intermediate,
    }
}

pub fn stockfish_path_status(path: &Option<String>) -> String {
    match path {
        None => "Not configured".to_string(),
        Some(path) => {
            let p = std::path::Path::new(path);
            if p.is_file() {
                format!("Found: {}", p.display())
            } else {
                format!("Not found: {}", p.display())
            }
        }
    }
}
