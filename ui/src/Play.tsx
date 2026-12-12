import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, type ColorName, type GameView } from "./api";
import { Board, parseBoard, pieceSrc } from "./Board";
import {
  IconBack,
  IconDraw,
  IconFlag,
  IconFlip,
  IconHint,
  IconMore,
  IconUndo,
} from "./icons";

const LEVELS = ["Beginner", "Intermediate", "Advanced", "Expert"] as const;
type Level = (typeof LEVELS)[number];

const START_MINUTES = 10;

function formatClock(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

const START_COUNTS: Record<string, number> = {
  P: 8,
  N: 2,
  B: 2,
  R: 2,
  Q: 1,
  K: 1,
};

/** Pieces of `color` that are missing from the board, i.e. captured. */
function capturedFor(fen: string, color: "white" | "black"): string[] {
  const board = parseBoard(fen);
  const counts = new Map<string, number>();
  for (const letter of board.values()) {
    const isWhite = letter === letter.toUpperCase();
    if ((color === "white") !== isWhite) continue;
    const key = letter.toUpperCase();
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const out: string[] = [];
  for (const [kind, total] of Object.entries(START_COUNTS)) {
    const missing = total - (counts.get(kind) ?? 0);
    for (let i = 0; i < missing; i++) {
      out.push(color === "white" ? kind.toLowerCase() : kind);
    }
  }
  return out;
}

interface StartSheetProps {
  onClose: () => void;
  onStart: (level: Level, color: ColorName) => void;
}

function StartSheet({ onClose, onStart }: StartSheetProps) {
  const [level, setLevel] = useState<Level>("Intermediate");
  const [color, setColor] = useState<ColorName>("white");

  return (
    <div className="scrim" onClick={onClose}>
      <div className="sheet" onClick={(event) => event.stopPropagation()}>
        <div className="grab" />
        <h2>New game</h2>
        <div className="label">Opponent</div>
        <div className="chips">
          {LEVELS.map((option) => (
            <button
              key={option}
              className={`chip${level === option ? " on" : ""}`}
              onClick={() => setLevel(option)}
            >
              Stockfish · {option}
            </button>
          ))}
        </div>
        <div className="label">Play as</div>
        <div className="chips">
          <button
            className={`chip${color === "white" ? " on" : ""}`}
            onClick={() => setColor("white")}
          >
            White
          </button>
          <button
            className={`chip${color === "black" ? " on" : ""}`}
            onClick={() => setColor("black")}
          >
            Black
          </button>
        </div>
        <button className="primary" onClick={() => onStart(level, color)}>
          Start game
        </button>
      </div>
    </div>
  );
}

interface PlayProps {
  active: boolean;
  onExit: () => void;
}

export function Play({ active, onExit }: PlayProps) {
  const [view, setView] = useState<GameView | null>(null);
  const [sheetOpen, setSheetOpen] = useState(true);
  const [flipped, setFlipped] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [targets, setTargets] = useState<string[]>([]);
  const [thinking, setThinking] = useState(false);
  const [promotion, setPromotion] = useState<{ from: string; to: string } | null>(
    null,
  );
  const [clocks, setClocks] = useState({
    white: START_MINUTES * 60_000,
    black: START_MINUTES * 60_000,
  });
  const [toast, setToast] = useState<string | null>(null);
  const toastTimer = useRef<number | undefined>(undefined);
  const botTimer = useRef<number | undefined>(undefined);

  const say = useCallback((message: string) => {
    setToast(message);
    window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2200);
  }, []);

  useEffect(
    () => () => {
      window.clearTimeout(toastTimer.current);
      window.clearTimeout(botTimer.current);
    },
    [],
  );

  const runBot = useCallback(() => {
    setThinking(true);
    botTimer.current = window.setTimeout(async () => {
      try {
        setView(await api.botMove());
      } catch (error) {
        say(String(error));
      } finally {
        setThinking(false);
      }
    }, 240);
  }, [say]);

  const start = async (level: Level, color: ColorName) => {
    try {
      const next = await api.newBotGame(level, color);
      setView(next);
      setFlipped(color === "black");
      setSelected(null);
      setTargets([]);
      setClocks({ white: START_MINUTES * 60_000, black: START_MINUTES * 60_000 });
      setSheetOpen(false);
      if (next.turn !== next.userColor) runBot();
    } catch (error) {
      say(String(error));
    }
  };

  const playMove = async (from: string, to: string, promo?: string) => {
    try {
      setSelected(null);
      setTargets([]);
      const next = await api.playMove(from, to, promo ?? null);
      setView(next);
      if (!next.result && next.turn !== next.userColor) {
        runBot();
      }
    } catch (error) {
      say(String(error));
    }
  };

  const onSquare = async (square: string) => {
    if (!view || thinking || view.result) return;
    if (selected) {
      if (targets.includes(square)) {
        const board = parseBoard(view.fen);
        const piece = board.get(selected);
        const lastRank = square[1] === "8" || square[1] === "1";
        if (piece?.toLowerCase() === "p" && lastRank) {
          setPromotion({ from: selected, to: square });
          return;
        }
        await playMove(selected, square);
        return;
      }
      if (square === selected) {
        setSelected(null);
        setTargets([]);
        return;
      }
    }
    const board = parseBoard(view.fen);
    const piece = board.get(square);
    if (!piece) return;
    const color: ColorName =
      piece === piece.toUpperCase() ? "white" : "black";
    if (color !== view.turn || color !== view.userColor) return;
    setSelected(square);
    try {
      setTargets(await api.legalTargets(square));
    } catch (error) {
      setTargets([]);
      say(String(error));
    }
  };

  const undo = async () => {
    if (!view || thinking) return;
    try {
      const next = await api.undo();
      setView(next);
      setSelected(null);
      setTargets([]);
    } catch (error) {
      say(String(error));
    }
  };

  const hint = async () => {
    try {
      const [from, to] = await api.hint();
      setSelected(from);
      setTargets([to]);
    } catch (error) {
      say(String(error));
    }
  };

  const resign = async () => {
    try {
      setView(await api.resign());
      setSelected(null);
      setTargets([]);
    } catch (error) {
      say(String(error));
    }
  };

  const running = Boolean(
    active && view && !view.result && view.history.length > 0,
  );

  useEffect(() => {
    if (!running || !view) return;
    let last = performance.now();
    const id = window.setInterval(() => {
      const now = performance.now();
      const delta = now - last;
      last = now;
      setClocks((current) => ({
        ...current,
        [view.turn]: Math.max(0, current[view.turn] - delta),
      }));
    }, 200);
    return () => window.clearInterval(id);
  }, [running, view]);

  const userClock = view ? clocks[view.userColor] : 0;
  const opponentColor: ColorName = view?.userColor === "white" ? "black" : "white";
  const opponentClock = view ? clocks[opponentColor] : 0;
  const opponentLevel = view?.botLevel ?? "Intermediate";

  const captured = useMemo(() => {
    if (!view) return { byUser: [], byOpponent: [] as string[] };
    return {
      byUser: capturedFor(view.fen, opponentColor),
      byOpponent: capturedFor(view.fen, view.userColor),
    };
  }, [view, opponentColor]);

  const moves = useMemo(() => {
    if (!view) return [] as { number: number; white?: string; black?: string }[];
    const out: { number: number; white?: string; black?: string }[] = [];
    view.history.forEach((san, index) => {
      const number = Math.floor(index / 2) + 1;
      if (index % 2 === 0) out.push({ number, white: san });
      else out[out.length - 1].black = san;
    });
    return out;
  }, [view]);

  const lastMove = view?.lastMove ?? null;
  const showBoard = view != null;

  return (
    <div className="game-screen">
      <div className="topbar compact">
        <button className="icon-btn back" onClick={onExit} aria-label="Back">
          <IconBack />
        </button>
        <span className="title">
          {view ? `vs Stockfish · ${opponentLevel}` : "Play vs Bot"}
        </span>
        <div className="spacer" />
        <button
          className="icon-btn"
          onClick={() => setSheetOpen(true)}
          aria-label="New game options"
        >
          <IconMore />
        </button>
      </div>

      {!showBoard ? (
        <div className="empty-state" style={{ flex: 1 }}>
          Pick an opponent and a colour to start a game.
        </div>
      ) : (
        <>
          <div className="player-strip">
            <div className="avatar">
              <span style={{ fontSize: 13, fontWeight: 800 }}>SF</span>
            </div>
            <div className="who">
              <b>Stockfish</b>
              <span>{opponentLevel}</span>
              <span className="captured">
                {captured.byOpponent.slice(0, 10).map((letter, index) => (
                  <img key={`${letter}${index}`} src={pieceSrc(letter)} alt="" />
                ))}
              </span>
            </div>
            <div
              className={`clock${view.turn === opponentColor ? " active" : ""}${
                opponentClock < 30_000 ? " low" : ""
              }`}
            >
              {formatClock(opponentClock)}
            </div>
          </div>

          <div className="board-wrap">
            <Board
              fen={view.fen}
              flipped={flipped}
              selected={selected}
              targets={targets}
              lastMove={lastMove}
              check={view.inCheck}
              busy={thinking}
              onSquare={onSquare}
            />
            {promotion && (
              <div className="promo" onClick={() => setPromotion(null)}>
                <div className="promo-card" onClick={(e) => e.stopPropagation()}>
                  {["q", "r", "b", "n"].map((kind) => {
                    const letter =
                      view.userColor === "white" ? kind.toUpperCase() : kind;
                    return (
                      <button
                        key={kind}
                        onClick={async () => {
                          const pending = promotion;
                          setPromotion(null);
                          await playMove(pending.from, pending.to, kind);
                        }}
                      >
                        <img src={pieceSrc(letter)} alt={kind} />
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
          </div>

          <div className="player-strip">
            <div className="avatar accent">
              {view.userColor === "white" ? "W" : "B"}
            </div>
            <div className="who">
              <b>You</b>
              <span>{view.userColor === "white" ? "White" : "Black"}</span>
              <span className="captured">
                {captured.byUser.slice(0, 10).map((letter, index) => (
                  <img key={`${letter}${index}`} src={pieceSrc(letter)} alt="" />
                ))}
              </span>
            </div>
            <div
              className={`clock${view.turn === view.userColor ? " active" : ""}${
                userClock < 30_000 ? " low" : ""
              }`}
            >
              {formatClock(userClock)}
            </div>
          </div>

          <div className="move-strip">
            {view.result ? (
              <b>{view.status}</b>
            ) : (
              <>
                {moves.map((move) => (
                  <span key={move.number} style={{ display: "flex", gap: 8 }}>
                    <i>{move.number}.</i>
                    {move.white && <span>{move.white}</span>}
                    {move.black && <b>{move.black}</b>}
                  </span>
                ))}
                {thinking && (
                  <span className="pending">
                    thinking
                    <span />
                    <span />
                    <span />
                  </span>
                )}
              </>
            )}
          </div>

          <div className="actions">
            <button className="action" onClick={() => setFlipped((f) => !f)}>
              <span className="bubble">
                <IconFlip />
              </span>
              Flip
            </button>
            <button
              className="action"
              onClick={undo}
              disabled={thinking || view.history.length === 0}
            >
              <span className="bubble">
                <IconUndo />
              </span>
              Take back
            </button>
            <button
              className="action"
              onClick={hint}
              disabled={thinking || Boolean(view.result)}
            >
              <span className="bubble">
                <IconHint />
              </span>
              Hint
            </button>
            <button className="action" disabled title="Available in online games">
              <span className="bubble">
                <IconDraw />
              </span>
              Draw
            </button>
            <button
              className="action danger"
              onClick={resign}
              disabled={Boolean(view.result) || view.history.length === 0}
            >
              <span className="bubble">
                <IconFlag />
              </span>
              Resign
            </button>
          </div>
        </>
      )}

      {sheetOpen && (
        <StartSheet onClose={() => setSheetOpen(false)} onStart={start} />
      )}
      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
