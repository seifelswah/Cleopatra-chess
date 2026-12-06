# Chess.com integration

## What we use

Cleopatra Chess uses the official **Chess.com Published-Data API (PubAPI)**,
documented at <https://www.chess.com/news/view/published-data-api>.

It is a **read-only REST API** serving public data. The documentation states:

> "This is read-only data. You cannot send game-moves or other commands to
> Chess.com from this system."

Endpoints used:

| Purpose | Endpoint |
|---|---|
| Public profile | `GET /pub/player/{username}` |
| Ratings & records | `GET /pub/player/{username}/stats` |
| Monthly archive index | `GET /pub/player/{username}/games/archives` |
| One month of games | `GET /pub/player/{username}/games/{YYYY}/{MM}` |
| Current daily games (read-only) | `GET /pub/player/{username}/games` |

Implementation: `crates/app/src/chesscom.rs`.

## What "connect" means here

Connecting stores a **public Chess.com username** on the local profile and
mirrors public data. It is not OAuth, because Chess.com does not publish an
OAuth flow for third-party clients. It does **not** grant access to private
data, chat, conditional moves, or the ability to play on Chess.com.

The UI says exactly this. There is no fake "login with Chess.com" dialog and
no password is ever requested or stored.

## What is deliberately not implemented

- Creating or joining live/daily games on Chess.com.
- Sending moves, messages, challenges, or draw offers.
- Reading private account data that requires a logged-in session.
- Scraping the Chess.com website.
- Impersonating Chess.com branding, pieces, sounds, or move glyphs.
- Re-hosting Chess.com analysis as if it were ours. Our analysis is generated
  by our own pipeline / Stockfish.

If Chess.com later publishes an authorised write/OAuth API, the provider
module is isolated so it can be added without touching game or analysis code.

## Be a good API citizen

- One serial request at a time; no parallel fan-out.
- Descriptive `User-Agent` with a contact URL and version.
- Conditional requests using `ETag` / `If-None-Match` where cached.
- Handle `429 Too Many Requests` with backoff and a clear UI message.
- Cache monthly archives; they do not change for finished months.
- Never retry aggressively; expose errors instead of hiding them.
- Respect the 12–24 hour refresh cadence documented by Chess.com.

## Branding / IP

Chess.com's documentation asks developers to respect their board palettes,
piece designs, sound effects and move-classification glyphs. Cleopatra Chess
uses its own board themes, independently licensed piece sets, its own sounds,
and its own classification vocabulary.
