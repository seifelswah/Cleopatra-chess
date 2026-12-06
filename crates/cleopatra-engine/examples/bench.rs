use chess_core::Position;
use cleopatra_engine::{search, SearchLimits, SearchOptions, Style};
use std::time::Instant;

fn main() {
    let pos = Position::startpos();
    for depth in 4..=7 {
        let start = Instant::now();
        let r = search(&pos, SearchOptions { limits: SearchLimits { depth, movetime_ms: Some(5_000), nodes: None }, style: Style::Balanced, randomness_cp: 0, random_chance: 0.0 });
        println!("depth {} reached {} score {} nodes {} time {:?} best {:?}", depth, r.depth, r.score, r.nodes, start.elapsed(), r.best_move.map(|m| m.to_uci()));
    }
}
