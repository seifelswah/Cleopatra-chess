import { useEffect, useState } from "react";
import { BOARD_THEMES, THEMES, useSettings } from "./settingsContext";
import { IconBack, IconChevron, IconUser } from "./icons";

interface SettingsProps {
  onBack: () => void;
  onAccounts: () => void;
}

function Toggle({
  label,
  hint,
  value,
  onChange,
}: {
  label: string;
  hint: string;
  value: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="setting-row">
      <div>
        <b>{label}</b>
        <small>{hint}</small>
      </div>
      <button
        className={`switch${value ? " on" : ""}`}
        role="switch"
        aria-checked={value}
        aria-label={label}
        onClick={() => onChange(!value)}
      >
        <span />
      </button>
    </div>
  );
}

export function Settings({ onBack, onAccounts }: SettingsProps) {
  const { settings, update } = useSettings();
  const [name, setName] = useState(settings.username);

  useEffect(() => {
    setName(settings.username);
  }, [settings.username]);

  return (
    <div className="game-screen">
      <div className="topbar compact">
        <button className="icon-btn back" onClick={onBack} aria-label="Back">
          <IconBack />
        </button>
        <span className="title">Settings</span>
      </div>

      <div className="screen settings-screen">
        <div className="section-head">
          <span>Appearance</span>
        </div>
        <div className="card settings-card">
          <div className="setting-label">Theme</div>
          <div className="theme-grid">
            {THEMES.map((theme) => (
              <button
                key={theme.key}
                className={`theme-option${settings.theme === theme.key ? " on" : ""}`}
                onClick={() => update({ theme: theme.key })}
                aria-pressed={settings.theme === theme.key}
              >
                <span
                  className="theme-preview"
                  style={{ background: theme.bg, borderColor: theme.accent }}
                >
                  <i style={{ background: theme.accent }} />
                  <i />
                  <i />
                </span>
                <span>{theme.label}</span>
              </button>
            ))}
          </div>
        </div>

        <div className="card settings-card">
          <div className="setting-label">Board theme</div>
          <div className="board-theme-grid">
            {BOARD_THEMES.map((board) => (
              <button
                key={board.key}
                className={`board-option${
                  settings.boardTheme === board.key ? " on" : ""
                }`}
                onClick={() => update({ boardTheme: board.key })}
                aria-pressed={settings.boardTheme === board.key}
              >
                <span className="board-preview">
                  <i style={{ background: board.light }} />
                  <i style={{ background: board.dark }} />
                  <i style={{ background: board.dark }} />
                  <i style={{ background: board.light }} />
                </span>
                <span>{board.label}</span>
              </button>
            ))}
          </div>
        </div>

        <div className="section-head">
          <span>Board</span>
        </div>
        <div className="card settings-card">
          <Toggle
            label="Coordinates"
            hint="File and rank labels on the board."
            value={settings.showCoordinates}
            onChange={(value) => update({ showCoordinates: value })}
          />
          <Toggle
            label="Legal move hints"
            hint="Show dots and rings for the selected piece."
            value={settings.highlightLegal}
            onChange={(value) => update({ highlightLegal: value })}
          />
          <Toggle
            label="Last move"
            hint="Tint the squares of the move just played."
            value={settings.showLastMove}
            onChange={(value) => update({ showLastMove: value })}
          />
        </div>

        <div className="section-head">
          <span>Player</span>
        </div>
        <div className="card settings-card">
          <div className="name-row">
            <span className="name-icon">
              <IconUser size={18} />
            </span>
            <input
              value={name}
              maxLength={32}
              placeholder="Display name"
              onChange={(event) => setName(event.target.value)}
              onBlur={() => {
                if (name.trim() && name.trim() !== settings.username) {
                  update({ username: name.trim() });
                }
              }}
            />
            <button
              className="primary small"
              onClick={() => {
                if (name.trim()) update({ username: name.trim() });
              }}
            >
              Save
            </button>
          </div>
        </div>

        <div className="section-head">
          <span>Accounts</span>
        </div>
        <div className="card settings-card">
          <button className="row" onClick={onAccounts}>
            <span className="account-mark lichess">L</span>
            Lichess
            <span className="tail">
              {settings.lichessUsername ? `@${settings.lichessUsername}` : "Connect"}
              <IconChevron size={14} />
            </span>
          </button>
          <button className="row" onClick={onAccounts}>
            <span className="account-mark chesscom">C</span>
            Chess.com
            <span className="tail">
              {settings.chesscomUsername ? `@${settings.chesscomUsername}` : "Connect"}
              <IconChevron size={14} />
            </span>
          </button>
        </div>

        <p className="settings-about">
          Cleopatra Chess 0.1.0 · offline-first · MIT
        </p>
      </div>
    </div>
  );
}
