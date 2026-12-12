import { useCallback, useEffect, useState } from "react";
import { api, type HomeState } from "./api";
import { Accounts } from "./Accounts";
import { Home } from "./Home";
import { Learn } from "./Learn";
import { Play } from "./Play";
import { Puzzles } from "./Puzzles";
import { Review } from "./Review";
import { Settings } from "./Settings";
import {
  BrandMark,
  IconBell,
  IconChevron,
  IconHome,
  IconLearn,
  IconMore,
  IconPlay,
  IconPuzzle,
  IconSearch,
  IconUser,
} from "./icons";

type Tab = "home" | "play" | "puzzles" | "learn" | "more";

const TABS: { id: Tab; label: string; icon: (p: { size?: number }) => JSX.Element }[] = [
  { id: "home", label: "Home", icon: IconHome },
  { id: "play", label: "Play", icon: IconPlay },
  { id: "puzzles", label: "Puzzles", icon: IconPuzzle },
  { id: "learn", label: "Learn", icon: IconLearn },
  { id: "more", label: "More", icon: IconMore },
];

export function App() {
  const [tab, setTab] = useState<Tab>("home");
  const [home, setHome] = useState<HomeState | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [overlay, setOverlay] = useState<
    "review" | "accounts" | "settings" | null
  >(null);

  const say = useCallback((message: string) => {
    setToast(message);
    window.setTimeout(() => setToast(null), 2400);
  }, []);

  const loadHome = useCallback(async () => {
    try {
      setHome(await api.homeState());
    } catch (error) {
      say(String(error));
    }
  }, [say]);

  useEffect(() => {
    void loadHome();
  }, [loadHome]);

  // Refresh the history whenever the player comes back to Home.
  useEffect(() => {
    if (tab === "home") void loadHome();
  }, [tab, loadHome]);

  const startGame = () => setTab("play");

  return (
    <div className="app">
      <div className="frame">
        {!overlay && tab === "home" && (
          <div className="topbar">
            <BrandMark />
            <div className="brand">
              <b>Cleopatra</b>
              <small>CHESS</small>
            </div>
            <div className="spacer" />
            <button className="icon-btn" aria-label="Search" onClick={() => say("Search arrives with online play")}>
              <IconSearch />
            </button>
            <button className="icon-btn" aria-label="Notifications" onClick={() => say("No new notifications")}>
              <IconBell />
              <i className="badge-dot" />
            </button>
            <div className="avatar" aria-hidden>
              <IconUser size={16} />
            </div>
          </div>
        )}

        {!overlay && tab === "home" && (
          <Home
            home={home}
            onStart={startGame}
            onPuzzles={() => setTab("puzzles")}
            onLearn={() => setTab("learn")}
            onReview={() => setOverlay("review")}
          />
        )}

        {!overlay && tab === "puzzles" && (
          <Puzzles home={home} onProgress={() => void loadHome()} />
        )}
        {!overlay && tab === "learn" && <Learn />}
        {!overlay && tab === "more" && (
          <More
            username={home?.username ?? "Player"}
            onReview={() => setOverlay("review")}
            onAccounts={() => setOverlay("accounts")}
            onSettings={() => setOverlay("settings")}
          />
        )}

        {overlay === "review" && <Review onBack={() => setOverlay(null)} />}
        {overlay === "accounts" && (
          <Accounts
            onBack={() => setOverlay(null)}
            onImported={() => void loadHome()}
          />
        )}
        {overlay === "settings" && (
          <Settings
            onBack={() => setOverlay(null)}
            onAccounts={() => setOverlay("accounts")}
          />
        )}

        {!overlay && (
          <div style={{ display: tab === "play" ? "block" : "none", flex: 1, minHeight: 0 }}>
            <Play active={tab === "play"} onExit={() => setTab("home")} />
          </div>
        )}

        {!overlay && tab !== "play" && (
          <nav className="tabbar">
            {TABS.map(({ id, label, icon: Icon }) => (
              <button
                key={id}
                className={`tab${tab === id ? " active" : ""}`}
                onClick={() => setTab(id)}
              >
                <span className="pill">
                  <Icon size={24} />
                </span>
                <span>{label}</span>
              </button>
            ))}
          </nav>
        )}

        {toast && <div className="toast">{toast}</div>}
      </div>
    </div>
  );
}

function More({
  username,
  onReview,
  onAccounts,
  onSettings,
}: {
  username: string;
  onReview: () => void;
  onAccounts: () => void;
  onSettings: () => void;
}) {
  return (
    <>
      <div className="topbar">
        <span className="title">More</span>
      </div>
      <div className="screen">
        <div className="card">
          <div className="row">
            <IconUser size={20} />
            Profile
            <span className="tail">{username}</span>
          </div>
          <button className="row" onClick={onReview}>
            <IconSearch size={20} />
            Analysis &amp; review
            <span className="tail">
              <IconChevron size={14} />
            </span>
          </button>
          <button className="row" onClick={onReview}>
            <IconHome size={20} />
            History
            <span className="tail">
              <IconChevron size={14} />
            </span>
          </button>
          <button className="row" onClick={onSettings}>
            <IconMore size={20} />
            Settings
            <span className="tail">
              <IconChevron size={14} />
            </span>
          </button>
        </div>
        <div className="section-head">
          <span>Accounts</span>
        </div>
        <div className="card">
          <button className="row" onClick={onAccounts}>
            Lichess
            <span className="tail">
              <IconChevron size={14} />
            </span>
          </button>
          <button className="row" onClick={onAccounts}>
            Chess.com
            <span className="tail">
              <IconChevron size={14} />
            </span>
          </button>
        </div>
      </div>
    </>
  );
}
