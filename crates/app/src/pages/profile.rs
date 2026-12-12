//! Local profile and the read-only Chess.com import.

use chess_core::Color;
use egui::{Align, Layout, RichText, Sense, Vec2};

use crate::app::ChessApp;
use crate::chesscom::{ChesscomService, ImportedGame, Profile, Request, Response};
use crate::game::GameSource;
use crate::lichess::{self, LichessGame, LichessProfile, LichessService};
use crate::lichess_oauth::{self, Outcome, PendingLogin};

pub struct ProfileState {
    pub username_edit: String,
    pub chesscom_username: String,
    pub lichess: LichessState,
    pub service: ChesscomService,
    pub request_id: u64,
    pub active_request: Option<u64>,
    pub profile: Option<Profile>,
    pub games: Vec<ImportedGame>,
    pub loading: bool,
    pub error: Option<String>,
    pub imported_note: Option<String>,
}

impl ProfileState {
    pub fn new(settings: &crate::storage::Settings) -> Self {
        Self {
            username_edit: settings.username.clone(),
            chesscom_username: String::new(),
            lichess: LichessState::new(settings),
            service: ChesscomService::spawn(),
            request_id: 0,
            active_request: None,
            profile: None,
            games: Vec::new(),
            loading: false,
            error: None,
            imported_note: None,
        }
    }

    pub fn begin_connect(&mut self) {
        let username = self.chesscom_username.trim().to_string();
        if username.is_empty() {
            self.error = Some("Enter a Chess.com username first.".to_string());
            return;
        }
        self.request_id += 1;
        let id = self.request_id;
        self.active_request = Some(id);
        self.loading = true;
        self.error = None;
        self.profile = None;
        self.games.clear();
        self.imported_note = None;
        self.service.send(Request::Profile {
            id,
            username: username.clone(),
        });
        self.service.send(Request::Games {
            id,
            username,
            limit: 20,
        });
    }
}

/// The Lichess account mirrored on this page: public profile, ratings and the
/// most recent games. The token is optional, verifies ownership, and lives in
/// memory only.
pub struct LichessState {
    pub username: String,
    pub token: String,
    pub service: LichessService,
    pub request_id: u64,
    pub active_request: Option<u64>,
    pub profile: Option<LichessProfile>,
    pub games: Vec<LichessGame>,
    pub loading: bool,
    pub error: Option<String>,
    pub note: Option<String>,
    /// Fetch the saved account the first time the page opens this session.
    pub auto_load: bool,
    /// A stored OAuth token from "Sign in with Lichess".
    pub signed_in: bool,
    /// Set while the browser sign-in is in flight.
    pub pending_login: Option<PendingLogin>,
}

impl LichessState {
    pub fn new(settings: &crate::storage::Settings) -> Self {
        Self {
            username: settings.lichess_username.clone(),
            token: String::new(),
            service: LichessService::spawn(),
            request_id: 0,
            active_request: None,
            profile: None,
            games: Vec::new(),
            loading: false,
            error: None,
            note: None,
            auto_load: !settings.lichess_username.is_empty(),
            signed_in: !settings.lichess_token.is_empty(),
            pending_login: None,
        }
    }

    /// Connect with a username, or with a token when one was pasted: the token
    /// is checked first and the username comes from the account it belongs to.
    pub fn begin_connect(&mut self) {
        let username = self.username.trim().to_string();
        let token = self.token.trim().to_string();
        if username.is_empty() && token.is_empty() {
            self.error = Some("Enter a Lichess username first.".to_string());
            return;
        }
        self.request_id += 1;
        let id = self.request_id;
        self.active_request = Some(id);
        self.loading = true;
        self.error = None;
        self.profile = None;
        self.games.clear();
        self.note = None;
        if token.is_empty() {
            self.service.send(lichess::Request::Profile {
                id,
                username: username.clone(),
            });
            self.service.send(lichess::Request::Games {
                id,
                username,
                limit: 20,
            });
        } else {
            self.service.send(lichess::Request::Verify { id, token });
        }
    }
}

