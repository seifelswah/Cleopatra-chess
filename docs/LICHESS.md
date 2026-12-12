# Lichess integration

## What we use

Cleopatra Chess uses the official **Lichess API**, documented at
<https://lichess.org/api>. It is a public, read-only HTTP API.

Endpoints used:

| Purpose | Endpoint |
|---|---|
| Public profile, ratings, game counts | `GET /api/user/{username}` |
| Recent games (NDJSON, one game per line) | `GET /api/games/user/{username}` |
| Prove the account belongs to you | `GET /api/account` (Bearer token) |
| Browser sign-in | `GET /oauth`, `POST /api/token` (PKCE) |

Implementation: `crates/app/src/lichess.rs`.

## Playing on Lichess

The **Play → Lichess** tab plays real games on lichess.org through the Board
API. Implementation: `crates/app/src/lichess_play.rs`.

| Purpose | Endpoint |
|---|---|
| Find an opponent | `POST /api/board/seek` (streams `gameStart`) |
| Follow the game | `GET /api/board/game/stream/{id}` (NDJSON) |
| Send a move | `POST /api/board/game/{id}/move/{uci}` |
| Resign / abort | `POST /api/board/game/{id}/resign`, `/abort` |

This needs the `board:play` scope, which the browser sign-in asks for. A token
created before play existed has to be replaced: sign out, sign in again.

What the app does and does not own:

- Lichess pairs the players, owns the clocks and decides the result. The app
  only relays moves and renders the stream, so a dropped connection never
  loses the game — reopening the tab streams the position again.
- Cancelling while searching only stops the local wait; Lichess has no
  seek-cancel call, so a pairing that lands afterwards still opens the game.
- Finished games are saved locally, deduplicated by `lichess:board:{game id}`.

The **Self-hosted** tab is the optional alternative: rooms on a
`cleopatra-server` you run yourself.

## What "connect" means here

There are three ways to add an account:

1. **Username only.** The app reads the public profile and recent games for
   that username. Nothing is authenticated and nothing private is touched.
2. **Sign in with Lichess (browser).** OAuth 2.0 authorization code flow with
   PKCE, described below. This is the normal route.
3. **Username + personal access token.** The token is checked once against
   `/api/account` so the username comes from Lichess rather than from typing.
   A pasted token lives in memory for the session only.

Implementation: `crates/app/src/lichess_oauth.rs`.

## Sign in with Lichess

- `client_id` is `cleopatra-chess`; Lichess needs no client registration and
  no client secret.
- PKCE: a 64-character verifier, `code_challenge = BASE64URL(SHA256(verifier))`,
  method `S256` (the only method Lichess accepts).
- The redirect goes to `http://127.0.0.1:{random port}/callback`, served by a
  one-shot loopback listener inside the app. The `state` parameter is checked
  before the code is used.
- The code is exchanged at `POST https://lichess.org/api/token`, and the token
  is then used once against `/api/account` to learn which account signed in.
- The listener gives up after five minutes; a cancelled consent screen is
  reported as "Lichess sign-in was cancelled".

**Token storage.** An OAuth token is long-lived (about a year, no refresh
token), so the app stores it in its local SQLite settings file to keep you
signed in between launches. It is plain text on your own disk — there is no
keychain integration. "Sign out" deletes it, and you can revoke it at
<https://lichess.org/account/oauth/token>. Passwords are never requested or
stored.

There is no password field, no embedded web view, and no hidden request. The
app cannot start games, send moves, accept challenges or post anything.

## What is deliberately not implemented

- Playing live or correspondence games on Lichess.
- Sending moves, chat, challenges, draw offers or resignations.
- Reading private data (inbox, private studies, private games).
- Scraping the website or copying its board/piece artwork.
- Re-hosting Lichess analysis as if it were ours.

If write access is ever added, it lives behind this module and requires its own
scopes; game and analysis code stay unaware of it.

## Be a good API citizen

- One serial request per action on a single worker thread.
- Descriptive `User-Agent` with the app version.
- `429` is surfaced to the user as "rate limit reached", never retried in a loop.
- Games are requested with `max=20`, and clocks/evaluations are omitted to keep
  the payload small.
- Imported games are deduplicated by their Lichess game URL, so pressing
  "Import all" twice does not create duplicates.

## Branding / IP

Lichess publishes its data under free licences, but its name and logo are not
ours to use. The app links to the account page instead of embedding Lichess
artwork, and uses its own board themes and piece sets.
