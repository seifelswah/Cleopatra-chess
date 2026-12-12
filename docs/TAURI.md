# Linux + Android app (Tauri 2)

Cleopatra Chess ships two front ends over one Rust core:

```
crates/chess-core        rules, positions, SAN/PGN, openings
crates/cleopatra-engine  original engine (bot levels, analysis)
crates/cleopatra-core    game state, SQLite storage, Stockfish, APIs  ← shared by both
        │                        │
crates/app (egui)        src-tauri (Tauri 2)  ──►  ui/ (React + TypeScript)
desktop, existing UI     Linux + Android shell      mobile UI
```

`cleopatra-core` has no UI or windowing dependencies. The egui binary and the
Tauri shell only resolve platform paths and render state.

## Layout

| Path | Role |
| --- | --- |
| `crates/cleopatra-core` | Domain logic. `Storage::open_at(dir)` takes the caller's data directory; engine/Stockfish paths are passed in, never discovered. |
| `crates/app` | Existing egui desktop app (`cleopatra-chess`). |
| `ui/` | React 18 + TypeScript + Vite front end. |
| `src-tauri/` | Tauri 2 crate exposing `cleopatra-core` as commands. |

## Commands

The shell exposes a small, typed surface (`src-tauri/src/lib.rs`) that the UI
calls through `@tauri-apps/api/core`:

| Command | Purpose |
| --- | --- |
| `app_settings`, `save_app_settings(settings)` | Theme, board theme and board toggles, persisted in SQLite. |
| `lessons` | The six illustrated lesson chapters shared with the desktop app. |
| `home_state` | Username, recent games and lifetime stats from SQLite. |
| `new_bot_game(botLevel, userColor)` | Starts a game against the built-in engine. |
| `legal_targets(from)` | Legal destination squares for a piece. |
| `play_move(from, to, promotion)` | Applies a user move; saves the game once it finishes. |
| `bot_move` | Runs the engine on a blocking thread and plays its reply. |
| `hint` | Engine suggestion as `[from, to]`. |
| `undo` | Takes back to the user's turn. |
| `resign` | Ends the game through a PGN result override. |
| `puzzle_new(minRating)`, `puzzle_targets`, `puzzle_move`, `puzzle_hint` | Bundled Lichess puzzle set (`assets/data/puzzles.csv`): setup move, legal targets, solution check and progress. |
| `account_state`, `connect_lichess`, `connect_chesscom`, `disconnect_lichess`, `disconnect_chesscom` | Read-only account connections stored in SQLite settings. |
| `import_games(source)` | Imports recent Lichess / Chess.com games, deduplicated by their public game URL. |
| `review_games(limit)` | Stored games with their source and saved accuracies. |
| `review_game(id)` | Scores every move with the built-in engine: accuracy, classification, evaluation and FEN history for replay. |

Persistence uses the same schema and file name (`cleopatra.db`) as the egui app,
so an existing desktop history opens unchanged.

## Run on Linux

```bash
cd ui && npm install && npm run build   # once, and after UI changes
cargo build -p cleopatra-tauri
./target/debug/cleopatra-tauri
```

For UI work with hot reload, run the Tauri dev task from an environment where
the Tauri CLI is installed (`cargo install tauri-cli --version "^2"`):

```bash
cd ui && npm run dev          # terminal 1
cargo tauri dev               # terminal 2, uses devUrl http://localhost:5173
```

## Android

The Rust and React sources are already mobile-shaped: commands are plain
Tauri commands, the UI is viewport-based with safe-area insets, and the storage
directory comes from `app.path().app_data_dir()`.

To build an APK you still need the Android toolchain (not required for Linux):

1. Install JDK 17, Android Studio's SDK (API 34) and NDK 26.
2. Install the Tauri CLI and the Android targets:
   `rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android`
3. Initialise the native project once: `cargo tauri android init`.
4. Build: `cargo tauri android build` (or `cargo tauri android dev` with a device attached).

`beforeDevCommand` / `beforeBuildCommand` in `src-tauri/tauri.conf.json` run the
Vite build, so the WebView always loads the current UI bundle.

A debug APK builds with `cargo tauri android build --debug --apk`; a release
APK needs a signing key (`cargo tauri android build --apk` and the keystore
prompts). The output lands under
`src-tauri/gen/android/app/build/outputs/apk/`. The app needs the `INTERNET`
permission, which the generated manifest includes, for account imports and
review of imported games only — puzzles, bot games and review of local games
work offline.

## Puzzles, accounts and review

- **Puzzles** read the same CC0 Lichess set as the desktop app, compiled into the
  binary. The first move of each row is the opponent's setup; the solver plays
  the winning continuation. Progress is written to `puzzle_progress`, so the
  success rate survives restarts.
- **Accounts** are read-only. A Lichess username alone reads the public profile;
  a personal access token is verified once against `/api/account` and stored in
  the local settings (revoke it at <https://lichess.org/account/oauth/token>).
  Chess.com uses its public PubAPI. Nothing is posted and no password is asked
  for.
- **Imports** fetch the 20–30 most recent games and store them with the
  `external_id` set to the public URL, so importing twice does not duplicate.
- **Review** analyses the stored PGN with `cleopatra-engine` (depth 4, 90 ms per
  position) and uses the transparent Lichess formulas in
  `chess_core::analysis`: accuracy per move, Brilliant/Best/Excellent/Good/Book/
  Inaccuracy/Mistake/Blunder/Missed-win classification, key moments, the best
  move and a white-perspective evaluation. Accuracies are written back to the
  game row.
- **Lessons** come from `cleopatra_core::lessons`, so the Android and desktop
  apps show the same text and FEN diagrams.
- **Themes** are six interface palettes plus six board palettes. The UI sets
  `data-theme` and `data-board` on the document root; the desktop resolves the
  same `BoardTheme` in `crates/app/src/theme.rs`.

## Mobile design rules

Taken from the phone mockup and enforced in `ui/src/styles.css`:

- 16 dp page padding, 12 dp card gap, 12 dp card radius, 48 dp minimum touch target.
- Top bar 56 dp (48 dp on game pages), bottom nav 64 dp plus the gesture inset.
- Board is edge to edge and square; the bottom nav hides during a game.
- Body text 14, small 12 (never below 11), headings 17 bold, clocks 18 bold tabular.
- Default accent `#81b64c`; all colours come from the theme tokens at the top of
  the stylesheet, including the five alternates and Daylight.

Motion only touches `transform` and `opacity`, with named easings
(`--ease-out`, `--ease-in-out`, `--ease-spring`):

- pieces slide from their origin square over 220 ms (`piece-slide`);
- legal-move dots and capture rings pop in with the spring curve;
- screens fade/slide 8 dp on navigation; the new-game sheet slides up;
- the in-check square pulses slowly, the notification dot breathes;
- `prefers-reduced-motion` collapses every animation to 1 ms.
