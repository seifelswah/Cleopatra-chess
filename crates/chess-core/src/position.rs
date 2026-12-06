//! Board representation, legal move generation, make/unmake and game state.

use crate::types::*;
use crate::zobrist;
use std::fmt;

const KNIGHT_DELTAS: [(i8, i8); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];
const KING_DELTAS: [(i8, i8); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
const BISHOP_DIRS: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
const ROOK_DIRS: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// State needed to reverse a move exactly.
#[derive(Clone, Copy, Debug)]
pub struct Undo {
    captured: Option<Piece>,
    captured_sq: Option<Square>,
    castling: CastlingRights,
    ep: Option<Square>,
    halfmove: u16,
    fullmove: u32,
    hash: u64,
}

/// A complete legal chess position.
#[derive(Clone)]
pub struct Position {
    board: [Option<Piece>; 64],
    side: Color,
    castling: CastlingRights,
    ep: Option<Square>,
    halfmove: u16,
    fullmove: u32,
    white_king: Square,
    black_king: Square,
    hash: u64,
}

impl Default for Position {
    fn default() -> Self {
        Self::startpos()
    }
}

impl fmt::Debug for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_fen())
    }
}

impl Position {
    pub fn startpos() -> Self {
        let mut board = [None; 64];
        let back = [
            PieceKind::Rook,
            PieceKind::Knight,
            PieceKind::Bishop,
            PieceKind::Queen,
            PieceKind::King,
            PieceKind::Bishop,
            PieceKind::Knight,
            PieceKind::Rook,
        ];
        for (file, kind) in back.iter().enumerate() {
            board[file] = Some(Piece::new(Color::White, *kind));
            board[56 + file] = Some(Piece::new(Color::Black, *kind));
        }
        for file in 0..8 {
            board[8 + file] = Some(Piece::new(Color::White, PieceKind::Pawn));
            board[48 + file] = Some(Piece::new(Color::Black, PieceKind::Pawn));
        }
        let mut pos = Self {
            board,
            side: Color::White,
            castling: CastlingRights(
                CastlingRights::WHITE_KING
                    | CastlingRights::WHITE_QUEEN
                    | CastlingRights::BLACK_KING
                    | CastlingRights::BLACK_QUEEN,
            ),
            ep: None,
            halfmove: 0,
            fullmove: 1,
            white_king: Square::E1,
            black_king: Square::E8,
            hash: 0,
        };
        pos.hash = pos.compute_hash();
        pos
    }

    /// Build from a FEN string. Rejects positions with missing/duplicate kings,
    /// impossible pawn placement, or a side-not-to-move already in check.
    pub fn from_fen(fen: &str) -> Result<Self, ChessError> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if fields.len() < 4 || fields.len() > 6 {
            return Err(ChessError::InvalidFen(
                "expected 4 to 6 space-separated fields".into(),
            ));
        }

        let mut board = [None; 64];
        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 8 {
            return Err(ChessError::InvalidFen("expected 8 ranks".into()));
        }
        for (row, text) in ranks.iter().enumerate() {
            let rank = 7u8 - row as u8;
            let mut file = 0u8;
            for c in text.chars() {
                if let Some(skip) = c.to_digit(10) {
                    if skip == 0 || skip > 8 {
                        return Err(ChessError::InvalidFen("bad empty-square count".into()));
                    }
                    file += skip as u8;
                } else if let Some(piece) = Piece::from_fen_char(c) {
                    if file >= 8 {
                        return Err(ChessError::InvalidFen(format!("rank {rank} too long")));
                    }
                    let sq = Square::new(file, rank).unwrap();
                    if piece.kind == PieceKind::Pawn && (rank == 0 || rank == 7) {
                        return Err(ChessError::InvalidFen(
                            "pawns cannot stand on the first or last rank".into(),
                        ));
                    }
                    board[sq.index()] = Some(piece);
                    file += 1;
                } else {
                    return Err(ChessError::InvalidFen(format!("unknown piece '{c}'")));
                }
                if file > 8 {
                    return Err(ChessError::InvalidFen(format!("rank {rank} too long")));
                }
            }
            if file != 8 {
                return Err(ChessError::InvalidFen(format!(
                    "rank {rank} has {file} squares"
                )));
            }
        }

        let side = match fields[1] {
            "w" => Color::White,
            "b" => Color::Black,
            other => {
                return Err(ChessError::InvalidFen(format!(
                    "invalid side to move '{other}'"
                )))
            }
        };

