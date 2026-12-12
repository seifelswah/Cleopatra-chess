//! Original, plain-language chess lessons with board diagrams.

use egui::{Align, Layout, RichText, Vec2};

use crate::app::{ChessApp, Nav};
use crate::board::{self, BoardView};
use chess_core::Position;

pub struct Section {
    pub heading: &'static str,
    pub body: &'static str,
    pub fen: Option<&'static str>,
}

pub struct Chapter {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub sections: &'static [Section],
}

pub const CHAPTERS: &[Chapter] = &[
    Chapter {
        title: "The board and the pieces",
        subtitle: "What every piece can do",
        sections: &[
            Section {
                heading: "The board",
                body: "Chess is played on an 8 by 8 board. Files are lettered a to h from \
White's left; ranks are numbered 1 to 8 from White's side. Every square has one name, \
such as e4. Light and dark squares alternate. The board is set up with a light square in \
each player's right-hand corner, so a white queen starts on a light square.",
                fen: Some("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
            },
            Section {
                heading: "Pawns",
                body: "A pawn moves one square forward, or two from its starting square. It \
captures one square diagonally forward. Pawns cannot move backwards. If a pawn reaches the \
far rank it must promote to a queen, rook, bishop or knight. En passant lets a pawn capture \
an enemy pawn that has just advanced two squares if it passes the capturing pawn's attack \
square.",
                fen: Some("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2"),
            },
            Section {
                heading: "Knights",
                body: "A knight moves in an L: two squares in one direction and one square \
sideways. It is the only piece that jumps over others. Knights are strongest in the centre, \
where they control eight squares, and weakest in a corner, where they control two.",
                fen: Some("4k3/8/8/8/3N4/8/8/4K3 w - - 0 1"),
            },
            Section {
                heading: "Bishops, rooks and queens",
                body: "Bishops move any distance diagonally. Each bishop stays on one colour for \
the whole game. Rooks move any distance along a rank or file. Queens combine rook and bishop \
movement. Sliding pieces cannot jump over another piece, and they capture by landing on an \
enemy piece's square.",
                fen: Some("4k3/8/8/8/3Q4/8/8/4K3 w - - 0 1"),
            },
            Section {
                heading: "The king",
                body: "The king moves one square in any direction. It may never move onto a \
square attacked by an enemy piece. Kings also castle: the king moves two squares toward a \
rook and the rook jumps to the square the king crossed. Castling requires empty squares \
between them, an unmoved king and rook, and the king may not castle out of, through or into \
check.",
                fen: Some("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"),
            },
        ],
    },
    Chapter {
        title: "Check, mate and draws",
        subtitle: "How games end",
        sections: &[
            Section {
                heading: "Check",
                body: "A king is in check when an enemy piece attacks its square. You must \
answer check immediately: move the king, block the attack, or capture the attacking piece. \
You may never leave your own king in check, and you may not make a move that exposes it.",
                fen: None,
            },
            Section {
                heading: "Checkmate",
                body: "Checkmate is check with no legal answer. The game ends immediately. In \
the diagram, the black king is on h8, the white queen controls the eighth rank and the white \
king covers g7 and h7. Black has no move.",
                fen: Some("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1"),
            },
            Section {
                heading: "Stalemate",
                body: "Stalemate is the side to move having no legal move while not in check. \
It is a draw. A common mistake in winning endgames is to remove every legal move from the \
defending king without giving check.",
                fen: Some("7k/5Q2/7K/8/8/8/8/8 b - - 0 1"),
            },
            Section {
                heading: "Other draws",
                body: "A game is drawn by the fifty-move rule if half a hundred moves pass with \
no pawn move and no capture. Threefold repetition draws when the same position with the same \
side to move, castling rights and en passant possibilities occurs three times. Insufficient \
material draws when neither side can possibly checkmate, such as king against king, or king \
and bishop against king.",
                fen: None,
            },
        ],
    },
    Chapter {
        title: "Opening principles",
        subtitle: "A reliable start",
        sections: &[
            Section {
                heading: "Fight for the centre",
                body: "The central squares e4, d4, e5 and d5 are the most valuable real estate. \
Pieces placed there control more squares. Moves like 1.e4 and 1.d4 stake a claim; 1.Nf3 and \
1.c4 prepare it more quietly.",
                fen: Some("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"),
            },
            Section {
                heading: "Develop your pieces",
                body: "Bring knights and bishops out before launching an attack. Each piece \
should move once in the opening where possible. Moving the same piece repeatedly loses time. \
Do not bring the queen out early where enemy pieces can attack it and gain tempo.",
                fen: None,
            },
            Section {
                heading: "Castle early",
                body: "Castling puts the king behind a pawn shield and activates a rook. Most \
games are decided by activity; a king stuck in the centre becomes a target. Castle within \
the first ten moves unless there is a concrete reason not to.",
                fen: Some("r1bqk2r/pppp1ppp/2n2n2/2b1p3/2B1P3/2N2N2/PPPP1PPP/R1BQK2R w KQkq - 6 5"),
            },
            Section {
                heading: "Do not create weaknesses",
                body: "Every pawn move creates squares that can never be defended by a pawn \
again. Avoid speculative pawn moves on the wing while your king is uncastled. A useful \
question before any pawn push is: which squares does this permanently weaken?",
                fen: None,
            },
        ],
    },
    Chapter {
        title: "Basic tactics",
        subtitle: "Winning material",
        sections: &[
            Section {
                heading: "Forks",
                body: "A fork attacks two or more pieces at once. Knights are famous for forks \
because their attack pattern is easy to miss. In the diagram, the knight on c7 attacks the \
king on e8 and the rook on a8, so after the king moves the knight takes the rook.",
                fen: Some("r3k3/2N5/8/8/8/8/8/4K3 b - - 0 1"),
            },
            Section {
                heading: "Pins",
                body: "A pin restricts a piece because moving it would expose something more \
valuable. A bishop on b5 pinning a knight on c6 to the king is an absolute pin: the knight \
cannot legally move. A pin against a queen or rook is relative: the pinned piece may move if \
the gain is worth more.",
                fen: None,
            },
            Section {
                heading: "Skewers",
                body: "A skewer is a pin in reverse. A valuable piece is attacked and must \
move, exposing a less valuable piece behind it. Checks are the easiest skewers to find: the \
king must move and the piece behind it falls.",
                fen: None,
            },
            Section {
                heading: "Discovered attacks",
                body: "A discovered attack happens when moving one piece uncovers an attack from \
another. If the moving piece also creates a threat, the defender usually cannot meet both. \
Double checks, where two pieces check the king at once, can only be answered by a king move.",
                fen: None,
            },
        ],
    },
    Chapter {
        title: "Pawn structure",
        subtitle: "The skeleton of the position",
        sections: &[
            Section {
                heading: "Doubled, isolated, passed",
                body: "Doubled pawns share a file and block each other. Isolated pawns have no \
friendly pawn on either adjacent file, so they cannot be defended by pawns. A passed pawn has \
no enemy pawn ahead of it on its file or the adjacent files. Passed pawns are powerful, \
especially in endgames where they can run to promotion.",
                fen: Some("4k3/8/4P3/8/8/8/6P1/4K3 w - - 0 1"),
            },
            Section {
                heading: "Pawn chains",
                body: "Pawns defend each other diagonally. A chain points in the direction its \
pawns advance. Attack a chain at its base, the pawn protecting the rest. The side that can \
attack the base usually gains space and targets the pawns in front.",
                fen: None,
            },
            Section {
                heading: "Space and files",
                body: "Rooks belong on open files, where no pawns block them, or semi-open \
files, where only enemy pawns remain. A pawn majority on one wing is an asset: push the \
unopposed pawn first, then support it with the others.",
                fen: None,
            },
        ],
    },
    Chapter {
        title: "Endgame fundamentals",
        subtitle: "Converting an advantage",
        sections: &[
            Section {
                heading: "Activate the king",
                body: "In the endgame the king becomes a fighting piece. Centralise it before \
pushing pawns. A king cut off from the action cannot defend its pawns or support promotion.",
                fen: None,
            },
            Section {
                heading: "King and queen mate",
                body: "Use the queen to shrink the enemy king's box while keeping your own king \
safe from stalemate. Bring your king close, then deliver mate on the edge. The queen alone \
can force the king to the edge but cannot mate without the king's support.",
                fen: Some("8/8/8/4k3/8/8/4Q3/4K3 w - - 0 1"),
            },
            Section {
                heading: "King and pawn versus king",
                body: "The key squares decide the result. If the attacking king reaches the \
sixth rank in front of its pawn, the pawn promotes. If the defender reaches the square in \
front of the pawn, the position is usually drawn. Rook pawns are an exception: they cannot \
win if the defender reaches the corner.",
                fen: Some("4k3/8/4K3/4P3/8/8/8/8 w - - 0 1"),
            },
            Section {
                heading: "Practice deliberately",
                body: "Choose one endgame, play it against the engine until you can convert it \
every time, then move on. The Endgame Trainer in this app uses a move limit so you cannot \
wander. Puzzles build the tactical pattern recognition that endgames reward.",
                fen: None,
            },
        ],
    },
];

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
