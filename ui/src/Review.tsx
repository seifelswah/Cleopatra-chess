import { useCallback, useEffect, useState } from "react";
import { api, type ReviewRow, type ReviewView } from "./api";
import { Board } from "./Board";
import { IconBack, IconBolt, IconChevron, IconSearch } from "./icons";

function accuracy(value: number | null): string {
  return value == null ? "—" : `${value.toFixed(1)}%`;
}

function relative(row: ReviewRow): { label: string; pill: "win" | "loss" | "draw" } {
  if (!row.result || row.result === "draw" || !row.userColor) {
    return { label: "Draw", pill: "draw" };
  }
  return row.result === row.userColor
    ? { label: "Win", pill: "win" }
    : { label: "Loss", pill: "loss" };
}

function sourceKey(source: string): string {
  return sourceLabel(source).toLowerCase().replace(/[^a-z]/g, "");
}

const CLASS_ORDER = [
  "brilliant",
  "best",
  "excellent",
  "good",
  "book",
  "inaccuracy",
  "mistake",
  "blunder",
  "missed_win",
];

const CLASS_COLOR: Record<string, string> = {
  brilliant: "#3fb6a8",
  best: "#7fc86b",
  excellent: "#8cc265",
  good: "#b5c472",
  book: "#a88d5a",
  inaccuracy: "#d9b34a",
  mistake: "#d98a3f",
  blunder: "#d95b54",
  missed_win: "#c974b8",
};

const CLASS_NOTE: Record<string, string> = {
  brilliant:
    "A sound sacrifice that keeps the advantage — the best move was also the boldest.",
  best: "The engine's first choice. Nothing better existed in the position.",
  excellent: "Nearly as good as the best move; the evaluation barely moved.",
  good: "A solid move, though a stronger continuation was available.",
  book: "A known opening move.",
  inaccuracy: "This gives away a little of the position's value.",
  mistake: "A real error: the evaluation drops noticeably here.",
  blunder: "A serious error that changes the result of the game.",
  missed_win: "A winning position was let slip with this move.",
};

function sourceLabel(source: string): string {
  const key = source.toLowerCase();
  if (key.includes("lichess")) return "Lichess";
  if (key.includes("chess.com") || key.includes("chesscom")) return "Chess.com";
  if (key.includes("bot")) return "Bot";
  if (key.includes("puzzle")) return "Puzzle";
  if (key.includes("import")) return "Imported";
  return source || "Game";
}

interface ReviewProps {
  onBack: () => void;
}