        let mut white_king = None;
        let mut black_king = None;
        for (index, piece) in board.iter().enumerate() {
            if let Some(p) = piece {
                if p.kind == PieceKind::King {
                    let sq = Square::from_index(index as u8).unwrap();
                    match p.color {
                        Color::White if white_king.is_none() => white_king = Some(sq),
                        Color::Black if black_king.is_none() => black_king = Some(sq),
                        _ => {
                            return Err(ChessError::InvalidFen(
                                "more than one king for a colour".into(),
                            ))
                        }
                    }
                }
            }
        }
        let (Some(white_king), Some(black_king)) = (white_king, black_king) else {
            return Err(ChessError::InvalidFen("both kings are required".into()));
        };

        let mut castling = CastlingRights::NONE;
        if fields[2] != "-" {
            for c in fields[2].chars() {
                match c {
                    'K' => castling.0 |= CastlingRights::WHITE_KING,
                    'Q' => castling.0 |= CastlingRights::WHITE_QUEEN,
                    'k' => castling.0 |= CastlingRights::BLACK_KING,
                    'q' => castling.0 |= CastlingRights::BLACK_QUEEN,
                    _ => {
                        return Err(ChessError::InvalidFen(format!(
                            "invalid castling flag '{c}'"
                        )))
                    }
                }
            }
        }
        // Sanitise rights against the actual board so a malformed FEN cannot
        // generate a move that teleports a rook.
        if !(board[Square::E1.index()]
            == Some(Piece::new(Color::White, PieceKind::King))
            && board[Square::H1.index()]
                == Some(Piece::new(Color::White, PieceKind::Rook)))
        {
            castling.remove(CastlingRights::WHITE_KING);
        }
        if !(board[Square::E1.index()]
            == Some(Piece::new(Color::White, PieceKind::King))
            && board[Square::A1.index()]
                == Some(Piece::new(Color::White, PieceKind::Rook)))
        {
            castling.remove(CastlingRights::WHITE_QUEEN);
        }
        if !(board[Square::E8.index()]
            == Some(Piece::new(Color::Black, PieceKind::King))
            && board[Square::H8.index()]
                == Some(Piece::new(Color::Black, PieceKind::Rook)))
        {
            castling.remove(CastlingRights::BLACK_KING);
        }
        if !(board[Square::E8.index()]
            == Some(Piece::new(Color::Black, PieceKind::King))
            && board[Square::A8.index()]
                == Some(Piece::new(Color::Black, PieceKind::Rook)))
        {
            castling.remove(CastlingRights::BLACK_QUEEN);
        }

        let ep = if fields[3] == "-" {
            None
        } else {
            let sq = Square::from_uci(fields[3]).ok_or_else(|| {
                ChessError::InvalidFen(format!("invalid en passant square '{}'", fields[3]))
            })?;
            let expected_rank = if side == Color::White { 5 } else { 2 };
            if sq.rank() != expected_rank {
                return Err(ChessError::InvalidFen(
                    "en passant square is on the wrong rank".into(),
                ));
            }
            Some(sq)
        };

        let halfmove = fields
            .get(4)
            .map(|s| {
                s.parse::<u16>()
                    .map_err(|_| ChessError::InvalidFen("invalid halfmove clock".into()))
            })
            .transpose()?
            .unwrap_or(0);
        let fullmove = fields
            .get(5)
            .map(|s| {
                s.parse::<u32>()
                    .map_err(|_| ChessError::InvalidFen("invalid fullmove number".into()))
            })
            .transpose()?
            .unwrap_or(1)
            .max(1);

