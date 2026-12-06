//! Transparent, engine-independent analysis maths.
//!
//! Cleopatra Chess uses its own methodology. Nothing here depends on
//! Chess.com's analysis or its proprietary move glyphs.
//!
//! * Evaluation is always from the point of view of the side to move.
//! * Win probability uses the logistic model published by Lichess:
//!   `50 + 50 * (2 / (1 + exp(-0.00368208 * cp)) - 1)`.
//! * Accuracy uses the Lichess accuracy curve
//!   `103.1668 * exp(-0.04354 * win_drop) - 3.1669`, clamped to 0..100.
//! * Centipawn loss is `best_cp - played_cp` from the mover's perspective.
//!
//! These formulas are heuristics, not ground truth. The UI exposes the raw
//! evaluation and depth so users can judge the result for themselves.

use serde::{Deserialize, Serialize};

/// Evaluation from the side-to-move's perspective.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum Eval {
    /// Centipawns.
    Cp(i32),
    /// Mate in N plies for the side to move (positive) or against it (negative).
    Mate(i32),
}

impl Eval {
    pub fn from_engine(cp: Option<i32>, mate: Option<i32>) -> Self {
        if let Some(m) = mate {
            Eval::Mate(m)
        } else {
            Eval::Cp(cp.unwrap_or(0))
        }
    }

    /// Normalise to a bounded centipawn value for comparisons and loss maths.
    pub fn cp(self) -> i32 {
        match self {
            Eval::Cp(cp) => cp.clamp(-10_000, 10_000),
            Eval::Mate(n) if n > 0 => 10_000 - n.min(100) * 10,
            Eval::Mate(n) => -10_000 - n.min(100) * 10,
        }
    }

    pub fn negate(self) -> Self {
        match self {
            Eval::Cp(cp) => Eval::Cp(-cp),
            Eval::Mate(n) => Eval::Mate(-n),
        }
    }

    /// Win probability for the side to move, 0..=100.
    pub fn win_percent(self) -> f64 {
        match self {
            Eval::Mate(n) if n > 0 => 100.0,
            Eval::Mate(_) => 0.0,
            Eval::Cp(cp) => {
                let cp = cp.clamp(-10_000, 10_000) as f64;
                50.0 + 50.0 * (2.0 / (1.0 + (-0.00368208 * cp).exp()) - 1.0)
            }
        }
    }

    /// Format for a white-perspective evaluation bar / score label.
    pub fn display_white(self) -> String {
        match self {
            Eval::Mate(n) if n > 0 => format!("#{n}"),
            Eval::Mate(n) => format!("#-{}", n.abs()),
            Eval::Cp(cp) => {
                let v = cp as f64 / 100.0;
                if v > 0.0 {
                    format!("+{v:.2}")
                } else if v < 0.0 {
                    format!("{v:.2}")
                } else {
                    "0.00".to_string()
                }
            }
        }
    }
}

/// Position evaluation as reported by an engine or the built-in search.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PositionEval {
    pub eval: Eval,
    pub depth: u8,
    pub nodes: u64,
    /// Principal variation in UCI.
    pub pv: Vec<String>,
    pub best_move: Option<String>,
}

/// A move's classification. The vocabulary is ours; it is not Chess.com's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveClass {
    Brilliant,
    Best,
    Excellent,
    Good,
    Book,
    Inaccuracy,
    Mistake,
    Blunder,
    MissedWin,
}

