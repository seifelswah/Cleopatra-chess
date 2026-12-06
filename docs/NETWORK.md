# Network access

Cleopatra Chess has **no telemetry, analytics, ads, or hidden requests**.
Every outbound connection is user-initiated or directly caused by a visible
action, and is listed here.

## Hosts

| Host | When | Purpose | Data sent |
|---|---|---|---|
| `api.chess.com` | User connects/syncs a Chess.com username | Public profile, stats, game archives (read-only) | Username in URL, User-Agent |
| `images.chesscomfiles.com` | User has a connected Chess.com profile | Public avatar image | Nothing beyond the image URL |
| `explorer.lichess.ovh` | User opens the opening explorer and requests database stats | Public master/lichess opening statistics | Current FEN |
| `github.com`, `objects.githubusercontent.com` | User explicitly downloads Stockfish from Settings | Official Stockfish release archive | Standard HTTPS request, no user data |
| User-configured server URL | User connects to online play | WebSocket chess protocol | Chosen username, auth token, game messages |

No other hosts are contacted. No request is made at startup.

## Privacy notes

- Chess.com data is public data. Connecting a username does not authenticate
  the user or reveal private information.
- Lichess explorer requests contain a position, not a user identity.
- Online play sends the display name, credentials (Argon2id-hashed on the
  server), ratings and moves to the server the user chooses. Self-hosting is
  supported; no central Cleopatra server is assumed.
- The local database, PGNs and analysis never leave the machine unless the
  user explicitly exports them.
- Logs contain no credentials or session tokens.

## Stockfish download

The app downloads the official Linux x86-64 release from the
`official-stockfish/Stockfish` GitHub releases, verifies a pinned SHA-256
digest, extracts only the engine binary and licence files, and performs a UCI
handshake before use. Stockfish is GPL-3.0; see `docs/STOCKFISH.md`.