        let mut pos = Self {
            board,
            side,
            castling,
            ep,
            halfmove,
            fullmove,
            white_king,
            black_king,
            hash: 0,
        };
        if pos.in_check(side.opposite()) {
            return Err(ChessError::InvalidFen(
                "the side not to move is in check".into(),
            ));
        }
        pos.hash = pos.compute_hash();
        Ok(pos)
    }

    pub fn to_fen(&self) -> String {
        let mut fen = String::with_capacity(90);
        for rank in (0..8u8).rev() {
            let mut empty = 0;
            for file in 0..8u8 {
                let sq = Square::new(file, rank).unwrap();
                match self.piece_at(sq) {
                    Some(piece) => {
                        if empty > 0 {
                            fen.push_str(&empty.to_string());
                            empty = 0;
                        }
                        fen.push(piece.kind.fen_char(piece.color));
                    }
                    None => empty += 1,
                }
            }
            if empty > 0 {
                fen.push_str(&empty.to_string());
            }
            if rank > 0 {
                fen.push('/');
            }
        }
        fen.push(' ');
        fen.push(if self.side == Color::White { 'w' } else { 'b' });
        fen.push(' ');
        if self.castling.0 == 0 {
            fen.push('-');
        } else {
            if self.castling.has(CastlingRights::WHITE_KING) {
                fen.push('K');
            }
            if self.castling.has(CastlingRights::WHITE_QUEEN) {
                fen.push('Q');
            }
            if self.castling.has(CastlingRights::BLACK_KING) {
                fen.push('k');
            }
            if self.castling.has(CastlingRights::BLACK_QUEEN) {
                fen.push('q');
            }
        }
        fen.push(' ');
        match self.ep {
            Some(sq) => fen.push_str(&sq.to_uci()),
            None => fen.push('-'),
        }
        fen.push(' ');
        fen.push_str(&self.halfmove.to_string());
        fen.push(' ');
        fen.push_str(&self.fullmove.to_string());
        fen
    }

    #[inline]
    pub fn board(&self) -> &[Option<Piece>; 64] {
        &self.board
    }

    #[inline]
    pub fn piece_at(&self, sq: Square) -> Option<Piece> {
        self.board[sq.index()]
    }

    #[inline]
    pub fn side_to_move(&self) -> Color {
        self.side
    }

    #[inline]
    pub fn castling_rights(&self) -> CastlingRights {
        self.castling
    }

    #[inline]
    pub fn ep_square(&self) -> Option<Square> {
        self.ep
    }

    #[inline]
    pub fn halfmove_clock(&self) -> u16 {
        self.halfmove
    }

    #[inline]
    pub fn fullmove_number(&self) -> u32 {
        self.fullmove
    }

    #[inline]
    pub fn king_square(&self, color: Color) -> Square {
        match color {
            Color::White => self.white_king,
            Color::Black => self.black_king,
        }
    }

    #[inline]
    pub fn hash(&self) -> u64 {
        self.hash
    }

    fn set_king_square(&mut self, color: Color, sq: Square) {
        match color {
            Color::White => self.white_king = sq,
            Color::Black => self.black_king = sq,
        }
    }

    pub fn compute_hash(&self) -> u64 {
        let mut hash = 0u64;
        for (index, slot) in self.board.iter().enumerate() {
            if let Some(piece) = slot {
                hash ^= zobrist::piece_key(piece.color, piece.kind, index);
            }
        }
        if self.side == Color::Black {
            hash ^= zobrist::side_key();
        }
        hash ^= zobrist::castle_key(self.castling);
        if let Some(ep) = self.ep {
            if self.ep_capture_possible() {
                hash ^= zobrist::ep_key(ep.file());
            }
        }
        hash
    }

    fn ep_capture_possible(&self) -> bool {
        let Some(ep) = self.ep else { return false };
        let us = self.side;
        let Some(rank) = ep.rank().checked_sub(1).filter(|_| us == Color::White) else {
            if us == Color::Black {
                // Black captures downward: the ep target is on rank 2 and the
                // black pawn must stand on rank 3 (index 3).
                let pawn_rank = ep.rank() + 1;
                for file in [ep.file().wrapping_sub(1), ep.file() + 1] {
                    if file < 8 {
                        if let Some(sq) = Square::new(file, pawn_rank) {
                            if self.piece_at(sq) == Some(Piece::new(Color::Black, PieceKind::Pawn)) {
                                return true;
                            }
                        }
                    }
                }
            }
            return false;
        };
        for file in [ep.file().wrapping_sub(1), ep.file() + 1] {
            if file < 8 {
                if let Some(sq) = Square::new(file, rank) {
                    if self.piece_at(sq) == Some(Piece::new(Color::White, PieceKind::Pawn)) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Is `sq` attacked by any piece of colour `by`?
    pub fn is_attacked(&self, sq: Square, by: Color) -> bool {
        let file = sq.file() as i8;
        let rank = sq.rank() as i8;

        // Pawns: white attacks upward, so a white attacker sits one rank below.
        let pawn_rank = if by == Color::White { rank - 1 } else { rank + 1 };
        if (0..8).contains(&pawn_rank) {
            for df in [-1i8, 1] {
                let f = file + df;
                if (0..8).contains(&f) {
                    let s = Square::new(f as u8, pawn_rank as u8).unwrap();
                    if self.piece_at(s) == Some(Piece::new(by, PieceKind::Pawn)) {
                        return true;
                    }
                }
            }
        }

        for (df, dr) in KNIGHT_DELTAS {
            let f = file + df;
            let r = rank + dr;
            if (0..8).contains(&f) && (0..8).contains(&r) {
                let s = Square::new(f as u8, r as u8).unwrap();
                if self.piece_at(s) == Some(Piece::new(by, PieceKind::Knight)) {
                    return true;
                }
            }
        }

        for (df, dr) in KING_DELTAS {
            let f = file + df;
            let r = rank + dr;
            if (0..8).contains(&f) && (0..8).contains(&r) {
                let s = Square::new(f as u8, r as u8).unwrap();
                if self.piece_at(s) == Some(Piece::new(by, PieceKind::King)) {
                    return true;
                }
            }
        }

        for (dirs, kinds) in [
            (&BISHOP_DIRS[..], [PieceKind::Bishop, PieceKind::Queen]),
            (&ROOK_DIRS[..], [PieceKind::Rook, PieceKind::Queen]),
        ] {
            for (df, dr) in dirs {
                let mut f = file + df;
                let mut r = rank + dr;
                while (0..8).contains(&f) && (0..8).contains(&r) {
                    let s = Square::new(f as u8, r as u8).unwrap();
                    if let Some(piece) = self.piece_at(s) {
                        if piece.color == by && kinds.contains(&piece.kind) {
                            return true;
                        }
                        break;
                    }
                    f += df;
                    r += dr;
                }
            }
        }
        false
    }

    pub fn in_check(&self, color: Color) -> bool {
        self.is_attacked(self.king_square(color), color.opposite())
    }

    pub fn is_check(&self) -> bool {
        self.in_check(self.side)
    }

    /// Generate pseudo-legal moves. King safety is not yet filtered; use
    /// `legal_moves` for UI and external input, and filter with make/unmake in
    /// the search hot path.
    pub fn pseudo_moves(&self) -> Vec<Move> {
        let mut moves = Vec::with_capacity(48);
        let us = self.side;
        for (index, slot) in self.board.iter().enumerate() {
            let Some(piece) = *slot else { continue };
            if piece.color != us {
                continue;
            }
            let from = Square(index as u8);
            match piece.kind {
                PieceKind::Pawn => self.gen_pawn(from, piece, &mut moves),
                PieceKind::Knight => {
                    for (df, dr) in KNIGHT_DELTAS {
                        if let Some(to) = offset_square(from, df, dr) {
                            self.push_target(from, to, piece, &mut moves);
                        }
                    }
                }
                PieceKind::Bishop => {
                    for (df, dr) in BISHOP_DIRS {
                        self.gen_slider(from, df, dr, piece, &mut moves, false);
                    }
                }
                PieceKind::Rook => {
                    for (df, dr) in ROOK_DIRS {
                        self.gen_slider(from, df, dr, piece, &mut moves, false);
                    }
                }
                PieceKind::Queen => {
                    for (df, dr) in BISHOP_DIRS.iter().chain(ROOK_DIRS.iter()) {
                        self.gen_slider(from, *df, *dr, piece, &mut moves, false);
                    }
                }
                PieceKind::King => {
                    for (df, dr) in KING_DELTAS {
                        if let Some(to) = offset_square(from, df, dr) {
                            self.push_target(from, to, piece, &mut moves);
                        }
                    }
                    self.gen_castles(piece, &mut moves);
                }
            }
        }
        moves
    }

    fn push_target(&self, from: Square, to: Square, piece: Piece, moves: &mut Vec<Move>) {
        if let Some(target) = self.piece_at(to) {
            if target.color == piece.color {
                return;
            }
            let mut mv = Move::new(from, to);
            mv.flags |= Move::CAPTURE;
            moves.push(mv);
        } else {
            moves.push(Move::new(from, to));
        }
    }

    fn gen_slider(
        &self,
        from: Square,
        df: i8,
        dr: i8,
        piece: Piece,
        moves: &mut Vec<Move>,
        _knight: bool,
    ) {
        let mut f = from.file() as i8 + df;
        let mut r = from.rank() as i8 + dr;
        while (0..8).contains(&f) && (0..8).contains(&r) {
            let to = Square::new(f as u8, r as u8).unwrap();
            match self.piece_at(to) {
                Some(target) if target.color == piece.color => break,
                Some(_) => {
                    let mut mv = Move::new(from, to);
                    mv.flags |= Move::CAPTURE;
                    moves.push(mv);
                    break;
                }
                None => moves.push(Move::new(from, to)),
            }
            f += df;
            r += dr;
        }
    }

    fn gen_pawn(&self, from: Square, piece: Piece, moves: &mut Vec<Move>) {
        let dir: i8 = if piece.color == Color::White { 1 } else { -1 };
        let start_rank = if piece.color == Color::White { 1 } else { 6 };
        let promo_rank = if piece.color == Color::White { 7 } else { 0 };

        let one_rank = from.rank() as i8 + dir;
        if (0..8).contains(&one_rank) {
            let one = Square::new(from.file(), one_rank as u8).unwrap();
            if self.piece_at(one).is_none() {
                self.push_pawn_move(from, one, promo_rank, 0, moves);
                if from.rank() == start_rank {
                    let two_rank = one_rank + dir;
                    if (0..8).contains(&two_rank) {
                        let two = Square::new(from.file(), two_rank as u8).unwrap();
                        if self.piece_at(two).is_none() {
                            let mut mv = Move::new(from, two);
                            mv.flags |= Move::DOUBLE_PUSH;
                            moves.push(mv);
                        }
                    }
                }
            }
        }

        for df in [-1i8, 1] {
            let f = from.file() as i8 + df;
            if !(0..8).contains(&f) {
                continue;
            }
            let Some(to) = Square::new(f as u8, one_rank as u8) else {
                continue;
            };
            let target = self.piece_at(to);
            if let Some(target_piece) = target {
                if target_piece.color != piece.color {
                    self.push_pawn_move(from, to, promo_rank, Move::CAPTURE, moves);
                }
            } else if self.ep == Some(to) {
                self.push_pawn_move(from, to, promo_rank, Move::CAPTURE | Move::EN_PASSANT, moves);
            }
        }
    }

    fn push_pawn_move(
        &self,
        from: Square,
        to: Square,
        promo_rank: u8,
        flags: u8,
        moves: &mut Vec<Move>,
    ) {
        if to.rank() == promo_rank {
            for kind in [
                PieceKind::Queen,
                PieceKind::Rook,
                PieceKind::Bishop,
                PieceKind::Knight,
            ] {
                moves.push(Move {
                    from,
                    to,
                    promotion: Some(kind),
                    flags,
                });
            }
        } else {
            moves.push(Move {
                from,
                to,
                promotion: None,
                flags,
            });
        }
    }

    fn gen_castles(&self, king: Piece, moves: &mut Vec<Move>) {
        let color = king.color;
        let rank = if color == Color::White { 0 } else { 7 };
        let enemy = color.opposite();
        let e = Square::new(4, rank).unwrap();
        if self.king_square(color) != e || self.piece_at(e) != Some(king) {
            return;
        }
        if self.is_attacked(e, enemy) {
            return;
        }

        let (king_bit, queen_bit, rook_file) = match color {
            Color::White => (
                CastlingRights::WHITE_KING,
                CastlingRights::WHITE_QUEEN,
                (7u8, 0u8),
            ),
            Color::Black => (
                CastlingRights::BLACK_KING,
                CastlingRights::BLACK_QUEEN,
                (7u8, 0u8),
            ),
        };

        // King side: f, g empty; rook on h.
        let h = Square::new(rook_file.0, rank).unwrap();
        let f = Square::new(5, rank).unwrap();
        let g = Square::new(6, rank).unwrap();
        if self.castling.has(king_bit)
            && self.piece_at(h) == Some(Piece::new(color, PieceKind::Rook))
            && self.piece_at(f).is_none()
            && self.piece_at(g).is_none()
            && !self.is_attacked(f, enemy)
            && !self.is_attacked(g, enemy)
        {
            let mut mv = Move::new(e, g);
            mv.flags |= Move::CASTLE;
            moves.push(mv);
        }

        // Queen side: b, c, d empty; rook on a.
        let a = Square::new(rook_file.1, rank).unwrap();
        let b = Square::new(1, rank).unwrap();
        let c = Square::new(2, rank).unwrap();
        let d = Square::new(3, rank).unwrap();
        if self.castling.has(queen_bit)
            && self.piece_at(a) == Some(Piece::new(color, PieceKind::Rook))
            && self.piece_at(b).is_none()
            && self.piece_at(c).is_none()
            && self.piece_at(d).is_none()
            && !self.is_attacked(d, enemy)
            && !self.is_attacked(c, enemy)
        {
            let mut mv = Move::new(e, c);
            mv.flags |= Move::CASTLE;
            moves.push(mv);
        }
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        let us = self.side;
        let mut legal = Vec::with_capacity(48);
        for mv in self.pseudo_moves() {
            let mut copy = self.clone();
            copy.make_move(mv);
            if !copy.in_check(us) {
                legal.push(mv);
            }
        }
        legal
    }

    pub fn legal_moves_from(&self, from: Square) -> Vec<Move> {
        self.legal_moves()
            .into_iter()
            .filter(|mv| mv.from == from)
            .collect()
    }

    pub fn find_legal_move(
        &self,
        from: Square,
        to: Square,
        promotion: Option<PieceKind>,
    ) -> Option<Move> {
        self.legal_moves().into_iter().find(|mv| {
            mv.from == from && mv.to == to && mv.promotion == promotion
        })
    }

    pub fn is_legal(&self, mv: Move) -> bool {
        self.legal_moves().iter().any(|m| *m == mv)
    }

    /// Apply a move without checking legality. Callers handling external input
    /// must resolve the move through `legal_moves`/`find_legal_move` first.
    /// Returns the state needed by `unmake_move`.
    pub fn make_move(&mut self, mv: Move) -> Undo {
        let undo = Undo {
            captured: None,
            captured_sq: None,
            castling: self.castling,
            ep: self.ep,
            halfmove: self.halfmove,
            fullmove: self.fullmove,
            hash: self.hash,
        };
        let moving = self
            .board[mv.from.index()]
            .expect("make_move called on an empty square");
        let mut undo = undo;
        let us = moving.color;

        let mut captured = None;
        let mut captured_sq = None;
        if mv.is_en_passant() {
            let cap_sq = Square::new(mv.to.file(), mv.from.rank()).expect("valid ep square");
            captured = self.board[cap_sq.index()].take();
            captured_sq = Some(cap_sq);
        } else if let Some(piece) = self.board[mv.to.index()] {
            captured = Some(piece);
            captured_sq = Some(mv.to);
        }

        self.board[mv.from.index()] = None;
        let placed_kind = mv.promotion.unwrap_or(moving.kind);
        self.board[mv.to.index()] = Some(Piece::new(us, placed_kind));

        if moving.kind == PieceKind::King {
            self.set_king_square(us, mv.to);
            self.castling.clear_color(us);
        }
        if moving.kind == PieceKind::Rook {
            match (us, mv.from) {
                (Color::White, Square::A1) => self.castling.remove(CastlingRights::WHITE_QUEEN),
                (Color::White, Square::H1) => self.castling.remove(CastlingRights::WHITE_KING),
                (Color::Black, Square::A8) => self.castling.remove(CastlingRights::BLACK_QUEEN),
                (Color::Black, Square::H8) => self.castling.remove(CastlingRights::BLACK_KING),
                _ => {}
            }
        }
        if let Some(cap_sq) = captured_sq {
            match cap_sq {
                Square::A1 => self.castling.remove(CastlingRights::WHITE_QUEEN),
                Square::H1 => self.castling.remove(CastlingRights::WHITE_KING),
                Square::A8 => self.castling.remove(CastlingRights::BLACK_QUEEN),
                Square::H8 => self.castling.remove(CastlingRights::BLACK_KING),
                _ => {}
            }
        }

        if mv.is_castle() {
            let rank = mv.to.rank();
            let (rook_from, rook_to) = if mv.to.file() == 6 {
                (Square::new(7, rank).unwrap(), Square::new(5, rank).unwrap())
            } else {
                (Square::new(0, rank).unwrap(), Square::new(3, rank).unwrap())
            };
            let rook = self.board[rook_from.index()].take();
            debug_assert_eq!(rook, Some(Piece::new(us, PieceKind::Rook)));
            self.board[rook_to.index()] = rook;
        }

        self.ep = if mv.is_double_push() {
            Square::new(mv.from.file(), (mv.from.rank() + mv.to.rank()) / 2)
        } else {
            None
        };
        if moving.kind == PieceKind::Pawn || captured.is_some() {
            self.halfmove = 0;
        } else {
            self.halfmove = self.halfmove.saturating_add(1);
        }
        if us == Color::Black {
            self.fullmove = self.fullmove.saturating_add(1);
        }
        self.side = us.opposite();
        undo.captured = captured;
        undo.captured_sq = captured_sq;
        self.hash = self.compute_hash();
        undo
    }

    pub fn unmake_move(&mut self, mv: Move, undo: Undo) {
        self.side = self.side.opposite();
        let us = self.side;
        let moved_kind = if mv.promotion.is_some() {
            PieceKind::Pawn
        } else {
            self.board[mv.to.index()]
                .map(|p| p.kind)
                .unwrap_or(PieceKind::Pawn)
        };

        if mv.is_castle() {
            let rank = mv.to.rank();
            let (rook_from, rook_to) = if mv.to.file() == 6 {
                (Square::new(7, rank).unwrap(), Square::new(5, rank).unwrap())
            } else {
                (Square::new(0, rank).unwrap(), Square::new(3, rank).unwrap())
            };
            let rook = self.board[rook_to.index()].take();
            self.board[rook_from.index()] = rook;
        }

        self.board[mv.to.index()] = None;
        self.board[mv.from.index()] = Some(Piece::new(us, moved_kind));
        if let (Some(piece), Some(sq)) = (undo.captured, undo.captured_sq) {
            self.board[sq.index()] = Some(piece);
        }
        if moved_kind == PieceKind::King {
            self.set_king_square(us, mv.from);
        }
        self.castling = undo.castling;
        self.ep = undo.ep;
        self.halfmove = undo.halfmove;
        self.fullmove = undo.fullmove;
        self.hash = undo.hash;
    }

    /// Validate and apply an externally supplied move.
    pub fn try_move(&mut self, mv: Move) -> Result<(), ChessError> {
        let normalized = self
            .legal_moves()
            .into_iter()
            .find(|m| m.from == mv.from && m.to == mv.to && m.promotion == mv.promotion)
            .ok_or_else(|| ChessError::IllegalMove(mv.to_uci()))?;
        self.make_move(normalized);
        Ok(())
    }

    pub fn apply_uci(&mut self, text: &str) -> Result<Move, ChessError> {
        let mv = self.parse_uci(text)?;
        self.make_move(mv);
        Ok(mv)
    }

    pub fn parse_uci(&self, text: &str) -> Result<Move, ChessError> {
        let text = text.trim();
        if text.len() < 4 || text.len() > 5 {
            return Err(ChessError::InvalidUci(text.to_string()));
        }
        let from = Square::from_uci(&text[0..2])
            .ok_or_else(|| ChessError::InvalidUci(text.to_string()))?;
        let to = Square::from_uci(&text[2..4])
            .ok_or_else(|| ChessError::InvalidUci(text.to_string()))?;
        let promotion = if text.len() == 5 {
            PieceKind::from_letter(text.as_bytes()[4] as char)
                .filter(|k| !matches!(k, PieceKind::Pawn | PieceKind::King))
                .ok_or_else(|| ChessError::InvalidUci(text.to_string()))?
                .into()
        } else {
            None
        };
        self.find_legal_move(from, to, promotion)
            .ok_or_else(|| ChessError::IllegalMove(text.to_string()))
    }

    /// Checkmate/stalemate, automatic draw rules and insufficient material.
    pub fn outcome(&self) -> Option<Outcome> {
        let moves = self.legal_moves();
        if moves.is_empty() {
            return Some(if self.in_check(self.side) {
                Outcome::new(
                    if self.side == Color::White {
                        GameResult::Black
                    } else {
                        GameResult::White
                    },
                    EndReason::Checkmate,
                )
            } else {
                Outcome::new(GameResult::Draw, EndReason::Stalemate)
            });
        }
        if self.halfmove >= 100 {
            return Some(Outcome::new(GameResult::Draw, EndReason::FiftyMoveRule));
        }
        if self.is_insufficient_material() {
            return Some(Outcome::new(
                GameResult::Draw,
                EndReason::InsufficientMaterial,
            ));
        }
        None
    }

    /// As `outcome`, but also applies automatic threefold repetition.
    /// `history` should contain position hashes *before* the current position.
    pub fn outcome_with_history(&self, history: &[u64]) -> Option<Outcome> {
        if let Some(outcome) = self.outcome() {
            return Some(outcome);
        }
        let current = self.hash;
        let occurrences = history.iter().filter(|h| **h == current).count() + 1;
        if occurrences >= 3 {
            return Some(Outcome::new(
                GameResult::Draw,
                EndReason::ThreefoldRepetition,
            ));
        }
        None
    }

    pub fn is_insufficient_material(&self) -> bool {
        let mut knights = 0;
        let mut bishops = 0;
        let mut bishop_squares: Vec<(Color, bool)> = Vec::new();
        for (index, slot) in self.board.iter().enumerate() {
            let Some(piece) = slot else { continue };
            match piece.kind {
                PieceKind::Pawn | PieceKind::Rook | PieceKind::Queen => return false,
                PieceKind::Knight => knights += 1,
                PieceKind::Bishop => {
                    bishops += 1;
                    let light = Square(index as u8).is_light();
                    bishop_squares.push((piece.color, light));
                }
                PieceKind::King => {}
            }
        }
        if knights + bishops <= 1 {
            return true;
        }
        // Only bishops, one per side, all on the same square colour.
        if knights == 0
            && bishops == 2
            && bishop_squares.len() == 2
            && bishop_squares[0].0 != bishop_squares[1].0
            && bishop_squares[0].1 == bishop_squares[1].1
        {
            return true;
        }
        false
    }

    /// Material for one side in conventional centipawns (king excluded).
    pub fn material(&self, color: Color) -> i32 {
        self.board
            .iter()
            .flatten()
            .filter(|p| p.color == color && p.kind != PieceKind::King)
            .map(|p| p.kind.value())
            .sum()
    }

    pub fn piece_count(&self, color: Color, kind: PieceKind) -> u32 {
        self.board
            .iter()
            .flatten()
            .filter(|p| p.color == color && p.kind == kind)
            .count() as u32
    }

    pub fn has_non_pawn_material(&self, color: Color) -> bool {
        self.board.iter().flatten().any(|p| {
            p.color == color && !matches!(p.kind, PieceKind::Pawn | PieceKind::King)
        })
    }

    /// Apply a sequence of SAN moves (used by the opening book).
    pub fn apply_san_line(&mut self, line: &str) -> Result<(), ChessError> {
        for token in line.split_whitespace() {
            if token.is_empty() || token.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                continue;
            }
            if GameResult::parse(token).is_some() || token == "*" {
                break;
            }
            let mv = self.parse_san(token)?;
            self.make_move(mv);
        }
        Ok(())
    }

    pub fn perft(&self, depth: u8) -> u64 {
        if depth == 0 {
            return 1;
        }
        let mut nodes = 0;
        for mv in self.pseudo_moves() {
            let mut child = self.clone();
            child.make_move(mv);
            if child.in_check(self.side) {
                continue;
            }
            if depth == 1 {
                nodes += 1;
            } else {
                nodes += child.perft(depth - 1);
            }
        }
        nodes
    }
}

#[inline]
fn offset_square(from: Square, df: i8, dr: i8) -> Option<Square> {
    let file = from.file() as i8 + df;
    let rank = from.rank() as i8 + dr;
    if (0..8).contains(&file) && (0..8).contains(&rank) {
        Square::new(file as u8, rank as u8)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(fen: &str, depth: u8) -> u64 {
        Position::from_fen(fen).unwrap().perft(depth)
    }

    #[test]
    fn startpos_perft() {
        let pos = Position::startpos();
        assert_eq!(pos.perft(1), 20);
        assert_eq!(pos.perft(2), 400);
        assert_eq!(pos.perft(3), 8_902);
        assert_eq!(pos.perft(4), 197_281);
        assert_eq!(pos.perft(5), 4_865_609);
    }

    #[test]
    fn kiwipete_perft() {
        let fen = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        assert_eq!(perft(fen, 1), 48);
        assert_eq!(perft(fen, 2), 2_039);
        assert_eq!(perft(fen, 3), 97_862);
        assert_eq!(perft(fen, 4), 4_085_603);
    }

    #[test]
    fn position_three_perft() {
        let fen = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
        assert_eq!(perft(fen, 4), 43_238);
        assert_eq!(perft(fen, 5), 674_624);
    }

    #[test]
    fn position_four_perft() {
        let fen = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
        assert_eq!(perft(fen, 3), 9_467);
        assert_eq!(perft(fen, 4), 422_333);
    }

    #[test]
    fn en_passant_and_castling_perft() {
        let fen = "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3";
        let pos = Position::from_fen(fen).unwrap();
        assert!(pos.legal_moves().iter().any(|m| m.to_uci() == "e5f6" && m.is_en_passant()));
        let fen2 = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        assert_eq!(perft(fen2, 2), 568);
    }

    #[test]
    fn fen_roundtrip() {
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        let pos = Position::from_fen(start).unwrap();
        assert_eq!(pos.to_fen(), start);
        let after = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3";
        assert_eq!(Position::from_fen(after).unwrap().to_fen(), after);
    }

    #[test]
    fn rejects_illegal_fens() {
        assert!(Position::from_fen("8/8/8/8/8/8/8/8 w - - 0 1").is_err());
        assert!(Position::from_fen("8/8/8/8/8/8/8/K6k w - - 0 1").is_ok());
        assert!(Position::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1")
            .unwrap()
            .castling_rights()
            .has(CastlingRights::WHITE_KING));
    }

    #[test]
    fn checkmate_and_stalemate() {
        let mate = Position::from_fen("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        let outcome = mate.outcome().unwrap();
        assert_eq!(outcome.result, GameResult::White);
        assert_eq!(outcome.reason, EndReason::Checkmate);

        let stale = Position::from_fen("7k/5Q2/7K/8/8/8/8/8 b - - 0 1").unwrap();
        let outcome = stale.outcome().unwrap();
        assert_eq!(outcome.result, GameResult::Draw);
        assert_eq!(outcome.reason, EndReason::Stalemate);
    }

    #[test]
    fn insufficient_material() {
        assert!(Position::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 0 1")
            .unwrap()
            .is_insufficient_material());
        assert!(Position::from_fen("4k3/8/8/8/8/8/8/2B1K3 w - - 0 1")
            .unwrap()
            .is_insufficient_material());
        assert!(!Position::from_fen("4k3/8/8/8/8/8/P7/4K3 w - - 0 1")
            .unwrap()
            .is_insufficient_material());
    }

    #[test]
    fn hash_is_restored_by_unmake() {
        let mut pos = Position::startpos();
        for uci in ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "g8f6"] {
            let before = pos.hash();
            let mv = pos.parse_uci(uci).unwrap();
            let undo = pos.make_move(mv);
            pos.unmake_move(mv, undo);
            assert_eq!(pos.hash(), before);
            pos.make_move(mv);
        }
        let fen = pos.to_fen();
        assert_eq!(Position::from_fen(&fen).unwrap().hash(), pos.hash());
    }
}
