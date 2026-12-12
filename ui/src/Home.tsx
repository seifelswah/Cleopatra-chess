import type { HomeState } from "./api";
import { IconClock, IconBolt } from "./icons";

interface HomeProps {
  home: HomeState | null;
  onStart: () => void;
  onPuzzles: () => void;
  onLearn: () => void;
  onReview: () => void;
}

function Tiles({ onStart, onPuzzles, onLearn }: HomeProps) {
  return (
    <div className="tiles">
      <button className="tile" onClick={onStart}>
        <svg width="44" height="44" viewBox="0 0 34 34" aria-hidden>
          <circle cx="17" cy="8" r="4.5" fill="#f2f2f2" />
          <path d="M13 26l1.6-11h4.8L21 26z" fill="#f2f2f2" />
          <rect x="11" y="14" width="12" height="3" rx="1.5" fill="#f2f2f2" />
          <rect x="8.5" y="25.5" width="17" height="5" rx="2" fill="#e8e8e8" />
        </svg>
        <div>New Game</div>
      </button>
      <button className="tile" onClick={onPuzzles}>
        <svg width="44" height="44" viewBox="0 0 34 34" aria-hidden>
          <rect x="3" y="3" width="13" height="13" rx="2" fill="#e9e9e9" />
          <rect x="18" y="3" width="13" height="13" rx="2" fill="#7a7a7a" />
          <rect x="3" y="18" width="13" height="13" rx="2" fill="#7a7a7a" />
          <rect x="18" y="18" width="13" height="13" rx="2" fill="var(--accent)" />
        </svg>
        <div>Puzzles</div>
      </button>
      <button className="tile" onClick={onLearn}>
        <svg width="44" height="44" viewBox="0 0 34 34" aria-hidden>
          <rect x="7" y="3" width="21" height="28" rx="2.5" fill="#7a5a3a" />
          <rect x="4.5" y="3" width="5" height="28" rx="2" fill="#5b4129" />
          <rect x="12" y="9" width="12" height="9" rx="1.5" fill="#e9e1cf" />
        </svg>
        <div>Lessons</div>
      </button>
      <button className="tile" onClick={onStart}>
        <svg width="44" height="44" viewBox="0 0 34 34" aria-hidden>
          <rect x="6" y="6" width="22" height="16" rx="2" fill="#dcdcdc" />
          <rect x="8.5" y="8.5" width="17" height="11" rx="1" fill="var(--info)" />
          <path d="M2 25h30l-2.5 4H4.5z" fill="#9a9a9a" />
        </svg>
        <div>Play Bots</div>
      </button>
    </div>
  );
}

function GameRowView({ game }: { game: HomeState["games"][number] }) {
  const result = game.result ?? "draw";
  const symbol = result === "win" ? "+" : result === "loss" ? "−" : "/";
  const user = game.userColor ?? "white";
  const me = user === "white" ? game.white : game.black;
  const opponent = user === "white" ? game.black : game.white;
  const [moves, played] = game.playedAt.split(" ");

  return (
    <div className="game-row">
      <span style={{ color: "var(--accent)", display: "grid", placeItems: "center" }}>
        {game.result === "draw" ? <IconBolt size={20} /> : <IconClock size={20} />}
      </span>
      <div className="players">
        <b>{me}</b>
        <br />
        <span>{opponent}</span>
      </div>
      <div className={`result-pill ${result}`}>{symbol}</div>
      <div className="game-meta">
        <b>{Math.ceil(game.plies / 2)}</b>
        <br />
        <span>{moves ?? played}</span>
      </div>
    </div>
  );
}

export function Home(props: HomeProps) {
  const { home } = props;
  const games = home?.games.slice(0, 3) ?? [];
  const stats = home?.stats;
  const total = stats ? stats.wins + stats.losses + stats.draws : 0;
  const share = (n: number) => (total > 0 ? `${(n / total) * 100}%` : "0%");

  return (
    <div className="screen">
      <Tiles {...props} />

      <div className="section-head">
        <span>Completed Games</span>
        {games.length > 0 && (
          <button className="link-btn" onClick={props.onReview}>
            View all
          </button>
        )}
      </div>
      <div className="card">
        {games.length === 0 ? (
          <div className="empty">
            No games yet.
            <br />
            Your finished games appear here with result and length.
          </div>
        ) : (
          games.map((game) => <GameRowView key={game.id} game={game} />)
        )}
      </div>

      <div className="section-head">
        <span>Stats</span>
      </div>
      <div className="totals">
        <div>
          <b>{stats?.games ?? 0}</b>Games
        </div>
        <div>
          <b>{stats?.puzzlesSolved ?? 0}</b>Puzzles
        </div>
        <div>
          <b>
            {stats?.avgAccuracy != null ? `${Math.round(stats.avgAccuracy)}%` : "—"}
          </b>
          Accuracy
        </div>
      </div>

      <div className="card" style={{ marginTop: 12 }}>
        <div className="rating-row">
          <span style={{ color: "var(--accent)", display: "grid" }}>
            <IconBolt size={20} />
          </span>
          <b>Results</b>
          <span className="right">
            {stats?.wins ?? 0}W · {stats?.losses ?? 0}L · {stats?.draws ?? 0}D
          </span>
        </div>
        <div style={{ padding: "0 14px 14px" }}>
          <div
            style={{
              display: "flex",
              height: 8,
              borderRadius: 4,
              overflow: "hidden",
              background: "#3a3a3a",
            }}
          >
            <span
              style={{
                width: share(stats?.wins ?? 0),
                background: "var(--accent)",
                transition: "width 420ms var(--ease-out)",
              }}
            />
            <span
              style={{
                width: share(stats?.draws ?? 0),
                background: "#8b8b8b",
                transition: "width 420ms var(--ease-out)",
              }}
            />
            <span
              style={{
                width: share(stats?.losses ?? 0),
                background: "var(--danger)",
                transition: "width 420ms var(--ease-out)",
              }}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