impl MoveClass {
    pub const fn label(self) -> &'static str {
        match self {
            MoveClass::Brilliant => "Brilliant",
            MoveClass::Best => "Best",
            MoveClass::Excellent => "Excellent",
            MoveClass::Good => "Good",
            MoveClass::Book => "Book",
            MoveClass::Inaccuracy => "Inaccuracy",
            MoveClass::Mistake => "Mistake",
            MoveClass::Blunder => "Blunder",
            MoveClass::MissedWin => "Missed win",
        }
    }

    pub const fn glyph(self) -> &'static str {
        match self {
            MoveClass::Brilliant => "!!",
            MoveClass::Best => "★",
            MoveClass::Excellent => "!",
            MoveClass::Good => "✓",
            MoveClass::Book => "▤",
            MoveClass::Inaccuracy => "?!",
            MoveClass::Mistake => "?",
            MoveClass::Blunder => "??",
            MoveClass::MissedWin => "⌁",
        }
    }

    /// RGB used by the desktop UI (theme-independent semantic colours).
    pub const fn rgb(self) -> (u8, u8, u8) {
        match self {
            MoveClass::Brilliant => (0x3F, 0xB6, 0xA8),
            MoveClass::Best => (0x7F, 0xC8, 0x6B),
            MoveClass::Excellent => (0x8C, 0xC2, 0x65),
            MoveClass::Good => (0xB5, 0xC4, 0x72),
            MoveClass::Book => (0xA8, 0x8D, 0x5A),
            MoveClass::Inaccuracy => (0xD9, 0xB3, 0x4A),
            MoveClass::Mistake => (0xD9, 0x8A, 0x3F),
            MoveClass::Blunder => (0xD9, 0x5B, 0x54),
            MoveClass::MissedWin => (0xC9, 0x74, 0xB8),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MoveQuality {
    pub class: MoveClass,
    pub accuracy: f64,
    pub win_drop: f64,
    pub cp_loss: i32,
}

/// Accuracy for a single move from the drop in win probability (percentage
/// points). A zero drop scores 100.
pub fn move_accuracy(win_drop: f64) -> f64 {
    let drop = win_drop.clamp(0.0, 100.0);
    (103.1668 * (-0.04354 * drop).exp() - 3.1669).clamp(0.0, 100.0)
}

/// Assess a played move.
///
/// * `before` — best evaluation available in the position (mover's view).
/// * `after` — evaluation after the played move (mover's view).
/// * `is_best` — the played move is the engine's first choice.
/// * `is_book` — the played move follows a known opening line.
/// * `sacrifice_cp` — material given up by the move, if the caller computed
///   it (>= 200 is treated as a real sacrifice). `None` disables the brilliant
///   classification, which is the default when material cannot be determined
///   reliably.
pub fn assess_move(
    before: Eval,
    after: Eval,
    is_best: bool,
    is_book: bool,
    sacrifice_cp: Option<i32>,
) -> MoveQuality {
    let win_before = before.win_percent();
    let win_after = after.win_percent();
    let win_drop = (win_before - win_after).clamp(0.0, 100.0);
    let cp_loss = (before.cp() - after.cp()).max(0);
    let accuracy = move_accuracy(win_drop);

    let class = if is_book {
        MoveClass::Book
    } else if is_best
        && sacrifice_cp.unwrap_or(0) >= 200
        && win_after >= 50.0
    {
        MoveClass::Brilliant
    } else if is_best || win_drop <= 1.0 {
        MoveClass::Best
    } else if win_drop <= 4.0 {
        MoveClass::Excellent
    } else if win_drop <= 9.0 {
        MoveClass::Good
    } else if win_before >= 85.0 && win_after < 65.0 {
        MoveClass::MissedWin
    } else if win_drop <= 18.0 {
        MoveClass::Inaccuracy
    } else if win_drop <= 32.0 {
        MoveClass::Mistake
    } else {
        MoveClass::Blunder
    };

    MoveQuality {
        class,
        accuracy,
        win_drop,
        cp_loss,
    }
}

/// Arithmetic mean of per-move accuracies. Transparent and intentionally
/// simple; it is documented in the UI and docs rather than hidden.
pub fn game_accuracy(move_accuracies: &[f64]) -> f64 {
    if move_accuracies.is_empty() {
        return 0.0;
    }
    move_accuracies.iter().sum::<f64>() / move_accuracies.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winning_probability_is_symmetric() {
        assert!((Eval::Cp(0).win_percent() - 50.0).abs() < 1e-9);
        assert!((Eval::Cp(100).win_percent() + Eval::Cp(-100).win_percent() - 100.0).abs() < 1e-9);
        assert_eq!(Eval::Mate(2).win_percent(), 100.0);
        assert_eq!(Eval::Mate(-2).win_percent(), 0.0);
    }

    #[test]
    fn zero_loss_is_full_accuracy() {
        assert!((move_accuracy(0.0) - 100.0).abs() < 0.01);
        assert!(move_accuracy(100.0) < move_accuracy(10.0));
    }

    #[test]
    fn classifies_common_mistakes() {
        let best = assess_move(Eval::Cp(20), Eval::Cp(20), true, false, None);
        assert_eq!(best.class, MoveClass::Best);
        let blunder = assess_move(Eval::Cp(20), Eval::Cp(-600), false, false, None);
        assert_eq!(blunder.class, MoveClass::Blunder);
        assert!(blunder.cp_loss > 500);
        let inexact = assess_move(Eval::Cp(20), Eval::Cp(-150), false, false, None);
        assert!(matches!(
            inexact.class,
            MoveClass::Inaccuracy | MoveClass::Mistake
        ));
        let book = assess_move(Eval::Cp(20), Eval::Cp(20), false, true, None);
        assert_eq!(book.class, MoveClass::Book);
    }

    #[test]
    fn brilliant_requires_a_real_sacrifice() {
        let no_sac = assess_move(Eval::Cp(50), Eval::Cp(40), true, false, Some(0));
        assert_eq!(no_sac.class, MoveClass::Best);
        let sac = assess_move(Eval::Cp(150), Eval::Cp(100), true, false, Some(300));
        assert_eq!(sac.class, MoveClass::Brilliant);
    }

    #[test]
    fn accuracy_average() {
        assert!((game_accuracy(&[100.0, 80.0]) - 90.0).abs() < 1e-9);
        assert_eq!(game_accuracy(&[]), 0.0);
    }
}
