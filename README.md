# Cleopatra Chess

An offline-first chess app for **Linux desktop** and **Android**, built on one
shared Rust core. Play the built-in engine, solve real Lichess puzzles, import
your games from Lichess and Chess.com, and review every move.

<p align="center">
  <img src="docs/screenshots/mobile/home.png" width="210" alt="Android home screen" />
  <img src="docs/screenshots/mobile/puzzles.png" width="210" alt="Android puzzles screen" />
  <img src="docs/screenshots/mobile/review-report.png" width="210" alt="Android game review" />
  <img src="docs/screenshots/mobile/accounts.png" width="210" alt="Android accounts screen" />
</p>

## Download for Android

**[CleopatraChess-arm64-v8a.apk](packaging/CleopatraChess-arm64-v8a.apk)** (12 MB,
Android 7.0+, arm64)

1. Copy the APK to the phone (or `adb install packaging/CleopatraChess-arm64-v8a.apk`).
2. Open it and allow installs from unknown sources when prompted.

The APK is signed with a local release key. Puzzles, bot games, imports and
review all run on-device; only account imports need a network connection.

## Screenshots

### Android

| Home | Puzzles | Accounts |
| --- | --- | --- |
| ![Home](docs/screenshots/mobile/home.png) | ![Puzzles](docs/screenshots/mobile/puzzles.png) | ![Accounts](docs/screenshots/mobile/accounts.png) |

| Game review | Move report | More |
| --- | --- | --- |
| ![Review list](docs/screenshots/mobile/review-list.png) | ![Review report](docs/screenshots/mobile/review-report.png) | ![More](docs/screenshots/mobile/more.png) |

| Settings | Themes & board | Lessons |
| --- | --- | --- |
| ![Settings](docs/screenshots/mobile/settings.png) | ![Themes](docs/screenshots/mobile/themes.png) | ![Lessons](docs/screenshots/mobile/learn.png) |

| Lesson with board | Daylight theme |
| --- | --- |
| ![Lesson](docs/screenshots/mobile/lesson.png) | ![Daylight](docs/screenshots/mobile/daylight.png) |

### Linux desktop

| Home | Play |
| --- | --- |
| ![Desktop home](docs/screenshots/desktop/home.png) | ![Desktop play](docs/screenshots/desktop/play.png) |

| Analysis | Profile |
| --- | --- |
| ![Desktop analysis](docs/screenshots/desktop/analysis.png) | ![Desktop profile](docs/screenshots/desktop/profile.png) |

| Online rooms | Settings |
| --- | --- |
| ![Desktop online](docs/screenshots/desktop/online.png) | ![Desktop settings](docs/screenshots/desktop/settings.png) |

## Features

- **Play the bot** — original Cleopatra engine with Beginner to Expert levels,
  clocks, take-back, hints and resign.
- **Puzzles** — 1,500+ bundled CC0 Lichess puzzles with rating, themes, hints,
  solutions and persistent progress.
- **Game review** — scores every move (Brilliant, Best, Excellent, Good, Book,
  Inaccuracy, Mistake, Blunder, Missed win), highlights key moments, shows the
  best move, an evaluation strip and a replayable board.
- **Lessons** — six illustrated chapters (pieces, checkmate, openings, tactics,
  pawn structure, endgames) shared by the desktop and mobile apps.
- **Themes** — six interface palettes and six board palettes, with coordinates,
  legal-move hints, last-move highlight and sound toggles saved locally.
- **App identity** — the Cleopatra cat mark is the Android launcher icon and the
  desktop window icon.
- **Lichess & Chess.com** — connect by username (Lichess optionally with a
  personal access token), see ratings, and import recent games. Read-only: no
  passwords, no posting.
- **Local history** — SQLite (`cleopatra.db`) stores settings, games and puzzle
  progress; imported games are deduplicated by their public URL.
- **Offline-first** — the desktop app and the mobile UI never require an account.

## Repository layout

```
crates/chess-core        rules, FEN/SAN/PGN, analysis maths, openings
crates/cleopatra-engine  original alpha-beta engine, levels, evaluation
crates/cleopatra-core    game state, SQLite storage, Stockfish, API clients, lessons
crates/app               Linux desktop app (egui)
src-tauri                Tauri 2 shell for Linux + Android
ui                       React 18 + TypeScript mobile UI
assets/data/puzzles.csv  CC0 Lichess puzzle set
packaging                signed Android APK
docs                     architecture, Lichess/Chess.com, Tauri notes
```

## Build

### Linux desktop

```bash
cargo run -p cleopatra-chess
```

The desktop app uses the same SQLite schema as the Android app, so existing
history opens unchanged.

### Android

Prerequisites: JDK 17, Android SDK (compile SDK 36) with NDK 26, and the Rust
Android targets.

```bash
rustup target add aarch64-linux-android
cargo install tauri-cli --version "^2" --locked

cd ui && npm install && npm run build && cd ..
cargo tauri android init
cargo tauri android build --target aarch64 --apk --ci
```

The release APK is generated under
`src-tauri/gen/android/app/build/outputs/apk/universal/release/` and is unsigned
by default; sign it with `apksigner` and your keystore. The generated project
uses API 36 because the newest public Android platform is 36.

### Mobile UI only

```bash
cd ui
npm install
npm run dev      # http://localhost:5173, needs the Tauri shell for data
```

## Accounts and privacy

Lichess and Chess.com are contacted only when you press **Connect** or
**Import**. Requests are read-only, use a descriptive User-Agent, and the
Lichess token (optional) is stored locally in SQLite. Revoke it at
<https://lichess.org/account/oauth/token>. Nothing is uploaded and there is no
telemetry.

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Tauri / Android build](docs/TAURI.md)
- [Lichess integration](docs/LICHESS.md)
- [Chess.com integration](docs/CHESSCOM.md)
- [Licensing](docs/LICENSING.md)

## License

MIT. Puzzle data is the CC0 Lichess puzzle set; piece artwork and names are
covered in [docs/LICENSING.md](docs/LICENSING.md).