export function Review({ onBack }: ReviewProps) {
  const [rows, setRows] = useState<ReviewRow[] | null>(null);
  const [review, setReview] = useState<ReviewView | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [ply, setPly] = useState(0);

  const loadList = useCallback(async () => {
    try {
      setRows(await api.reviewGames(60));
    } catch (err) {
      setError(String(err));
      setRows([]);
    }
  }, []);

  useEffect(() => {
    void loadList();
  }, [loadList]);

  const run = async (row: ReviewRow) => {
    setReview(null);
    setError(null);
    setLoading(true);
    setPly(row.plies);
    try {
      const result = await api.reviewGame(row.id);
      setReview(result);
      setPly(result.fens.length - 1);
      setRows((current) =>
        current?.map((item) =>
          item.id === row.id
            ? {
                ...item,
                accuracyWhite: result.accWhite,
                accuracyBlack: result.accBlack,
              }
            : item,
        ) ?? null,
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  if (!review) {
    return (
      <div className="game-screen">
        <div className="topbar compact">
          <button className="icon-btn back" onClick={onBack} aria-label="Back">
            <IconBack />
          </button>
          <span className="title">Game review</span>
          <div className="spacer" />
          <button className="icon-btn" onClick={() => void loadList()} aria-label="Refresh">
            <IconSearch />
          </button>
        </div>

        <div className="screen">
          {loading && (
            <div className="card review-loading">
              <span className="spinner" />
              <b>Analysing every move…</b>
              <span className="muted">
                The built-in engine scores each position. Longer games take a
                few seconds.
              </span>
            </div>
          )}

          {!loading && error && <div className="card empty">{error}</div>}

          {!loading && !error && rows?.length === 0 && (
            <div className="card empty">
              No games to review yet.
              <br />
              Finish a bot game or import games from Lichess or Chess.com.
            </div>
          )}

          {!loading && !error && rows != null && rows.length > 0 && (
            <div className="card review-list">
              {rows.map((row) => {
                const result = relative(row);
                const accuracy =
                  row.userColor === "black"
                    ? row.accuracyBlack
                    : row.accuracyWhite;
                return (
                  <button
                    key={row.id}
                    className="review-row"
                    onClick={() => void run(row)}
                  >
                    <span className={`src-badge ${sourceKey(row.source)}`}>
                      {sourceLabel(row.source)}
                    </span>
                    <span className="review-players">
                      <b>
                        {row.white} <i>vs</i> {row.black}
                      </b>
                      <small>
                        {row.playedAt} · {Math.ceil(row.plies / 2)} moves
                        {accuracy != null ? ` · ${accuracy.toFixed(0)}% you` : ""}
                      </small>
                    </span>
                    <span className={`result-pill ${result.pill}`}>
                      {result.pill === "win" ? "+" : result.pill === "loss" ? "−" : "/"}
                    </span>
                    <IconChevron size={14} />
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>
    );
  }

  const userColor = review.userColor ?? "white";
  const flipped = userColor === "black";
  const current = ply > 0 ? review.moves[ply - 1] : null;
  const whiteShare =
    current == null
      ? 50
      : Math.min(100, Math.max(0, 50 + (current.evalCp / 1200) * 50));
  const accYou = userColor === "black" ? review.accBlack : review.accWhite;
  const accThem = userColor === "black" ? review.accWhite : review.accBlack;
  const lastMove = current
    ? ([current.uci.slice(0, 2), current.uci.slice(2, 4)] as [string, string])
    : null;

  // Plain computation: the review view mounts and unmounts around an early
  // return, so no hook may live below it.
  const keyMoments = review.moves.filter((move) =>
    ["brilliant", "mistake", "blunder", "missed_win"].includes(move.class),
  );

  const pairs: {
    number: number;
    white?: ReviewView["moves"][number];
    black?: ReviewView["moves"][number];
  }[] = [];
  review.moves.forEach((move) => {
    if (move.side === "white") pairs.push({ number: move.number, white: move });
    else {
      const last = pairs[pairs.length - 1];
      if (last && last.number === move.number) last.black = move;
      else pairs.push({ number: move.number, black: move });
    }
  });

  return (
    <div className="game-screen">
      <div className="topbar compact">
        <button
          className="icon-btn back"
          onClick={() => {
            setReview(null);
            setError(null);
          }}
          aria-label="Back to games"
        >
          <IconBack />
        </button>
        <span className="title">
          {review.white} vs {review.black}
        </span>
        <div className="spacer" />
        <span className={`src-badge ${sourceKey(review.source)}`}>
          {sourceLabel(review.source)}
        </span>
      </div>

      <div className="screen review-report">
        <div className="accuracy-cards">
          <div className="accuracy-card">
            <span>You</span>
            <b>{accuracy(accYou)}</b>
            <small>{userColor === "white" ? "White" : "Black"}</small>
          </div>
          <div className="accuracy-card opponent">
            <span>Opponent</span>
            <b>{accuracy(accThem)}</b>
            <small>{userColor === "white" ? "Black" : "White"}</small>
          </div>
        </div>

        <div className="eval-strip">
          <span className="eval-label">{current?.evalText ?? "0.00"}</span>
          <span className="eval-track">
            <span className="eval-white" style={{ width: `${whiteShare}%` }} />
          </span>
          <span className="eval-label">
            {ply}/{review.fens.length - 1}
          </span>
        </div>

        <div className="board-wrap review-board">
          <Board
            fen={review.fens[ply] ?? review.fens[0]}
            flipped={flipped}
            selected={null}
            targets={[]}
            lastMove={lastMove}
            check={false}
            onSquare={() => {}}
          />
        </div>

        <div className="review-nav">
          <button onClick={() => setPly(0)} disabled={ply === 0}>
            ⏮
          </button>
          <button onClick={() => setPly((p) => Math.max(0, p - 1))} disabled={ply === 0}>
            ◀
          </button>
          <span>
            {current
              ? `${current.number}${current.side === "white" ? "." : "..."} ${current.san}`
              : "Start position"}
            {current && (
              <i className={`move-quality qc-${current.class}`}>
                {current.glyph} {current.label}
              </i>
            )}
          </span>
          <button
            onClick={() => setPly((p) => Math.min(review.fens.length - 1, p + 1))}
            disabled={ply >= review.fens.length - 1}
          >
            ▶
          </button>
          <button
            onClick={() => setPly(review.fens.length - 1)}
            disabled={ply >= review.fens.length - 1}
          >
            ⏭
          </button>
        </div>

        {current && (
          <p className={`move-note note-${current.class}`}>
            <span>
              <b>
                {current.glyph} {current.label}:
              </b>{" "}
              {CLASS_NOTE[current.class] ?? "Move assessed by the built-in engine."}
            </span>
          </p>
        )}

        <div className="section-head">
          <span>Key moments</span>
          <span className="muted">{keyMoments.length}</span>
        </div>
        <div className="card key-moments">
          {keyMoments.length === 0 ? (
            <span className="moment-empty">
              No brilliancies or serious errors in this game.
            </span>
          ) : (
            keyMoments.map((move) => (
              <button
                key={move.ply}
                className={`moment-btn qc-${move.class}`}
                onClick={() => setPly(move.ply)}
              >
                <i>{move.glyph}</i>
                {move.number}
                {move.side === "white" ? "." : "…"} {move.san}
              </button>
            ))
          )}
        </div>

        <div className="section-head">
          <span>Moves</span>
          <span className="muted">
            {review.moves.length} analysed
          </span>
        </div>
        <div className="count-chips">
          {CLASS_ORDER.filter((key) => (review.counts[key] ?? 0) > 0).map(
            (key) => (
              <span
                className="count-chip"
                key={key}
                style={{ color: CLASS_COLOR[key] }}
              >
                <i />
                {(review.counts[key] ?? 0)}{" "}
                {key === "missed_win" ? "missed" : key}
              </span>
            ),
          )}
        </div>

        <div className="card move-grid">
          {pairs.map((pair) => (
            <div className="move-pair" key={pair.number}>
              <span className="move-number">{pair.number}.</span>
              {(["white", "black"] as const).map((side) => {
                const move = side === "white" ? pair.white : pair.black;
                if (!move) return <span key={side} />;
                return (
                  <button
                    key={side}
                    className={`move-btn${ply === move.ply ? " on" : ""}`}
                    onClick={() => setPly(move.ply)}
                  >
                    {move.san}
                    <i className={`move-quality qc-${move.class}`}>{move.glyph}</i>
                  </button>
                );
              })}
            </div>
          ))}
        </div>

        {current?.best && current.cpLoss > 20 && (
          <p className="review-tip">
            <IconBolt size={14} /> Best was{" "}
            <b>{current.best.slice(0, 2)} → {current.best.slice(2, 4)}</b>
            {current.best.length > 4 ? " (promotion)" : ""} — you lost{" "}
            {Math.round(current.cpLoss / 10) / 10} pawns of evaluation.
          </p>
        )}
      </div>
    </div>
  );
}
