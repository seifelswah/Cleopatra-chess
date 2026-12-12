# Licensing and attribution

Cleopatra Chess source code is licensed **MIT** (see `LICENSE`).

The project is deliberately careful about third-party assets and data.

## Bundled assets

| Asset | Author / source | Licence | Notes |
|---|---|---|---|
| Classic piece set (`assets/pieces/classic`) | Authored for Cleopatra Chess | MIT | Original vector artwork (`.svg` sources + rendered PNGs); no third-party rights involved |
| Chessnut piece set (`assets/pieces/chessnut`) | Alexis Luengas, via lichess-org/lila | Apache-2.0 | Apache licence text included |
| Rhosgfx piece set (`assets/pieces/rhosgfx`) | RhosGFX, via lichess-org/lila | CC0-1.0 | Public-domain dedication |
| Inter font | Rasmus Andersson | SIL OFL 1.1 | Licence text included |
| JetBrains Mono font | JetBrains | SIL OFL 1.1 | Licence text included |
| Marcellus font | Astigmatic / Google Fonts | SIL OFL 1.1 | Licence text included |
| Opening names/ECO (`assets/data/{a..e}.tsv`) | lichess-org/chess-openings | CC0-1.0 | Factual dataset, public domain |
| Tactical puzzles (`assets/data/puzzles.csv`) | Lichess puzzle database | CC0-1.0 | Subset of `lichess_db_puzzle.csv`; IDs and game URLs retained |

The Lichess database page states: "Database exports are released under the
Creative Commons CC0 license." The opening dataset repository is also CC0.

## Not bundled: Stockfish

Stockfish is **not** included in this repository or installer. It is an
optional, separate GPL-3.0 program that the user may install from their
distribution or download from the official GitHub release through Settings.
Because it runs as a separate process and is not linked into Cleopatra Chess,
it does not change the licence of this application. Its source and licence
are available at <https://github.com/official-stockfish/Stockfish>.

The app always has its own MIT-licensed engine (`cleopatra-engine`), so no
GPL binary is required for bot play or analysis.

## Data protocols

Chess.com data is accessed through its public read-only API and is not
redistributed in this repository. Lichess opening-explorer statistics, when
requested, are displayed with attribution and are not cached into the
repository.

## Dependency licences

All Rust dependencies are permissively licensed (MIT / Apache-2.0 / BSD /
ISC / Zlib / MPL-2.0). `cargo deny` / `cargo license` can be used to audit the
lockfile. No dependency is GPL or AGPL. This is checked before release.

If you believe an attribution is missing or incorrect, please open an issue.
