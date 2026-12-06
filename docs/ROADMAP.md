# Cleopatra Chess — Development Roadmap

Status legend: **done**, **in progress**, **planned**, **blocked (external)**.

This is a living document. A phase is only closed when it builds, runs, and its
tests pass. No feature is presented in the UI as working before it exists.

## Phase 0 — Research, architecture, licensing
**Done**
- Inspect host (CachyOS, i5-6500, Intel HD 530, 16 GB RAM, no dedicated GPU).
- Verify Node.js is broken on this machine; select a pure-Rust desktop stack.
- Verify the Chess.com Published-Data API is read-only and has no public OAuth
  or write endpoints for third-party clients.
- Verify Lichess opening/puzzle exports are CC0 and can be used offline.
- Verify Stockfish 19 Linux x86-64 runs on the target CPU (AVX2/BMI2).
- Choose permissive licences for code and assets; document GPL boundary for
  Stockfish (separate process, downloaded by the user, never bundled).
- Define modular architecture, storage schema, threat model, network hosts.

## Phase 1 — Foundation
**Done when:** window opens, design system, navigation, settings persistence,
error surface, no blocking work on the UI thread.
- Cargo workspace; `chess-core`, `cleopatra-engine`, app, server.
- egui/eframe application shell; custom dark/light theme; embedded fonts.
- Sidebar navigation with all eleven destinations.
- Settings store (SQLite), logging, crash-safe startup.
- Reusable UI kit: cards, section headings, stat tiles, empty states, toasts.
- Board-independent layout that works at 960×600 and above.

## Phase 2 — Chess rules, board, local games
**Done when:** full legal move generation passes perft; local games can be
played, finished, saved, reloaded and exported as PGN.
- Original 64-square legal move generator: castling, en passant, promotion,
  check, checkmate, stalemate, fifty-move, repetition, insufficient material.
- FEN and SAN; PGN read/write; ECO opening identification.
- Custom board renderer: drag & drop + click-click, legal dots, last move,
  check highlight, coordinates, flip, animations, five board themes,
  two piece sets, synthesized sounds.
- Local pass-and-play with real clocks, resign, draw, PGN export.
- SQLite game archive; profiles; statistics derived only from real games.

## Phase 3 — Engines, bots, independent analysis
**Done when:** bots play legal chess from a real engine, analysis never blocks
the UI, and full-game reports are saved and reproducible.
- Built-in multithread-free Cleopatra Engine (alpha-beta, quiescence, TT,
  tapered evaluation) as the always-available fallback.
- Optional Stockfish integration over UCI with threads/hash/depth limits and
  strength limiting. Detection, validation, and user-initiated download.
- Bot roster with real rating/skill presets and playing styles.
- Live engine lines (MultiPV), evaluation bar, depth/time controls.
- Full-game scan: per-move eval, centipawn loss, classification, accuracy,
  opening, blunder navigation, progress, cancellation.
- Transparent methodology documented; analysis always free.

## Phase 4 — Chess.com integration
**Done when:** a public username can be connected, profile/stats/archives are
synced serially, games are imported without duplicates, and imported games can
be analysed.
- Read-only PubAPI client with descriptive User-Agent, ETag caching, 429
  handling, timeouts, and no parallel requests.
- Profile, avatar, ratings, win/loss records, monthly archives.
- Import recent/monthly games, deduplicate by Chess.com game URL, open the
  public profile in the system browser.
- Clearly document what the API cannot do: no OAuth, no account linking beyond
  a public username, no playing or posting games, no private data.
- Modular `chesscom` provider so an authorised API could be added later.

## Phase 5 — Learning centre
**Done when:** every lesson/puzzle/endgame position is legal and verified by
tests; progress persists; nothing is a decorative placeholder.
- Opening explorer (local ECO tree + optional Lichess masters explorer CC0
  data with attribution/rate limiting), repertoire builder, spaced-repetition
  trainer, mistake tracking.
- Endgame academy with verified theoretical positions and success detection.
- Tactics trainer with a bundled CC0 Lichess puzzle subset, themes, hints,
  adaptive difficulty, daily puzzle, rating and streak.
- Five-level course curriculum with original explanations and interactive
  exercises.

## Phase 6 — Accounts and online play
**Done when:** two clients can register, matchmake or join by code, and play a
server-authoritative clocked game; ratings persist; disconnects are handled.
- Local profile remains the identity used offline.
- Self-hostable `cleopatra-server`: Argon2id passwords, opaque session tokens,
  SQLite persistence, WebSocket protocol, matchmaking queue, private rooms,
  server-side legality/clocks, reconnect grace period, rating updates.
- Client connection manager with explicit server URL, TLS support, clear
  offline/error states, and no hidden connections.
- Online games saved locally after completion.

## Phase 7 — Customisation, performance, hardening
**Done when:** settings genuinely affect behaviour and measured resource use
fits the target machine.
- Board/piece/theme pickers, coordinates, highlights, animation, sounds,
  orientation, board backgrounds.
- Engine CPU/RAM/depth caps; default 2 threads / 128 MB / depth 14.
- Low-end profile: no idle engine process, no polling, texture caching,
  throttled repaints, bounded DB queries, pagination.
- Privacy: zero telemetry, explicit data export/delete, no secrets in logs.
- Security review of engine subprocess, URL opening, PGN/JSON parsing, server
  auth, WebSocket input limits.

## Phase 8 — Release engineering
**Done when:** a reproducible Linux release exists with docs and packaging.
- Unit/integration tests, `cargo fmt --check`, `clippy -D warnings`.
- README, CONTRIBUTING, architecture, API/network/licensing docs.
- PKGBUILD, desktop entry, metainfo, install script, uninstall notes.
- Release build measured on the target hardware.
- Known limitations listed honestly.