impl ChessApp {
    pub fn respond_to_chesscom(&mut self) {
        while let Some(response) = self.profile.service.try_recv() {
            match response {
                Response::Profile { id, profile } => {
                    if self.profile.active_request != Some(id) {
                        continue;
                    }
                    self.profile.loading = false;
                    self.profile.error = None;
                    self.profile.profile = Some(profile);
                }
                Response::Games { id, games } => {
                    if self.profile.active_request != Some(id) {
                        continue;
                    }
                    self.profile.loading = false;
                    self.profile.games = games;
                }
                Response::Error { id, message } => {
                    if self.profile.active_request != Some(id) {
                        continue;
                    }
                    self.profile.loading = false;
                    self.profile.error = Some(message.clone());
                    self.notify_error(message);
                }
            }
        }
    }

    pub fn respond_to_lichess(&mut self) {
        // The browser sign-in runs on its own thread; pick the result up here.
        if let Some(outcome) = self
            .profile
            .lichess
            .pending_login
            .as_ref()
            .and_then(|login| login.rx.try_recv().ok())
        {
            self.profile.lichess.pending_login = None;
            match outcome {
                Outcome::SignedIn { token, username } => {
                    self.settings.lichess_token = token;
                    self.settings.lichess_username = username.clone();
                    self.save_settings();
                    self.profile.lichess.signed_in = true;
                    self.profile.lichess.username = username.clone();
                    self.profile.lichess.error = None;
                    self.profile.lichess.begin_connect();
                    self.notify(format!("Signed in to Lichess as {username}."));
                }
                Outcome::Failed(message) => {
                    self.profile.lichess.error = Some(message.clone());
                    self.notify_error(message);
                }
            }
        }
        while let Some(response) = self.profile.lichess.service.try_recv() {
            match response {
                lichess::Response::Verified { id, username } => {
                    if self.profile.lichess.active_request != Some(id) {
                        continue;
                    }
                    self.profile.lichess.username = username.clone();
                    self.profile.lichess.service.send(lichess::Request::Profile {
                        id,
                        username: username.clone(),
                    });
                    self.profile.lichess.service.send(lichess::Request::Games {
                        id,
                        username,
                        limit: 20,
                    });
                }
                lichess::Response::Profile { id, profile } => {
                    if self.profile.lichess.active_request != Some(id) {
                        continue;
                    }
                    if self.settings.lichess_username != profile.username {
                        self.settings.lichess_username = profile.username.clone();
                        self.save_settings();
                    }
                    self.profile.lichess.error = None;
                    self.profile.lichess.profile = Some(profile);
                }
                lichess::Response::Games { id, games } => {
                    if self.profile.lichess.active_request != Some(id) {
                        continue;
                    }
                    self.profile.lichess.loading = false;
                    self.profile.lichess.games = games;
                }
                lichess::Response::Error { id, message } => {
                    if self.profile.lichess.active_request != Some(id) {
                        continue;
                    }
                    self.profile.lichess.loading = false;
                    self.profile.lichess.error = Some(message.clone());
                    self.notify_error(message);
                }
            }
        }
    }

    /// Open lichess.org in the browser and wait for the loopback redirect.
    fn start_lichess_login(&mut self) {
        match lichess_oauth::start() {
            Ok(pending) => {
                lichess_oauth::open_browser(&pending.url);
                self.profile.lichess.pending_login = Some(pending);
                self.profile.lichess.error = None;
            }
            Err(err) => self.notify_error(err),
        }
    }

    fn sign_out_lichess(&mut self) {
        self.settings.lichess_token.clear();
        self.save_settings();
        self.profile.lichess.signed_in = false;
        self.profile.lichess.token.clear();
        self.notify("Signed out of Lichess.");
    }

