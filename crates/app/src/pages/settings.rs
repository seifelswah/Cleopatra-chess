//! Settings. Every control here changes real behaviour immediately or on the
//! explicit Apply button; nothing is decorative.

use egui::{RichText, Vec2};

use crate::app::ChessApp;
use crate::assets::PieceSet;
use crate::theme::{self, BoardTheme, ThemeKind};

impl ChessApp {
    pub fn settings_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(840.0_f32.min(ui.available_width() - 24.0), 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    self.appearance_settings(ui);
                    ui.add_space(12.0);
                    self.engine_settings(ui);
                    ui.add_space(12.0);
                    self.online_settings(ui);
                    ui.add_space(12.0);
                    self.data_settings(ui);
                    ui.add_space(12.0);
                    self.about_card(ui);
                },
            );
        });
    }

    fn appearance_settings(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, self.palette, "Appearance", "Boards, pieces and scale");

            ui.horizontal(|ui| {
                ui.label(RichText::new("Theme").size(12.5).color(self.palette.text_dim));
                let mut theme = self.settings.theme;
                egui::ComboBox::from_id_salt("theme_pick")
                    .selected_text(theme.label())
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for kind in ThemeKind::all() {
                            ui.selectable_value(&mut theme, kind, kind.label());
                        }
                    });
                if theme != self.settings.theme {
                    self.settings.theme = theme;
                    self.theme =
                        crate::theme::theme_for(theme).with_board(self.settings.board_theme);
                    self.palette = self.theme.palette();
                    theme::apply(
                        ui.ctx(),
                        theme,
                        self.settings.board_theme,
                        self.settings.scale,
                    );
                    self.save_settings();
                }
                ui.add_space(16.0);
                ui.label(RichText::new("Pieces").size(12.5).color(self.palette.text_dim));
                let mut pieces = self.settings.piece_set;
                egui::ComboBox::from_id_salt("pieces_pick")
                    .selected_text(pieces.label())
                    .width(130.0)
                    .show_ui(ui, |ui| {
                        for set in PieceSet::ALL {
                            ui.selectable_value(&mut pieces, set, set.label());
                        }
                    });
                if pieces != self.settings.piece_set {
                    self.settings.piece_set = pieces;
                    self.save_settings();
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Board")
                        .size(12.5)
                        .color(self.palette.text_dim),
                );
                let mut board = self.settings.board_theme;
                egui::ComboBox::from_id_salt("board_pick")
                    .selected_text(board.label())
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for kind in BoardTheme::all() {
                            ui.selectable_value(&mut board, kind, kind.label());
                        }
                    });
                if board != self.settings.board_theme {
                    self.settings.board_theme = board;
                    self.theme = crate::theme::theme_for(self.settings.theme).with_board(board);
                    self.palette = self.theme.palette();
                    theme::apply(
                        ui.ctx(),
                        self.settings.theme,
                        board,
                        self.settings.scale,
                    );
                    self.save_settings();
                }
                if let Some((light, dark)) = board.colors() {
                    ui.add_space(12.0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), egui::Sense::hover());
                    let half = rect.width() / 2.0;
                    ui.painter()
                        .rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(half, rect.height())), 2.0, parse_hex(light));
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(rect.min + Vec2::new(half, 0.0), Vec2::new(half, rect.height())),
                        2.0,
                        parse_hex(dark),
                    );
                }
            });

            ui.add_space(8.0);

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Interface scale").size(12.5).color(self.palette.text_dim));
                let mut scale = self.settings.scale;
                if ui
                    .add(
                        egui::Slider::new(&mut scale, 0.85..=1.6)
                            .step_by(0.05)
                            .show_value(false),
                    )
                    .changed()
                {
                    self.settings.scale = scale;
                    ui.ctx().set_zoom_factor(scale.clamp(0.85, 1.6));
                    self.save_settings();
                }
                ui.label(
                    RichText::new(format!("{:.0}%", scale * 100.0))
                        .size(11.5)
                        .color(self.palette.text_faint),
                );
            });

            ui.add_space(8.0);
            let mut changed = false;
            changed |= toggle(
                ui,
                self.palette,
                &mut self.settings.show_coordinates,
                "Show board coordinates",
                "File and rank labels in the board margin.",
            );
            changed |= toggle(
                ui,
                self.palette,
                &mut self.settings.highlight_legal,
                "Highlight legal moves",
                "Dots and rings for the selected piece's legal destinations.",
            );
            changed |= toggle(
                ui,
                self.palette,
                &mut self.settings.show_last_move,
                "Highlight the last move",
                "Tint the origin and destination squares.",
            );
            changed |= toggle(
                ui,
                self.palette,
                &mut self.settings.sound,
                "Move sounds",
                "Generated WAV cues played by a system audio tool. Nothing is downloaded.",
            );
            if changed {
                self.save_settings();
            }
            ui.label(
                RichText::new(match self.sound.backend() {
                    Some(backend) => format!("Audio backend: {backend}"),
                    None => "No system audio player found (pw-play, paplay, aplay or ffplay). Sound is disabled rather than faked.".to_string(),
                })
                .size(10.5)
                .color(self.palette.text_faint),
            );
        });
    }

    fn engine_settings(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(
                ui,
                self.palette,
                "Engine",
                "Built-in engine always available; Stockfish is optional",
            );
            ui.label(
                RichText::new(format!("Status: {}", self.engine_status))
                    .size(12.0)
                    .color(if self.stockfish_available {
                        self.palette.success
                    } else {
                        self.palette.text_dim
                    }),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Stockfish is GPL-3.0 and is never bundled or downloaded automatically. \
                     Install it from your distribution or the official release, then select the binary here.",
                )
                .size(11.5)
                .color(self.palette.text_dim),
            );
            ui.add_space(6.0);

            let mut path = self.settings
                .stockfish_path
                .clone()
                .unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Binary").size(12.0).color(self.palette.text_dim));
                let response = ui.add(
                    egui::TextEdit::singleline(&mut path)
                        .desired_width(360.0)
                        .hint_text("/usr/bin/stockfish"),
                );
                if response.changed() {
                    self.settings.stockfish_path = if path.trim().is_empty() {
                        None
                    } else {
                        Some(path.trim().to_string())
                    };
                }
                if ui.button("Browse…").clicked() {
                    if let Some(file) = rfd::FileDialog::new()
                        .set_title("Select the Stockfish binary")
                        .pick_file()
                    {
                        path = file.display().to_string();
                        self.settings.stockfish_path = Some(path.clone());
                    }
                }
                if ui.button("Test binary").clicked() {
                    let trimmed = path.trim();
                    if trimmed.is_empty() {
                        self.notify_error("Choose a Stockfish binary first.");
                    } else {
                        self.engine.send(crate::worker::Request::Probe {
                            path: trimmed.into(),
                        });
                        self.notify("Testing the binary in the background…");
                    }
                }
            });
            ui.label(
                RichText::new(crate::app::stockfish_path_status(&self.settings.stockfish_path))
                    .size(10.5)
                    .color(self.palette.text_faint),
            );

            ui.add_space(6.0);
            let cores = std::thread::available_parallelism()
                .map(|n| n.get() as u32)
                .unwrap_or(1);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Threads").size(12.0).color(self.palette.text_dim));
                ui.add(
                    egui::Slider::new(&mut self.settings.engine_threads, 1..=cores.max(1))
                        .clamping(egui::SliderClamping::Always),
                );
                ui.label(
                    RichText::new(format!("of {cores} available"))
                        .size(10.5)
                        .color(self.palette.text_faint),
                );
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Hash").size(12.0).color(self.palette.text_dim));
                ui.add(
                    egui::Slider::new(&mut self.settings.engine_hash_mb, 16..=1024)
                        .suffix(" MB")
                        .logarithmic(true)
                        .clamping(egui::SliderClamping::Always),
                );
            });
            let mut prefer = self.settings.prefer_stockfish;
            if toggle(
                ui,
                self.palette,
                &mut prefer,
                "Prefer Stockfish when available",
                "Bot games and game analysis use Stockfish; the built-in engine remains the fallback.",
            ) {
                self.settings.prefer_stockfish = prefer;
                self.save_settings();
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Apply and restart engine")
                                .color(self.palette.bg)
                                .strong(),
                        )
                        .fill(self.palette.gold),
                    )
                    .clicked()
                {
                    self.save_settings();
                    self.configure_engine();
                    self.notify("Engine settings sent to the background worker.");
                }
                if ui.button("Clear Stockfish path").clicked() {
                    self.settings.stockfish_path = None;
                    self.save_settings();
                    self.configure_engine();
                }
            });
        });
    }

    fn online_settings(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(
                ui,
                self.palette,
                "Online play",
                "Self-hosted WebSocket server",
            );
            ui.label(
                RichText::new(
                    "There is no central Cleopatra server. Run the bundled server \
                     (cargo run -p cleopatra-server) or point this at your own deployment. \
                     Guests can play anonymously; sign in from the Online page to keep a \
                     rating, which the server stores in SQLite.",
                )
                .size(11.5)
                .color(self.palette.text_dim),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Server")
                        .size(12.0)
                        .color(self.palette.text_dim),
                );
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.settings.online_server)
                        .desired_width(360.0)
                        .hint_text("ws://127.0.0.1:8080/ws"),
                );
                if response.changed() {
                    self.save_settings();
                }
                if ui.button("Use local").clicked() {
                    self.settings.online_server = "ws://127.0.0.1:8080/ws".to_string();
                    self.save_settings();
                }
            });
            ui.label(
                RichText::new("Only this address is contacted, and only when you press Connect.")
                    .size(10.5)
                    .color(self.palette.text_faint),
            );
        });
    }

    fn data_settings(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(
                ui,
                self.palette,
                "Local data",
                "SQLite database on this machine",
            );
            ui.label(
                RichText::new(self.storage.path.display().to_string())
                    .size(11.5)
                    .color(self.palette.text_dim)
                    .monospace(),
            );
            ui.label(
                RichText::new(
                    "Games, settings and puzzle progress are stored here. No telemetry, \
                     no analytics and no background sync.",
                )
                .size(11.5)
                .color(self.palette.text_faint),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Open data folder").clicked() {
                    if let Some(parent) = self.storage.path.parent() {
                        open_path(parent);
                    }
                }
                if let Some(error) = &self.storage_error {
                    ui.label(RichText::new(error).size(11.0).color(self.palette.danger));
                }
            });
        });
    }

    fn about_card(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, self.palette, "About Cleopatra Chess", "Free software, no account wall");
            ui.label(
                RichText::new(format!(
                    "Version {} · MIT licensed source · chess-core, cleopatra-engine and the desktop app are original Rust code.",
                    env!("CARGO_PKG_VERSION")
                ))
                .size(11.5)
                .color(self.palette.text_dim),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.hyperlink_to(
                    RichText::new("Source repository").color(self.palette.teal),
                    "https://github.com/cleopatra-chess/cleopatra-chess",
                );
                ui.hyperlink_to(
                    RichText::new("Licensing and attribution").color(self.palette.teal),
                    "https://github.com/cleopatra-chess/cleopatra-chess/blob/main/docs/LICENSING.md",
                );
                ui.hyperlink_to(
                    RichText::new("Network access").color(self.palette.teal),
                    "https://github.com/cleopatra-chess/cleopatra-chess/blob/main/docs/NETWORK.md",
                );
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Bundled: Chessnut pieces (Apache-2.0), Rhosgfx pieces (CC0), \
                     Inter / JetBrains Mono / Marcellus fonts (OFL), Lichess ECO openings and puzzles (CC0).",
                )
                .size(10.5)
                .color(self.palette.text_faint),
            );
        });
    }
}

fn section_title(ui: &mut egui::Ui, palette: crate::theme::Palette, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(16.0).strong().color(palette.text));
    ui.label(RichText::new(subtitle).size(11.0).color(palette.text_faint));
    ui.add_space(6.0);
}

fn toggle(
    ui: &mut egui::Ui,
    palette: crate::theme::Palette,
    value: &mut bool,
    title: &str,
    hint: &str,
) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        ui.checkbox(value, "");
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(12.5).color(palette.text));
            ui.label(RichText::new(hint).size(10.5).color(palette.text_faint));
        });
    });
    *value != before
}

fn open_path(path: &std::path::Path) {
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
    }
}

fn parse_hex(s: &str) -> egui::Color32 {
    let s = s.trim_start_matches('#');
    let b = s.as_bytes();
    egui::Color32::from_rgb(
        u8::from_str_radix(std::str::from_utf8(&b[0..2]).unwrap(), 16).unwrap(),
        u8::from_str_radix(std::str::from_utf8(&b[2..4]).unwrap(), 16).unwrap(),
        u8::from_str_radix(std::str::from_utf8(&b[4..6]).unwrap(), 16).unwrap(),
    )
}
