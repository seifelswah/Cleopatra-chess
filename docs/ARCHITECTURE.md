# Architecture

## Decision summary

| Concern | Choice | Why |
|---|---|---|
| Language | Rust (edition 2021) | Performance, memory safety, single toolchain |
| UI | egui + eframe (glow / OpenGL) | Pure Rust, no webview/Node, low RAM, works on Intel HD 530 |
| Chess rules | Original `chess-core` crate | No copyleft dependency, full control, testable with perft |
| Bot engine | Original `cleopatra-engine` + optional Stockfish | Works offline on day one; Stockfish for expert strength |
| Storage | SQLite via `rusqlite` (bundled) | Reliable, queryable, single file, WAL mode |
| Network | `reqwest` + rustls (no OpenSSL) | Modern TLS, no system OpenSSL coupling |
| Concurrency | `std::thread` + `mpsc` worker services | UI never blocks; simple, debuggable, bounded |
| Online | Self-hostable Axum WebSocket server | Server-authoritative legality and clocks |

The application is offline-first. Every core screen works with no network and
no account. Network features are additive, explicit, and degrade with an
explanation rather than a spinner that never ends.

## Workspace layout

```
crates/
  chess-core/        Pure rules, notation, PGN, analysis maths, openings.
                     No I/O, no UI, no global mutable state. Heavily tested.
  cleopatra-engine/  Original negamax engine. Deterministic, bounded, no I/O.
  app/               Desktop binary: UI, services, storage, providers.
  server/            Optional self-hosted multiplayer server.
assets/              Fonts, piece SVGs, CC0 opening/puzzle data.
docs/                Architecture, APIs, licensing, network, testing.
packaging/           desktop entry, metainfo, PKGBUILD.
```

### Dependency direction
`app -> cleopatra-engine -> chess-core`, and `app -> chess-core`.
`server -> chess-core`. Neither core crate depends on UI or storage.

## UI model

Immediate-mode egui, one `App` state machine. The update loop only draws and
handles input. Long work is sent to worker services:

- **StorageService** — SQLite reads/writes, returns typed events.
- **EngineService** — owns Stockfish UCI child process(es); start/stop jobs.
- **AnalysisService** — full-game scan; emits per-ply progress.
- **NetworkService** — Chess.com sync, Lichess explorer, Stockfish download.
- **OnlineService** — WebSocket client with reconnect state machine.
- **AudioService** — lazily opens the output device; failure disables sound
  with a visible, non-fatal message.

All worker results arrive as messages tagged with a generation id. Stale
results (after starting a new game or navigating away) are discarded.

### Repaint policy
The UI requests repaint only while a clock, animation, or engine search is
active. Idle screens do not burn CPU. Engine analysis caps threads (default
`min(4, cores-1) = 2` on the i5-6500) and hash (128 MB default).

## Board rendering

The board is painted directly with egui's painter: no web canvas, no per-frame
image decode. Piece SVGs are rasterised once into cached textures at the size
needed. Board themes are palettes; highlights are layered translucent shapes.
Moves animate with a short eased translation, disabled by the reduce-motion /
animation setting. Drag & drop and click-click share one interaction state
machine in `board.rs`.

## Data model (SQLite)

- `profile` — single local identity, avatar seed, rating, bio.
- `games` — source (`local`, `bot`, `online`, `chesscom`), PGN, UCI moves,
  players, result, time control, rated flag, analysis JSON, timestamps.
- `settings` — key/value JSON.
- `chesscom_account` — username, profile/stats JSON, last sync.
- `repertoires`, `repertoire_lines`, `repertoire_progress`.
- `puzzle_attempts`, `lesson_progress`, `achievements`.
- `online_accounts` on the server only; passwords are Argon2id hashes and
  never leave the server.

All writes go through the storage worker; WAL mode and a busy timeout prevent
UI stalls. Schema migrations are versioned in code.

## Security boundaries

- The UI never launches a shell. Opening URLs and files uses argument arrays.
- PGN/FEN/JSON inputs are untrusted and parsed defensively.
- Stockfish is a subprocess with piped stdio; download is HTTPS from the
  official GitHub release, SHA-256 verified, and never auto-executed before a
  UCI handshake.
- No telemetry. Every outbound host is listed in `docs/NETWORK.md`.
- Server: Argon2id, opaque random session tokens, per-socket message size
  limits, rate limits, server-side move validation and clocks.

## Testing strategy

- `chess-core`: known perft counts (start, Kiwipete, en-passant/castling
  positions), FEN round-trips, SAN disambiguation, PGN parsing, analysis maths,
  every bundled opening/puzzle/endgame line replayed.
- `cleopatra-engine`: finds mate, never emits illegal moves, respects limits.
- `server`: auth, token validation, room lifecycle, clock/legality tests.
- App: content validation tests; manual screenshot QA per screen.
