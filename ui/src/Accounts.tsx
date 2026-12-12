import { useCallback, useEffect, useState } from "react";
import {
  api,
  type AccountState,
  type ChesscomProfile,
  type LichessProfile,
} from "./api";
import { IconBack, IconBolt, IconUser } from "./icons";
import { useSettings } from "./settingsContext";

interface AccountsProps {
  onBack: () => void;
  onImported: () => void;
}

type Busy = "lichess" | "chesscom" | "importLichess" | "importChesscom" | null;

function rating(value: number | null): string {
  return value == null ? "—" : String(value);
}

export function Accounts({ onBack, onImported }: AccountsProps) {
  const { reload } = useSettings();
  const [account, setAccount] = useState<AccountState | null>(null);
  const [lichessUser, setLichessUser] = useState("");
  const [lichessToken, setLichessToken] = useState("");
  const [chesscomUser, setChesscomUser] = useState("");
  const [lichessProfile, setLichessProfile] = useState<LichessProfile | null>(null);
  const [chesscomProfile, setChesscomProfile] =
    useState<ChesscomProfile | null>(null);
  const [busy, setBusy] = useState<Busy>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const state = await api.accountState();
      setAccount(state);
      setLichessUser((current) => current || state.lichessUsername);
      setChesscomUser((current) => current || state.chesscomUsername);
      void reload();
    } catch (err) {
      setError(String(err));
    }
  }, [reload]);

  useEffect(() => {
    void load();
  }, [load]);

  const say = (text: string) => {
    setMessage(text);
    setError(null);
  };

  const connectLichess = async () => {
    setBusy("lichess");
    setError(null);
    setMessage(null);
    try {
      const profile = await api.connectLichess(lichessUser, lichessToken);
      setLichessProfile(profile);
      setLichessToken("");
      say(`Connected to Lichess as ${profile.username}.`);
      await load();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  };

  const connectChesscom = async () => {
    setBusy("chesscom");
    setError(null);
    setMessage(null);
    try {
      const profile = await api.connectChesscom(chesscomUser);
      setChesscomProfile(profile);
      say(`Connected to Chess.com as ${profile.username}.`);
      await load();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  };

  const importGames = async (source: "lichess" | "chesscom") => {
    setBusy(source === "lichess" ? "importLichess" : "importChesscom");
    setError(null);
    setMessage(null);
    try {
      const result = await api.importGames(source);
      const name = source === "lichess" ? "Lichess" : "Chess.com";
      say(
        `${name}: ${result.imported} game${result.imported === 1 ? "" : "s"} imported` +
          (result.skipped > 0 ? `, ${result.skipped} already saved` : "") +
          (result.failed > 0 ? `, ${result.failed} could not be read` : "") +
          ".",
      );
      if (result.imported > 0) onImported();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  };

  const disconnect = async (source: "lichess" | "chesscom") => {
    try {
      setAccount(
        source === "lichess"
          ? await api.disconnectLichess()
          : await api.disconnectChesscom(),
      );
      if (source === "lichess") {
        setLichessProfile(null);
        setLichessUser("");
        setLichessToken("");
      } else {
        setChesscomProfile(null);
        setChesscomUser("");
      }
      say(`Disconnected ${source === "lichess" ? "Lichess" : "Chess.com"}.`);
      void reload();
    } catch (err) {
      setError(String(err));
    }
  };

  const lichessConnected = Boolean(account?.lichessUsername);
  const chesscomConnected = Boolean(account?.chesscomUsername);

  return (
    <div className="game-screen">
      <div className="topbar compact">
        <button className="icon-btn back" onClick={onBack} aria-label="Back">
          <IconBack />
        </button>
        <span className="title">Accounts</span>
      </div>

      <div className="screen accounts-screen">
        <p className="muted">
          Read-only connections. Games are imported into your local history;
          passwords are never requested or stored.
        </p>

        {message && <div className="notice ok">{message}</div>}
        {error && <div className="notice bad">{error}</div>}

        <div className="card account-card">
          <div className="account-head">
            <span className="account-mark lichess">L</span>
            <div>
              <b>Lichess</b>
              <small>
                {lichessConnected
                  ? `@${account?.lichessUsername}${account?.lichessSignedIn ? " · signed in" : ""}`
                  : "Not connected"}
              </small>
            </div>
            {lichessConnected && (
              <button className="link-btn" onClick={() => void disconnect("lichess")}>
                Sign out
              </button>
            )}
          </div>

          {lichessProfile && (
            <div className="ratings">
              <span><b>{rating(lichessProfile.bullet)}</b>Bullet</span>
              <span><b>{rating(lichessProfile.blitz)}</b>Blitz</span>
              <span><b>{rating(lichessProfile.rapid)}</b>Rapid</span>
              <span><b>{rating(lichessProfile.classical)}</b>Classical</span>
            </div>
          )}

          <label className="field">
            <span>Username</span>
            <input
              value={lichessUser}
              placeholder="your Lichess name"
              autoCapitalize="none"
              autoCorrect="off"
              onChange={(event) => setLichessUser(event.target.value)}
            />
          </label>
          <label className="field">
            <span>Personal token (optional, proves ownership)</span>
            <input
              value={lichessToken}
              type="password"
              placeholder="lip_…"
              autoCapitalize="none"
              autoCorrect="off"
              onChange={(event) => setLichessToken(event.target.value)}
            />
          </label>

          <div className="account-actions">
            <button
              className="primary"
              onClick={() => void connectLichess()}
              disabled={busy != null}
            >
              {busy === "lichess" ? "Connecting…" : "Connect"}
            </button>
            <button
              className="secondary"
              onClick={() => void importGames("lichess")}
              disabled={busy != null || !lichessConnected}
            >
              {busy === "importLichess" ? "Importing…" : "Import 20 games"}
            </button>
          </div>
        </div>

        <div className="card account-card">
          <div className="account-head">
            <span className="account-mark chesscom">C</span>
            <div>
              <b>Chess.com</b>
              <small>
                {chesscomConnected
                  ? `@${account?.chesscomUsername}`
                  : "Not connected"}
              </small>
            </div>
            {chesscomConnected && (
              <button
                className="link-btn"
                onClick={() => void disconnect("chesscom")}
              >
                Disconnect
              </button>
            )}
          </div>

          {chesscomProfile && (
            <div className="ratings">
              <span><b>{rating(chesscomProfile.bullet)}</b>Bullet</span>
              <span><b>{rating(chesscomProfile.blitz)}</b>Blitz</span>
              <span><b>{rating(chesscomProfile.rapid)}</b>Rapid</span>
              <span><b>{rating(chesscomProfile.daily)}</b>Daily</span>
            </div>
          )}

          <label className="field">
            <span>Username</span>
            <input
              value={chesscomUser}
              placeholder="your Chess.com name"
              autoCapitalize="none"
              autoCorrect="off"
              onChange={(event) => setChesscomUser(event.target.value)}
            />
          </label>

          <div className="account-actions">
            <button
              className="primary"
              onClick={() => void connectChesscom()}
              disabled={busy != null}
            >
              {busy === "chesscom" ? "Connecting…" : "Connect"}
            </button>
            <button
              className="secondary"
              onClick={() => void importGames("chesscom")}
              disabled={busy != null || !chesscomConnected}
            >
              {busy === "importChesscom" ? "Importing…" : "Import 30 games"}
            </button>
          </div>
        </div>

        <div className="card account-note">
          <IconUser size={18} />
          <p>
            Imported games land in Home and can be opened in Game review for
            accuracy, move quality and a replayable board.
          </p>
          <IconBolt size={16} />
        </div>
      </div>
    </div>
  );
}
