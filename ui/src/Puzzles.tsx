import { useCallback, useEffect, useRef, useState } from "react";
import { api, type HomeState, type PuzzleView } from "./api";
import { Board, parseBoard, pieceSrc } from "./Board";
import { IconBolt, IconHint, IconPuzzle } from "./icons";

interface PuzzlesProps {
  home: HomeState | null;
  onProgress: () => void;
}

function themeLabel(theme: string): string {
  return theme.replace(/([A-Z])/g, " $1").toLowerCase();
}

function percent(home: HomeState | null): string {
  const stats = home?.stats;
  if (!stats || stats.puzzlesAttempted === 0) return "—";
  return `${Math.round((stats.puzzlesSolved / stats.puzzlesAttempted) * 100)}%`;
}

export function Puzzles({ home, onProgress }: PuzzlesProps) {
  const [puzzle, setPuzzle] = useState<PuzzleView | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [targets, setTargets] = useState<string[]>([]);
  const [hint, setHint] = useState<[string, string] | null>(null);
  const [thinking, setThinking] = useState(false);
  const [promotion, setPromotion] = useState<{ from: string; to: string } | null>(
    null,
  );
  const [toast, setToast] = useState<string | null>(null);
  const toastTimer = useRef<number | undefined>(undefined);
  const started = useRef(false);

  const say = useCallback((message: string) => {
    setToast(message);
    window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2200);
  }, []);

  useEffect(
    () => () => {
      window.clearTimeout(toastTimer.current);
    },
    [],
  );

  const load = useCallback(
    async (minRating?: number) => {
      setThinking(true);
      setSelected(null);
      setTargets([]);
      setHint(null);
      try {
        setPuzzle(await api.puzzleNew(minRating));
      } catch (error) {
        say(String(error));
      } finally {
        setThinking(false);
      }
    },
    [say],
  );

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void load(600);
  }, [load]);

  const playMove = async (from: string, to: string, promo?: string) => {
    setSelected(null);
    setTargets([]);
    setHint(null);
    try {
      const next = await api.puzzleMove(from, to, promo ?? null);
      setPuzzle(next);
      if (next.status !== "solving") onProgress();
    } catch (error) {
      say(String(error));
    }
  };

  const onSquare = async (square: string) => {
    if (!puzzle || puzzle.status !== "solving" || thinking) return;
    if (selected) {
      if (targets.includes(square)) {
        const board = parseBoard(puzzle.fen);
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
    const board = parseBoard(puzzle.fen);
    const piece = board.get(square);
    if (!piece) return;
    const color = piece === piece.toUpperCase() ? "white" : "black";
    if (color !== puzzle.turn) return;
    setSelected(square);
    try {
      setTargets(await api.puzzleTargets(square));
    } catch (error) {
      setTargets([]);
      say(String(error));
    }
  };

  const showHint = async () => {
    try {
      const [from, to] = await api.puzzleHint();
      setHint([from, to]);
      setSelected(from);
      setTargets([to]);
    } catch (error) {
      say(String(error));
    }
  };

  const stats = home?.stats;
  const status = puzzle?.status ?? "solving";

  return (
    <>
      <div className="topbar">
        <span className="title">Puzzles</span>
        <div className="spacer" />
        {puzzle && <span className="rating-chip">{puzzle.rating}</span>}
      </div>

      <div className="screen puzzle-screen">
        <div className="totals">
          <div>
            <b>{stats?.puzzlesAttempted ?? 0}</b>Attempted
          </div>
          <div>
            <b>{stats?.puzzlesSolved ?? 0}</b>Solved
          </div>
          <div>
            <b>{percent(home)}</b>Success
          </div>
        </div>

        {!puzzle ? (
          <div className="card">
            <div className="empty">
              {thinking ? "Loading a puzzle…" : "No puzzle loaded yet."}
              <button className="primary" onClick={() => void load(600)}>
                Load puzzle
              </button>
            </div>
          </div>
        ) : (
          <>
            <div
              className={`puzzle-banner ${status}`}
              key={`${puzzle.id}-${status}`}
            >
              {status === "solving" && (
                <>
                  <IconPuzzle size={18} />
                  <span>
                    {puzzle.flipped ? "Black" : "White"} to move ·{" "}
                    {themeLabel(puzzle.themes[0] ?? "tactics")}
                  </span>
                </>
              )}
              {status === "solved" && (
                <>
                  <IconBolt size={18} />
                  <span>Solved</span>
                </>
              )}
              {status === "failed" && (
                <>
                  <IconBolt size={18} />
                  <span>Not this time</span>
                </>
              )}
            </div>

            <div className="board-wrap">
              <Board
                fen={puzzle.fen}
                flipped={puzzle.flipped}
                selected={selected}
                targets={targets}
                lastMove={puzzle.lastMove}
                check={puzzle.inCheck}
                busy={thinking || status !== "solving"}
                onSquare={onSquare}
              />
              {promotion && (
                <div className="promo" onClick={() => setPromotion(null)}>
                  <div
                    className="promo-card"
                    onClick={(event) => event.stopPropagation()}
                  >
                    {["q", "r", "b", "n"].map((kind) => {
                      const letter =
                        puzzle.turn === "white"
                          ? kind.toUpperCase()
                          : kind;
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

            <div className="puzzle-meta">
              <span className="muted">
                Puzzle {puzzle.id} · {puzzle.step}/{puzzle.total} moves
              </span>
              <span className="themes">
                {puzzle.themes.slice(0, 3).map((theme) => (
                  <span key={theme} className="theme-chip">
                    {themeLabel(theme)}
                  </span>
                ))}
              </span>
            </div>

            <p className={`puzzle-message ${status}`}>
              {puzzle.message}
              {puzzle.solution.length > 0 && (
                <span className="solution">{puzzle.solution.join(" ")}</span>
              )}
            </p>

            <div className="puzzle-actions">
              {status === "solving" ? (
                <>
                  <button
                    className="action"
                    onClick={showHint}
                    disabled={hint != null}
                  >
                    <span className="bubble">
                      <IconHint />
                    </span>
                    Hint
                  </button>
                  <button
                    className="action"
                    onClick={() => void load(600)}
                    disabled={thinking}
                  >
                    <span className="bubble">
                      <IconPuzzle />
                    </span>
                    Skip
                  </button>
                </>
              ) : (
                <button
                  className="primary"
                  onClick={() => void load(600)}
                  disabled={thinking}
                >
                  Next puzzle
                </button>
              )}
            </div>

            {hint && status === "solving" && (
              <p className="muted center">
                Hint: {hint[0]} → {hint[1]}
              </p>
            )}
          </>
        )}
      </div>
      {toast && <div className="toast">{toast}</div>}
    </>
  );
}
