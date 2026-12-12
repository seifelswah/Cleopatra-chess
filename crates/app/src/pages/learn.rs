//! Original, plain-language chess lessons with board diagrams.

use egui::{Align, Layout, RichText, Vec2};

use crate::app::{ChessApp, Nav};
use crate::board::{self, BoardView};
use chess_core::Position;
use cleopatra_core::lessons::CHAPTERS;

pub struct LearnState {
    pub chapter: usize,
}

impl LearnState {
    pub fn new() -> Self {
        Self { chapter: 0 }
    }
}

impl ChessApp {
    pub fn learn_page(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_width();
        let list_width = 260.0;
        if avail < 700.0 {
            self.lesson_list(ui);
            ui.add_space(12.0);
            self.lesson_content(ui);
        } else {
            let content_width = (avail - list_width - 12.0).max(360.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(list_width);
                    self.lesson_list(ui);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(content_width);
                    self.lesson_content(ui);
                });
            });
        }
    }

    fn lesson_list(&mut self, ui: &mut egui::Ui) {
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("LESSONS")
                    .size(10.0)
                    .strong()
                    .color(self.palette.text_faint),
            );
            ui.add_space(4.0);
            for (index, chapter) in CHAPTERS.iter().enumerate() {
                let selected = self.learn.chapter == index;
                let text = RichText::new(chapter.title).size(12.5).color(if selected {
                    self.palette.gold
                } else {
                    self.palette.text_dim
                });
                if ui
                    .add(
                        egui::Button::new(text)
                            .frame(selected)
                            .wrap()
                            .min_size(Vec2::new(ui.available_width(), 26.0)),
                    )
                    .clicked()
                {
                    self.learn.chapter = index;
                }
                ui.label(
                    RichText::new(chapter.subtitle)
                        .size(10.5)
                        .color(self.palette.text_faint),
                );
                ui.add_space(4.0);
            }
        });
    }

    fn lesson_content(&mut self, ui: &mut egui::Ui) {
        let chapter = &CHAPTERS[self.learn.chapter];
        crate::theme::card(self.palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(chapter.title)
                    .size(22.0)
                    .color(self.palette.text),
            );
            ui.label(
                RichText::new(chapter.subtitle)
                    .size(12.5)
                    .color(self.palette.text_faint),
            );
            ui.add_space(10.0);
            for section in chapter.sections {
                ui.label(
                    RichText::new(section.heading)
                        .size(16.0)
                        .strong()
                        .color(self.palette.gold),
                );
                ui.add_space(3.0);
                ui.add(egui::Label::new(
                    RichText::new(section.body)
                        .size(13.5)
                        .color(self.palette.text),
                ));
                if let Some(fen) = section.fen {
                    ui.add_space(6.0);
                    self.lesson_diagram(ui, fen);
                }
                ui.add_space(14.0);
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open the puzzles").clicked() {
                    self.navigate(Nav::Puzzles);
                }
                if ui.button("Opening trainer").clicked() {
                    self.navigate(Nav::Openings);
                }
                if ui.button("Endgame trainer").clicked() {
                    self.navigate(Nav::Endgames);
                }
            });
        });
    }

    fn lesson_diagram(&self, ui: &mut egui::Ui, fen: &str) {
        let Ok(position) = Position::from_fen(fen) else {
            ui.label(RichText::new("Diagram unavailable.").color(self.palette.text_faint));
            return;
        };
        let size = ui.available_width().min(320.0);
        ui.allocate_ui_with_layout(Vec2::new(size, size), Layout::top_down(Align::Min), |ui| {
            board::show(
                ui,
                &self.assets,
                BoardView {
                    position: &position,
                    flipped: false,
                    selected: None,
                    legal: &[],
                    last_move: None,
                    piece_set: self.settings.piece_set,
                    palette: self.palette,
                    show_coordinates: true,
                    highlight_legal: false,
                    show_last_move: false,
                    show_check: true,
                    arrow: None,
                    interactive: false,
                },
            );
        });
    }
}
