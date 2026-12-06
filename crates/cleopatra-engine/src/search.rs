//! A compact, original alpha-beta engine.
//!
//! It exists so Cleopatra Chess is fully playable and analysable without
//! Stockfish installed. It is single-threaded by design (low-end hardware),
//! honours node/time/depth limits, always returns a legal move, and exposes
//! its candidate scores for strength-limited bot play.

use chess_core::{Move, Position};
use crate::eval::{evaluate, Style};
use std::time::{Duration, Instant};

pub const MATE: i32 = 900_000;
pub const INF: i32 = 1_000_000;
const MAX_PLY: usize = 96;
const TT_BITS: usize = 19;
const TT_SIZE: usize = 1 << TT_BITS;
const TT_MASK: usize = TT_SIZE - 1;
const MATE_THRESHOLD: i32 = MATE - 1_000;

#[derive(Clone, Copy, Debug)]
pub struct SearchLimits {
    pub depth: u8,
    pub movetime_ms: Option<u64>,
    pub nodes: Option<u64>,
}

impl SearchLimits {
    pub fn depth(depth: u8) -> Self {
        Self {
            depth,
            movetime_ms: None,
            nodes: None,
        }
    }

    pub fn movetime(milliseconds: u64) -> Self {
        Self {
            depth: 20,
            movetime_ms: Some(milliseconds),
            nodes: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SearchOptions {
    pub limits: SearchLimits,
    pub style: Style,
    /// Pick among moves this many centipawns worse than the best.
    pub randomness_cp: i32,
    /// Probability (0..1) of playing a uniformly random legal move.
    pub random_chance: f32,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            limits: SearchLimits::depth(5),
            style: Style::Balanced,
            randomness_cp: 0,
            random_chance: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Beginner,
    Intermediate,
    Advanced,
    Expert,
}

impl Level {
    pub fn options(self) -> SearchOptions {
        match self {
            Level::Beginner => SearchOptions {
                limits: SearchLimits {
                    depth: 2,
                    movetime_ms: Some(150),
                    nodes: None,
                },
                style: Style::Balanced,
                randomness_cp: 260,
                random_chance: 0.30,
            },
            Level::Intermediate => SearchOptions {
                limits: SearchLimits {
                    depth: 3,
                    movetime_ms: Some(600),
                    nodes: None,
                },
                style: Style::Solid,
                randomness_cp: 90,
                random_chance: 0.06,
            },
            Level::Advanced => SearchOptions {
                limits: SearchLimits {
                    depth: 5,
                    movetime_ms: Some(1_500),
                    nodes: None,
                },
                style: Style::Balanced,
                randomness_cp: 25,
                random_chance: 0.0,
            },
            Level::Expert => SearchOptions {
                limits: SearchLimits {
                    depth: 7,
                    movetime_ms: Some(3_000),
                    nodes: None,
                },
                style: Style::Aggressive,
                randomness_cp: 0,
                random_chance: 0.0,
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    /// Centipawns from the root side-to-move's perspective.
    pub score: i32,
    /// Positive when the root side to move mates.
    pub mate_in: Option<i32>,
    pub depth: u8,
    pub nodes: u64,
    pub time_ms: u64,
    pub pv: Vec<Move>,
    pub candidates: Vec<(Move, i32)>,
}

impl SearchResult {
    pub fn is_mate(&self) -> bool {
        self.mate_in.is_some()
    }
}

#[derive(Clone, Copy, Default)]
struct Entry {
    key: u64,
    depth: i16,
    score: i32,
    bound: u8,
    best: Option<Move>,
}

const BOUND_EXACT: u8 = 1;
const BOUND_LOWER: u8 = 2;
const BOUND_UPPER: u8 = 3;

struct Context {
    tt: Vec<Entry>,
    killers: [[Option<Move>; 2]; MAX_PLY],
    history: [[i32; 64]; 64],
    hashes: Vec<u64>,
    nodes: u64,
    stopped: bool,
    started: Instant,
    movetime: Option<Duration>,
    node_limit: Option<u64>,
    style: Style,
    rng: u64,
}

impl Context {
    fn new(style: Style, movetime: Option<Duration>, node_limit: Option<u64>, seed: u64) -> Self {
        Self {
            tt: vec![Entry::default(); TT_SIZE],
            killers: [[None; 2]; MAX_PLY],
            history: [[0; 64]; 64],
            hashes: Vec::with_capacity(MAX_PLY),
            nodes: 0,
            stopped: false,
            started: Instant::now(),
            movetime,
            node_limit,
            style,
            rng: seed | 1,
        }
    }

    fn next_random(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    fn should_stop(&mut self) -> bool {
        if self.stopped {
            return true;
        }
        if let Some(limit) = self.node_limit {
            if self.nodes >= limit {
                self.stopped = true;
                return true;
            }
        }
        if self.nodes & 2047 == 0 {
            if let Some(limit) = self.movetime {
                if self.started.elapsed() >= limit {
                    self.stopped = true;
                    return true;
                }
            }
        }
        false
    }

    fn is_repetition(&self, halfmove: u16) -> bool {
        if self.hashes.len() < 2 {
            return false;
        }
        let current = *self.hashes.last().unwrap();
        let window = (halfmove as usize).min(self.hashes.len().saturating_sub(1));
        let start = self.hashes.len() - 1 - window;
        let occurrences = self.hashes[start..].iter().filter(|h| **h == current).count();
        occurrences >= 2
    }

    fn probe(&self, key: u64, depth: i32, ply: i32, alpha: i32, beta: i32) -> Option<i32> {
        let entry = &self.tt[(key as usize) & TT_MASK];
        if entry.key != key || (entry.depth as i32) < depth {
            return None;
        }
        let score = unadjust_mate(entry.score, ply);
        match entry.bound {
            BOUND_EXACT => Some(score),
            BOUND_LOWER if score >= beta => Some(score),
            BOUND_UPPER if score <= alpha => Some(score),
            _ => None,
        }
    }

    fn tt_move(&self, key: u64) -> Option<Move> {
        let entry = &self.tt[(key as usize) & TT_MASK];
        if entry.key == key {
            entry.best
        } else {
            None
        }
    }

    fn store(&mut self, key: u64, depth: i32, score: i32, bound: u8, best: Option<Move>, ply: i32) {
        let index = (key as usize) & TT_MASK;
        let existing = &self.tt[index];
        if existing.key == key && (existing.depth as i32) > depth {
            return;
        }
        self.tt[index] = Entry {
            key,
            depth: depth as i16,
            score: adjust_mate(score, ply),
            bound,
            best,
        };
    }

    fn order_score(&self, pos: &Position, mv: Move, tt: Option<Move>, ply: usize) -> i32 {
        if Some(mv) == tt {
            return 1_000_000;
        }
        let mut score = 0;
        if mv.is_capture() {
            let victim = pos
                .piece_at(mv.to)
                .map(|p| p.kind.value())
                .unwrap_or(100);
            let attacker = pos.piece_at(mv.from).map(|p| p.kind.value()).unwrap_or(100);
            score += 100_000 + victim * 10 - attacker;
        }
        if let Some(promo) = mv.promotion {
            score += 90_000 + promo.value();
        }
        if ply < MAX_PLY {
            if self.killers[ply][0] == Some(mv) {
                score += 80_000;
            } else if self.killers[ply][1] == Some(mv) {
                score += 79_000;
            }
        }
        score += self.history[mv.from.index()][mv.to.index()].min(10_000);
        score
    }

    fn ordered_moves(
        &self,
        pos: &Position,
        tt: Option<Move>,
        ply: usize,
        captures_only: bool,
        in_check: bool,
    ) -> Vec<Move> {
        let mut moves = pos.pseudo_moves();
        if captures_only && !in_check {
            moves.retain(|m| m.is_capture() || m.promotion.is_some());
        }
        moves.sort_unstable_by_key(|mv| -self.order_score(pos, *mv, tt, ply));
        moves
    }

    fn negamax(
        &mut self,
        pos: &mut Position,
        mut depth: i32,
        mut alpha: i32,
        beta: i32,
        ply: usize,
    ) -> i32 {
        if let Some(entry) = self.probe(pos.hash(), depth, ply as i32, alpha, beta) {
            return entry;
        }
        self.nodes += 1;
        if self.should_stop() {
            return 0;
        }
        if ply >= MAX_PLY - 1 {
            return evaluate(pos, self.style);
        }
        if self.is_repetition(pos.halfmove_clock()) || pos.halfmove_clock() >= 100 {
            return 0;
        }

        let in_check = pos.is_check();
        if in_check && depth > 0 && depth < 5 {
            depth += 1;
        }
        if depth <= 0 {
            return self.quiescence(pos, alpha, beta, ply);
        }

        let alpha_orig = alpha;
        let tt_move = self.tt_move(pos.hash());
        let moves = self.ordered_moves(pos, tt_move, ply, false, in_check);
        let us = pos.side_to_move();
        let mut best_score = -INF;
        let mut best_move = None;
        let mut legal_count = 0;

        for mv in moves {
            let undo = pos.make_move(mv);
            if pos.in_check(us) {
                pos.unmake_move(mv, undo);
                continue;
            }
            legal_count += 1;
            self.hashes.push(pos.hash());
            let score = -self.negamax(pos, depth - 1, -beta, -alpha, ply + 1);
            self.hashes.pop();
            pos.unmake_move(mv, undo);
            if self.stopped {
                return 0;
            }
            if score > best_score {
                best_score = score;
                best_move = Some(mv);
            }
            if score > alpha {
                alpha = score;
            }
            if alpha >= beta {
                if !mv.is_capture() && ply < MAX_PLY {
                    if self.killers[ply][0] != Some(mv) {
                        self.killers[ply][1] = self.killers[ply][0];
                        self.killers[ply][0] = Some(mv);
                    }
                    let slot = &mut self.history[mv.from.index()][mv.to.index()];
                    *slot = (*slot + depth * depth).min(50_000);
                }
                break;
            }
        }

        if legal_count == 0 {
            return if in_check { -MATE + ply as i32 } else { 0 };
        }
        let bound = if best_score <= alpha_orig {
            BOUND_UPPER
        } else if best_score >= beta {
            BOUND_LOWER
        } else {
            BOUND_EXACT
        };
        self.store(pos.hash(), depth, best_score, bound, best_move, ply as i32);
        best_score
    }

    fn quiescence(
        &mut self,
        pos: &mut Position,
        mut alpha: i32,
        beta: i32,
        ply: usize,
    ) -> i32 {
        self.nodes += 1;
        if self.should_stop() {
            return 0;
        }
        if ply >= MAX_PLY - 1 {
            return evaluate(pos, self.style);
        }
        if pos.halfmove_clock() >= 100 {
            return 0;
        }
        let in_check = pos.is_check();
        let mut best = -INF;
        if !in_check {
            best = evaluate(pos, self.style);
            if best >= beta {
                return best;
            }
            if best > alpha {
                alpha = best;
            }
        }

        let tt_move = self.tt_move(pos.hash());
        let moves = self.ordered_moves(pos, tt_move, ply, true, in_check);
        let us = pos.side_to_move();
        let mut legal_count = 0;
        for mv in moves {
            let undo = pos.make_move(mv);
            if pos.in_check(us) {
                pos.unmake_move(mv, undo);
                continue;
            }
            legal_count += 1;
            self.hashes.push(pos.hash());
            let score = -self.quiescence(pos, -beta, -alpha, ply + 1);
            self.hashes.pop();
            pos.unmake_move(mv, undo);
            if self.stopped {
                return 0;
            }
            if score > best {
                best = score;
            }
            if score > alpha {
                alpha = score;
            }
            if alpha >= beta {
                break;
            }
        }
        if in_check && legal_count == 0 {
            return -MATE + ply as i32;
        }
        best
    }
}

fn adjust_mate(score: i32, ply: i32) -> i32 {
    if score > MATE_THRESHOLD {
        score + ply
    } else if score < -MATE_THRESHOLD {
        score - ply
    } else {
        score
    }
}

fn unadjust_mate(score: i32, ply: i32) -> i32 {
    if score > MATE_THRESHOLD {
        score - ply
    } else if score < -MATE_THRESHOLD {
        score + ply
    } else {
        score
    }
}

fn mate_in(score: i32) -> Option<i32> {
    if score > MATE_THRESHOLD {
        Some((MATE - score + 1) / 2)
    } else if score < -MATE_THRESHOLD {
        Some(-((MATE + score + 1) / 2))
    } else {
        None
    }
}

fn extract_pv(pos: &Position, ctx: &Context, max_depth: u8) -> Vec<Move> {
    let mut p = pos.clone();
    let mut pv = Vec::new();
    for _ in 0..max_depth {
        let entry = &ctx.tt[(p.hash() as usize) & TT_MASK];
        if entry.key != p.hash() {
            break;
        }
        let Some(mv) = entry.best else { break };
        if !p.is_legal(mv) {
            break;
        }
        pv.push(mv);
        p.make_move(mv);
    }
    pv
}

/// Search a position and return the best move plus diagnostics.
pub fn search(pos: &Position, options: SearchOptions) -> SearchResult {
    let started = Instant::now();
    let all_legal = pos.legal_moves();
    if all_legal.is_empty() {
        return SearchResult {
            best_move: None,
            score: 0,
            mate_in: None,
            depth: 0,
            nodes: 0,
            time_ms: 0,
            pv: Vec::new(),
            candidates: Vec::new(),
        };
    }
    if all_legal.len() == 1 {
        return SearchResult {
            best_move: Some(all_legal[0]),
            score: evaluate(pos, options.style),
            mate_in: None,
            depth: 1,
            nodes: 1,
            time_ms: started.elapsed().as_millis() as u64,
            pv: vec![all_legal[0]],
            candidates: vec![(all_legal[0], evaluate(pos, options.style))],
        };
    }

    let seed = pos.hash() ^ 0x9E37_79B9_7F4A_7C15;
    let mut ctx = Context::new(
        options.style,
        options.limits.movetime_ms.map(Duration::from_millis),
        options.limits.nodes,
        seed,
    );
    let mut root = pos.clone();
    ctx.hashes.push(root.hash());

    let max_depth = options.limits.depth.clamp(1, 18);
    let mut best_move = all_legal[0];
    let mut best_score = evaluate(&root, options.style);
    let mut reached_depth = 0u8;
    let mut candidates: Vec<(Move, i32)> = Vec::new();
    let mut pv = Vec::new();

    for depth in 1..=max_depth {
        let mut alpha = -INF;
        let mut iteration_best: Option<Move> = None;
        let mut iteration_score = -INF;
        let mut iteration_candidates = Vec::new();
        let tt_move = ctx.tt_move(root.hash());
        let moves = ctx.ordered_moves(&root, tt_move, 0, false, root.is_check());

        for mv in moves {
            let us = root.side_to_move();
            let undo = root.make_move(mv);
            if root.in_check(us) {
                root.unmake_move(mv, undo);
                continue;
            }
            ctx.hashes.push(root.hash());
            let score = -ctx.negamax(
                &mut root,
                depth as i32 - 1,
                -INF,
                -alpha,
                1,
            );
            ctx.hashes.pop();
            root.unmake_move(mv, undo);
            if ctx.stopped {
                break;
            }
            iteration_candidates.push((mv, score));
            if score > iteration_score {
                iteration_score = score;
                iteration_best = Some(mv);
            }
            if score > alpha {
                alpha = score;
            }
        }

        if ctx.stopped && depth > 1 {
            break;
        }
        if let Some(mv) = iteration_best {
            best_move = mv;
            best_score = iteration_score;
            reached_depth = depth;
            pv = extract_pv(pos, &ctx, depth + 2);
            if pv.first() != Some(&best_move) {
                pv.insert(0, best_move);
            }
            ctx.store(root.hash(), depth as i32, best_score, BOUND_EXACT, Some(best_move), 0);
            candidates = iteration_candidates;
            if mate_in(best_score).is_some_and(|n| n <= 3) {
                break;
            }
        }
        if ctx.stopped {
            break;
        }
    }

    // Strength limiting: deliberately weaker bots sometimes choose a worse
    // legal move. This is transparent: it is a difficulty setting, not a bug.
    let mut chosen = best_move;
    let mut chosen_score = best_score;
    if candidates.is_empty() {
        candidates.push((best_move, best_score));
    }
    candidates.sort_unstable_by_key(|(_, score)| -score);
    let forced_mate = mate_in(best_score).is_some_and(|n| n > 0);
    if !forced_mate {
        if options.random_chance > 0.0 {
            let r = ctx.next_random() as f64 / u64::MAX as f64;
            if r < options.random_chance as f64 {
                let idx = (ctx.next_random() as usize) % all_legal.len();
                chosen = all_legal[idx];
                chosen_score = best_score;
            }
        }
        if chosen == best_move && options.randomness_cp > 0 && candidates.len() > 1 {
            let threshold = best_score - options.randomness_cp;
            let pool: Vec<(Move, i32)> = candidates
                .iter()
                .copied()
                .filter(|(_, s)| *s >= threshold)
                .take(5)
                .collect();
            if pool.len() > 1 {
                let idx = (ctx.next_random() as usize) % pool.len();
                chosen = pool[idx].0;
                chosen_score = pool[idx].1;
            }
        }
    }

    if chosen != best_move {
        pv = vec![chosen];
    }

    SearchResult {
        best_move: Some(chosen),
        score: chosen_score,
        mate_in: if chosen == best_move { mate_in(best_score) } else { None },
        depth: reached_depth,
        nodes: ctx.nodes,
        time_ms: started.elapsed().as_millis() as u64,
        pv,
        candidates,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(fen: &str, depth: u8) -> SearchResult {
        let pos = Position::from_fen(fen).unwrap();
        search(
            &pos,
            SearchOptions {
                limits: SearchLimits::depth(depth),
                ..SearchOptions::default()
            },
        )
    }

    #[test]
    fn finds_mate_in_one() {
        let r = result("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1", 2);
        assert_eq!(r.best_move.unwrap().to_uci(), "a1a8");
        assert!(r.mate_in.is_some(), "score {}", r.score);
    }

    #[test]
    fn takes_a_free_queen() {
        let r = result("4k3/8/8/8/8/8/4q3/3QK3 w - - 0 1", 3);
        assert_eq!(r.best_move.unwrap().to_uci(), "d1e2");
    }

    #[test]
    fn returns_legal_moves_and_respects_node_limit() {
        let pos = Position::startpos();
        let r = search(
            &pos,
            SearchOptions {
                limits: SearchLimits {
                    depth: 10,
                    movetime_ms: None,
                    nodes: Some(500),
                },
                ..SearchOptions::default()
            },
        );
        assert!(r.best_move.is_some());
        assert!(pos.is_legal(r.best_move.unwrap()));
        assert!(r.nodes >= 500);
        assert!(r.nodes < 50_000, "node limit ignored: {}", r.nodes);
    }

    #[test]
    fn self_play_produces_only_legal_moves() {
        let mut pos = Position::startpos();
        let mut plies = 0;
        while pos.outcome().is_none() && plies < 60 {
            let r = search(
                &pos,
                SearchOptions {
                    limits: SearchLimits {
                        depth: 2,
                        movetime_ms: Some(80),
                        nodes: None,
                    },
                    style: Style::Balanced,
                    randomness_cp: 0,
                    random_chance: 0.0,
                },
            );
            let mv = r.best_move.expect("engine must move");
            assert!(pos.is_legal(mv), "illegal engine move {mv}");
            pos.make_move(mv);
            plies += 1;
        }
        assert!(plies > 0);
    }

    #[test]
    fn reports_mate_against_side_to_move() {
        let r = result("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1", 1);
        assert!(r.best_move.is_none());
    }

    #[test]
    fn search_is_deterministic_without_randomness() {
        let fen = "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4";
        let a = result(fen, 4);
        let b = result(fen, 4);
        assert_eq!(a.best_move, b.best_move);
        assert_eq!(a.score, b.score);
    }
}
