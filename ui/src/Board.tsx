import { useMemo } from "react";

const FILES = ["a", "b", "c", "d", "e", "f", "g", "h"];
const RANKS = ["8", "7", "6", "5", "4", "3", "2", "1"];

export const PIECE_NAMES: Record<string, string> = {
  p: "pawn",
  n: "knight",
  b: "bishop",
  r: "rook",
  q: "queen",
  k: "king",
};

export function pieceSrc(letter: string): string {
  const color = letter === letter.toUpperCase() ? "w" : "b";
  return `./pieces/chessnut/png/${color}${letter.toUpperCase()}.png`;
}

function squareColor(sq: string): "light" | "dark" {
  const file = FILES.indexOf(sq[0]);
  const rank = Number(sq[1]);
  return (file + rank) % 2 === 0 ? "light" : "dark";
}

function squareAt(col: number, row: number, flipped: boolean): string {
  const file = flipped ? 7 - col : col;
  // RANKS[0] is rank 8, so an unflipped board starts at index 0 and a
  // flipped board starts at index 7.
  const rank = flipped ? 7 - row : row;
  return `${FILES[file]}${RANKS[rank]}`;
}

function orientedIndex(sq: string, flipped: boolean): [number, number] {
  const file = FILES.indexOf(sq[0]);
  const row = RANKS.indexOf(sq[1]);
  return flipped ? [7 - file, 7 - row] : [file, row];
}

export interface BoardProps {
  fen: string;
  flipped: boolean;
  selected: string | null;
  targets: string[];
  lastMove: [string, string] | null;
  check: boolean;
  busy?: boolean;
  onSquare: (square: string) => void;
}

export function Board({
  fen,
  flipped,
  selected,
  targets,
  lastMove,
  check,
  busy,
  onSquare,
}: BoardProps) {
  const pieces = useMemo(() => parseBoard(fen), [fen]);

  const cells = useMemo(() => {
    const out: { square: string; col: number; row: number }[] = [];
    for (let row = 0; row < 8; row++) {
      for (let col = 0; col < 8; col++) {
        out.push({ square: squareAt(col, row, flipped), col, row });
      }
    }
    return out;
  }, [flipped]);

  // The king that is in check, so we can pulse its square.
  const checkSquare = useMemo(() => {
    if (!check) return null;
    const fields = fen.split(" ");
    const toMove = fields[1] === "b" ? "b" : "w";
    for (const [square, letter] of pieces) {
      if (letter === (toMove === "w" ? "K" : "k")) return square;
    }
    return null;
  }, [check, fen, pieces]);

  // Slide the piece that just moved, if it is still on the board.
  const slide = useMemo(() => {
    if (!lastMove) return null;
    const [from, to] = lastMove;
    const [fromCol, fromRow] = orientedIndex(from, flipped);
    const [toCol, toRow] = orientedIndex(to, flipped);
    return {
      square: to,
      dx: (fromCol - toCol) * 100,
      dy: (fromRow - toRow) * 100,
      key: `${from}${to}${fen}`,
    };
  }, [lastMove, flipped, fen]);

  const targetSet = useMemo(() => new Set(targets), [targets]);

  return (
    <div className="board" aria-label="Chess board">
      {cells.map(({ square, col, row }) => {
        const letter = pieces.get(square) ?? null;
        const isTarget = targetSet.has(square);
        const classes = ["sq", squareColor(square)];
        if (lastMove?.includes(square)) classes.push("last");
        if (selected === square) classes.push("selected");
        if (checkSquare === square) classes.push("check");

        const isSliding = slide?.square === square;

        return (
          <button
            key={square}
            className={classes.join(" ")}
            onClick={() => onSquare(square)}
            aria-label={`${square}${letter ? ` ${PIECE_NAMES[letter.toLowerCase()]}` : ""}`}
            disabled={busy}
          >
            {letter && (
              <img
                key={isSliding ? slide.key : `${square}-${letter}`}
                className={`piece${isSliding ? " sliding" : ""}${
                  selected === square ? " lifted" : ""
                }`}
                src={pieceSrc(letter)}
                alt=""
                draggable={false}
                style={
                  isSliding
                    ? {
                        "--dx": `${slide.dx}%`,
                        "--dy": `${slide.dy}%`,
                      } as React.CSSProperties
                    : undefined
                }
              />
            )}
            {isTarget &&
              (letter ? (
                <span className="hint-ring" />
              ) : (
                <span className="hint-dot" />
              ))}
            {col === 0 && (
              <span
                className="coord rank"
                style={{ color: squareColor(square) === "light" ? "#739552" : "#ebecd0" }}
              >
                {square[1]}
              </span>
            )}
            {row === 7 && (
              <span
                className="coord file"
                style={{ color: squareColor(square) === "light" ? "#739552" : "#ebecd0" }}
              >
                {square[0]}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}

export function parseBoard(fen: string): Map<string, string> {
  const map = new Map<string, string>();
  const [placement] = fen.split(" ");
  const rows = placement.split("/");
  rows.forEach((row, rowIndex) => {
    let file = 0;
    for (const ch of row) {
      if (/\d/.test(ch)) {
        file += Number(ch);
      } else {
        map.set(`${FILES[file]}${8 - rowIndex}`, ch);
        file += 1;
      }
    }
  });
  return map;
}