    pub fn profile_page(&mut self, ui: &mut egui::Ui) {
        // A saved Lichess account is fetched once per session, on a worker
        // thread, so opening the page never blocks the UI.
        if self.profile.lichess.auto_load {
            self.profile.lichess.auto_load = false;
            if self.profile.lichess.profile.is_none() && !self.profile.lichess.loading {
                self.profile.lichess.begin_connect();
            }
        }
        let stats = self.storage.stats();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width().max(320.0), 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    self.local_profile_card(ui, &stats);
                    ui.add_space(12.0);
                    self.lichess_card(ui);
                    ui.add_space(12.0);
                    if !self.profile.lichess.games.is_empty() {
                        self.lichess_import_list(ui);
                        ui.add_space(12.0);
                    }
                    self.chesscom_card(ui);
                    ui.add_space(12.0);
                    if !self.profile.games.is_empty() {
                        self.import_list(ui);
                    }
                },
            );
        });
    }

    fn local_profile_card(&mut self, ui: &mut egui::Ui, stats: &crate::storage::Stats) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 31.0, self.palette.bg_alt);
                ui.painter().circle_stroke(
                    rect.center(),
                    31.0,
                    egui::Stroke::new(1.5_f32, self.palette.gold),
                );
                let initial = self
                    .settings
                    .username
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".to_string());
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    initial,
                    egui::FontId::new(28.0, egui::FontFamily::Name("display".into())),
                    self.palette.gold,
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(
                        crate::theme::display(&self.settings.username, 24.0)
                            .color(self.palette.text),
                    );
                    ui.label(
                        RichText::new("Local profile · no account, no cloud, no telemetry")
                            .size(11.5)
                            .color(self.palette.text_faint),
                    );
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Display name")
                        .size(12.0)
                        .color(self.palette.text_dim),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile.username_edit)
                        .desired_width(220.0)
                        .hint_text("Player"),
                );
                if ui.button("Save name").clicked() {
                    let name = self.profile.username_edit.trim();
                    if name.is_empty() {
                        self.notify_error("The display name cannot be empty.");
                    } else {
                        self.settings.username = name.to_string();
                        self.profile.username_edit = name.to_string();
                        self.save_settings();
                        self.notify("Display name saved.");
                    }
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                profile_stat(ui, self.palette, "Games", &stats.games.to_string());
                profile_stat(ui, self.palette, "Wins", &stats.wins.to_string());
                profile_stat(ui, self.palette, "Draws", &stats.draws.to_string());
                profile_stat(ui, self.palette, "Losses", &stats.losses.to_string());
                profile_stat(
                    ui,
                    self.palette,
                    "Accuracy",
                    &stats
                        .avg_accuracy
                        .map(|a| format!("{a:.1}%"))
                        .unwrap_or_else(|| "—".to_string()),
                );
                profile_stat(
                    ui,
                    self.palette,
                    "Puzzles",
                    &format!("{}/{}", stats.puzzles_solved, stats.puzzles_attempted),
                );
            });
        });
    }

    fn chesscom_card(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("CHESS.COM")
                        .size(10.0)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.hyperlink_to(
                        RichText::new("Published-Data API")
                            .size(10.5)
                            .color(self.palette.teal),
                        "https://www.chess.com/news/view/published-data-api",
                    );
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Import public games and ratings, read-only")
                    .size(15.0)
                    .strong()
                    .color(self.palette.text),
            );
            ui.label(
                RichText::new(
                    "Cleopatra uses the official PubAPI. It never asks for a password, \
                     cannot play or post on Chess.com, and only reads public data for \
                     the username you type.",
                )
                .size(11.5)
                .color(self.palette.text_dim),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile.chesscom_username)
                        .desired_width(220.0)
                        .hint_text("Chess.com username"),
                );
                let button = egui::Button::new(
                    RichText::new(if self.profile.loading {
                        "Fetching…"
                    } else {
                        "Connect"
                    })
                    .color(self.palette.bg)
                    .strong(),
                )
                .fill(self.palette.gold);
                if ui.add_enabled(!self.profile.loading, button).clicked() {
                    self.profile.begin_connect();
                }
                if self.profile.profile.is_some() && ui.button("Refresh").clicked() {
                    self.profile.begin_connect();
                }
                if self.profile.loading {
                    ui.add(egui::Spinner::new().size(14.0));
                }
            });
            if let Some(error) = &self.profile.error {
                ui.add_space(4.0);
                ui.label(RichText::new(error).size(11.5).color(self.palette.danger));
            }
            if let Some(profile) = self.profile.profile.clone() {
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let title = profile
                            .title
                            .as_deref()
                            .map(|t| format!("{t} "))
                            .unwrap_or_default();
                        ui.label(
                            RichText::new(format!("{title}{}", profile.username))
                                .size(17.0)
                                .strong()
                                .color(self.palette.text),
                        );
                        if let Some(name) = &profile.name {
                            ui.label(
                                RichText::new(name)
                                    .size(12.0)
                                    .color(self.palette.text_dim),
                            );
                        }
                        let status = profile.status.as_deref().unwrap_or("unknown");
                        ui.label(
                            RichText::new(format!("Status: {status}"))
                                .size(11.0)
                                .color(self.palette.text_faint),
                        );
                        let mut facts = Vec::new();
                        if let Some(country) = &profile.country {
                            facts.push(format!("Country: {}", country_label(country)));
                        }
                        if let Some(joined) = profile.joined {
                            if let Some(date) = chrono::DateTime::from_timestamp(joined, 0) {
                                facts.push(format!(
                                    "Joined {}",
                                    date.with_timezone(&chrono::Local).format("%Y-%m-%d")
                                ));
                            }
                        }
                        if let Some(last_online) = profile.last_online {
                            if let Some(date) = chrono::DateTime::from_timestamp(last_online, 0) {
                                facts.push(format!(
                                    "Last online {}",
                                    date.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M")
                                ));
                            }
                        }
                        if let Some(followers) = profile.followers {
                            facts.push(format!("{followers} followers"));
                        }
                        if !facts.is_empty() {
                            ui.label(
                                RichText::new(facts.join(" · "))
                                    .size(10.5)
                                    .color(self.palette.text_faint),
                            );
                        }
                        if let Some(url) = &profile.url {
                            if ui.small_button("Open Chess.com profile").clicked() {
                                open_url(url);
                            }
                        }
                        if let Some(avatar) = &profile.avatar {
                            if ui.small_button("Open avatar").clicked() {
                                open_url(avatar);
                            }
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.vertical(|ui| {
                            for (label, value) in [
                                ("Rapid", profile.rapid),
                                ("Blitz", profile.blitz),
                                ("Bullet", profile.bullet),
                                ("Daily", profile.daily),
                            ] {
                                if let Some(value) = value {
                                    ui.label(
                                        RichText::new(format!("{label}  {value}"))
                                            .size(12.0)
                                            .color(self.palette.text_dim),
                                    );
                                }
                            }
                        });
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "{} recent public games fetched. Importing is local and deduplicated by game URL.",
                        self.profile.games.len()
                    ))
                    .size(11.0)
                    .color(self.palette.text_faint),
                );
                if let Some(note) = &self.profile.imported_note {
                    ui.label(
                        RichText::new(note)
                            .size(11.0)
                            .color(self.palette.success),
                    );
                }
            }
        });
    }

    fn import_list(&mut self, ui: &mut egui::Ui) {
        let games = self.profile.games.clone();
        let chesscom_name = self.profile.chesscom_username.clone();
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("RECENT PUBLIC GAMES")
                        .size(10.0)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Import all").clicked() {
                        let mut imported = 0;
                        let mut duplicates = 0;
                        for game in &games {
                            match self.import_one(game, &chesscom_name) {
                                Ok(true) => imported += 1,
                                Ok(false) => duplicates += 1,
                                Err(err) => {
                                    self.notify_error(err);
                                    break;
                                }
                            }
                        }
                        self.profile.imported_note = Some(format!(
                            "Imported {imported}; {duplicates} already in history."
                        ));
                        self.refresh_history();
                    }
                });
            });
            ui.add_space(4.0);
            for game in &games {
                let result = result_text(game);
                let ratings = match (game.white_rating, game.black_rating) {
                    (Some(w), Some(b)) => format!("{w} vs {b}"),
                    _ => String::new(),
                };
                egui::Frame::NONE
                    .fill(self.palette.bg_alt)
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!("{} — {}", game.white, game.black))
                                        .size(12.5)
                                        .strong()
                                        .color(self.palette.text),
                                );
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{} · {}", game.time_class, result))
                                            .size(10.5)
                                            .color(self.palette.text_faint),
                                    );
                                    if !ratings.is_empty() {
                                        ui.label(
                                            RichText::new(ratings)
                                                .size(10.5)
                                                .color(self.palette.text_faint),
                                        );
                                    }
                                    if let Some(time) = game.end_time {
                                        if let Some(dt) = chrono::DateTime::from_timestamp(time, 0)
                                        {
                                            ui.label(
                                                RichText::new(
                                                    dt.with_timezone(&chrono::Local)
                                                        .format("%Y-%m-%d")
                                                        .to_string(),
                                                )
                                                .size(10.5)
                                                .color(self.palette.text_faint),
                                            );
                                        }
                                    }
                                });
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Import").clicked() {
                                    match self.import_one(game, &chesscom_name) {
                                        Ok(true) => {
                                            self.notify("Game imported to history.");
                                            self.refresh_history();
                                        }
                                        Ok(false) => {
                                            self.notify("That game is already in your history.");
                                        }
                                        Err(err) => self.notify_error(err),
                                    }
                                }
                                if !game.url.is_empty() && ui.small_button("Open").clicked() {
                                    open_url(&game.url);
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
        });
    }

    /// Returns `Ok(true)` when saved, `Ok(false)` for an existing game.
    fn import_one(&mut self, imported: &ImportedGame, chesscom_name: &str) -> Result<bool, String> {
        let game = crate::game::Game::from_pgn(&imported.pgn, GameSource::Imported)
            .map_err(|e| format!("Could not read {}'s PGN: {e}", imported.url))?;
        let user_color = if game
            .headers
            .white
            .eq_ignore_ascii_case(chesscom_name.trim())
        {
            Some(Color::White)
        } else if game
            .headers
            .black
            .eq_ignore_ascii_case(chesscom_name.trim())
        {
            Some(Color::Black)
        } else {
            None
        };
        let external = if imported.url.is_empty() {
            format!(
                "chesscom:{}:{}",
                imported.white,
                imported.end_time.unwrap_or(0)
            )
        } else {
            imported.url.clone()
        };
        match self
            .storage
            .save_external_game(&game, user_color, &external)
        {
            Ok(Some(_)) => Ok(true),
            Ok(None) => Ok(false),
            Err(err) => Err(format!("Could not save the imported game: {err}")),
        }
    }

    fn lichess_card(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("LICHESS")
                        .size(10.0)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.hyperlink_to(
                        RichText::new("Lichess API")
                            .size(10.5)
                            .color(self.palette.teal),
                        "https://lichess.org/api",
                    );
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Your Lichess account, read-only")
                    .size(15.0)
                    .strong()
                    .color(self.palette.text),
            );
            ui.label(
                RichText::new(
                    "Reads your public profile, ratings and recent games through the \
                     official Lichess API. No password is asked for: sign in with your \
                     browser, or paste a personal token. A pasted token is kept in \
                     memory only.",
                )
                .size(11.5)
                .color(self.palette.text_dim),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile.lichess.username)
                        .desired_width(170.0)
                        .hint_text("Lichess username"),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.profile.lichess.token)
                        .desired_width(150.0)
                        .password(true)
                        .hint_text("Optional token"),
                );
                let button = egui::Button::new(
                    RichText::new(if self.profile.lichess.loading {
                        "Fetching…"
                    } else {
                        "Connect"
                    })
                    .color(self.palette.bg)
                    .strong(),
                )
                .fill(self.palette.gold);
                if ui.add_enabled(!self.profile.lichess.loading, button).clicked() {
                    self.profile.lichess.begin_connect();
                }
                if self.profile.lichess.profile.is_some() && ui.button("Refresh").clicked() {
                    self.profile.lichess.begin_connect();
                }
                if self.profile.lichess.loading {
                    ui.add(egui::Spinner::new().size(14.0));
                }
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if self.profile.lichess.pending_login.is_some() {
                    ui.add(egui::Spinner::new().size(12.0));
                    ui.label(
                        RichText::new("Waiting for you to approve in the browser…")
                            .size(11.0)
                            .color(self.palette.text_dim),
                    );
                } else if self.profile.lichess.signed_in {
                    ui.label(
                        RichText::new("Signed in with Lichess")
                            .size(11.5)
                            .color(self.palette.success),
                    );
                    if ui.small_button("Sign out").clicked() {
                        self.sign_out_lichess();
                    }
                } else {
                    if ui.button("Sign in with Lichess").clicked() {
                        self.start_lichess_login();
                    }
                    ui.label(
                        RichText::new(
                            "Opens lichess.org in your browser. No password is typed here.",
                        )
                        .size(11.0)
                        .color(self.palette.text_faint),
                    );
                }
            });
            if let Some(error) = &self.profile.lichess.error {
                ui.add_space(4.0);
                ui.label(RichText::new(error).size(11.5).color(self.palette.danger));
            }
            if let Some(profile) = self.profile.lichess.profile.clone() {
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let title = profile
                            .title
                            .as_deref()
                            .map(|t| format!("{t} "))
                            .unwrap_or_default();
                        ui.label(
                            RichText::new(format!("{title}{}", profile.username))
                                .size(17.0)
                                .strong()
                                .color(self.palette.text),
                        );
                        let mut facts = vec![format!(
                            "Status: {}",
                            if profile.online { "online" } else { "offline" }
                        )];
                        if let Some(country) = &profile.country {
                            facts.push(format!("Country: {country}"));
                        }
                        if let Some(joined) = profile.joined {
                            if let Some(date) = chrono::DateTime::from_timestamp(joined, 0) {
                                facts.push(format!(
                                    "Joined {}",
                                    date.with_timezone(&chrono::Local).format("%Y-%m-%d")
                                ));
                            }
                        }
                        if let Some(seen) = profile.last_online {
                            if let Some(date) = chrono::DateTime::from_timestamp(seen, 0) {
                                facts.push(format!(
                                    "Seen {}",
                                    date.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M")
                                ));
                            }
                        }
                        if profile.verified {
                            facts.push("Verified".to_string());
                        }
                        ui.label(
                            RichText::new(facts.join(" · "))
                                .size(10.5)
                                .color(self.palette.text_faint),
                        );
                        if let Some(all) = profile.games {
                            ui.label(
                                RichText::new(format!(
                                    "{all} games · {}/{}/{}",
                                    profile.wins.unwrap_or(0),
                                    profile.draws.unwrap_or(0),
                                    profile.losses.unwrap_or(0)
                                ))
                                .size(10.5)
                                .color(self.palette.text_faint),
                            );
                        }
                        if !profile.url.is_empty()
                            && ui.small_button("Open Lichess profile").clicked()
                        {
                            open_url(&profile.url);
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.vertical(|ui| {
                            for (label, value) in [
                                ("Bullet", profile.bullet),
                                ("Blitz", profile.blitz),
                                ("Rapid", profile.rapid),
                                ("Classical", profile.classical),
                                ("Correspondence", profile.correspondence),
                            ] {
                                if let Some(value) = value {
                                    ui.label(
                                        RichText::new(format!("{label}  {value}"))
                                            .size(12.0)
                                            .color(self.palette.text_dim),
                                    );
                                }
                            }
                        });
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "{} recent public games fetched. Importing is local and \
                         deduplicated by game URL.",
                        self.profile.lichess.games.len()
                    ))
                    .size(11.0)
                    .color(self.palette.text_faint),
                );
                if let Some(note) = &self.profile.lichess.note {
                    ui.label(RichText::new(note).size(11.0).color(self.palette.success));
                }
            }
        });
    }

    fn lichess_import_list(&mut self, ui: &mut egui::Ui) {
        let games = self.profile.lichess.games.clone();
        let username = self
            .profile
            .lichess
            .profile
            .as_ref()
            .map(|p| p.username.clone())
            .unwrap_or_else(|| self.profile.lichess.username.clone());
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("RECENT LICHESS GAMES")
                        .size(10.0)
                        .strong()
                        .color(self.palette.text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Import all").clicked() {
                        let mut imported = 0;
                        let mut duplicates = 0;
                        for game in &games {
                            match self.import_lichess_game(game, &username) {
                                Ok(true) => imported += 1,
                                Ok(false) => duplicates += 1,
                                Err(err) => {
                                    self.notify_error(err);
                                    break;
                                }
                            }
                        }
                        self.profile.lichess.note = Some(format!(
                            "Imported {imported}; {duplicates} already in history."
                        ));
                        self.refresh_history();
                    }
                });
            });
            ui.add_space(4.0);
            for game in &games {
                let result = match game.winner.as_deref() {
                    Some("white") => "White wins",
                    Some("black") => "Black wins",
                    _ => "Draw",
                };
                let ratings = match (game.white_rating, game.black_rating) {
                    (Some(w), Some(b)) => format!("{w} vs {b}"),
                    _ => String::new(),
                };
                egui::Frame::NONE
                    .fill(self.palette.bg_alt)
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!("{} — {}", game.white, game.black))
                                        .size(12.5)
                                        .strong()
                                        .color(self.palette.text),
                                );
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {}",
                                            game.speed, result
                                        ))
                                        .size(10.5)
                                        .color(self.palette.text_faint),
                                    );
                                    if !ratings.is_empty() {
                                        ui.label(
                                            RichText::new(ratings)
                                                .size(10.5)
                                                .color(self.palette.text_faint),
                                        );
                                    }
                                    if let Some(played) = game.played_at {
                                        if let Some(dt) = chrono::DateTime::from_timestamp(played, 0)
                                        {
                                            ui.label(
                                                RichText::new(
                                                    dt.with_timezone(&chrono::Local)
                                                        .format("%Y-%m-%d")
                                                        .to_string(),
                                                )
                                                .size(10.5)
                                                .color(self.palette.text_faint),
                                            );
                                        }
                                    }
                                });
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Import").clicked() {
                                    match self.import_lichess_game(game, &username) {
                                        Ok(true) => {
                                            self.notify("Game imported to history.");
                                            self.refresh_history();
                                        }
                                        Ok(false) => {
                                            self.notify("That game is already in your history.");
                                        }
                                        Err(err) => self.notify_error(err),
                                    }
                                }
                                if !game.url.is_empty() && ui.small_button("Open").clicked() {
                                    open_url(&game.url);
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
        });
    }

    /// Returns `Ok(true)` when saved, `Ok(false)` for an existing game.
    fn import_lichess_game(
        &mut self,
        imported: &LichessGame,
        username: &str,
    ) -> Result<bool, String> {
        let game = crate::game::Game::from_pgn(&imported.pgn, GameSource::Imported)
            .map_err(|e| format!("Could not read {}'s PGN: {e}", imported.url))?;
        let user_color = if game
            .headers
            .white
            .eq_ignore_ascii_case(username.trim())
        {
            Some(Color::White)
        } else if game
            .headers
            .black
            .eq_ignore_ascii_case(username.trim())
        {
            Some(Color::Black)
        } else {
            None
        };
        let external = if imported.url.is_empty() {
            format!(
                "lichess:{}:{}",
                imported.white,
                imported.played_at.unwrap_or(0)
            )
        } else {
            imported.url.clone()
        };
        match self
            .storage
            .save_external_game(&game, user_color, &external)
        {
            Ok(Some(_)) => Ok(true),
            Ok(None) => Ok(false),
            Err(err) => Err(format!("Could not save the imported game: {err}")),
        }
    }
}

fn profile_stat(ui: &mut egui::Ui, palette: crate::theme::Palette, label: &str, value: &str) {
    egui::Frame::NONE
        .fill(palette.bg_alt)
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(label.to_uppercase())
                        .size(9.0)
                        .strong()
                        .color(palette.text_faint),
                );
                ui.label(RichText::new(value).size(16.0).color(palette.text));
            });
        });
}

fn result_text(game: &ImportedGame) -> &'static str {
    match (game.white_result.as_str(), game.black_result.as_str()) {
        ("win", _) => "White wins",
        (_, "win") => "Black wins",
        _ => "Draw",
    }
}

fn country_label(url: &str) -> String {
    let code = url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(url)
        .to_uppercase();
    if code.len() == 2 {
        code
    } else {
        "unknown".to_string()
    }
}

fn open_url(url: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = url;
    }
}
