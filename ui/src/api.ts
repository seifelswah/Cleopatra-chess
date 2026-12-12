import { invoke } from "@tauri-apps/api/core";

export type ColorName = "white" | "black";

export interface GameView {
  fen: string;
  turn: ColorName;
  status: string;
  result: string | null;
  lastMove: [string, string] | null;
  history: string[];
  userColor: ColorName;
  botLevel: string;
  inCheck: boolean;
}

export interface GameRow {
  id: number;
  white: string;
  black: string;
  result: string | null;
  playedAt: string;
  plies: number;
  userColor: ColorName | null;
  source: string;
}

export interface Stats {
  games: number;
  wins: number;
  losses: number;
  draws: number;
  puzzlesAttempted: number;
  puzzlesSolved: number;
  avgAccuracy: number | null;
}

export interface AppSettings {
  username: string;
  theme: string;
  boardTheme: string;
  showCoordinates: boolean;
  highlightLegal: boolean;
  showLastMove: boolean;
  sound: boolean;
  lichessUsername: string;
  chesscomUsername: string;
}

export interface LessonSection {
  heading: string;
  body: string;
  fen: string | null;
}

export interface LessonChapter {
  title: string;
  subtitle: string;
  sections: LessonSection[];
}

export interface HomeState {
  username: string;
  games: GameRow[];
  stats: Stats;
}

export interface PuzzleView {
  id: string;
  fen: string;
  turn: ColorName;
  flipped: boolean;
  lastMove: [string, string] | null;
  history: string[];
  rating: number;
  themes: string[];
  url: string;
  status: "solving" | "solved" | "failed";
  message: string;
  solution: string[];
  step: number;
  total: number;
  inCheck: boolean;
}

export interface AccountState {
  lichessUsername: string;
  chesscomUsername: string;
  lichessSignedIn: boolean;
}

export interface LichessProfile {
  username: string;
  title: string | null;
  url: string;
  online: boolean;
  verified: boolean;
  bullet: number | null;
  blitz: number | null;
  rapid: number | null;
  classical: number | null;
  games: number | null;
  wins: number | null;
  losses: number | null;
  draws: number | null;
}

export interface ChesscomProfile {
  username: string;
  name: string | null;
  title: string | null;
  url: string | null;
  status: string | null;
  followers: number | null;
  rapid: number | null;
  blitz: number | null;
  bullet: number | null;
  daily: number | null;
}

export interface ImportResult {
  source: string;
  imported: number;
  skipped: number;
  failed: number;
}

export interface ReviewRow {
  id: number;
  white: string;
  black: string;
  result: ColorName | "draw" | null;
  source: string;
  playedAt: string;
  plies: number;
  userColor: ColorName | null;
  accuracyWhite: number | null;
  accuracyBlack: number | null;
}

export interface ReviewMove {
  ply: number;
  number: number;
  side: ColorName;
  san: string;
  uci: string;
  class: string;
  label: string;
  glyph: string;
  accuracy: number;
  cpLoss: number;
  evalCp: number;
  evalText: string;
  best: string | null;
}

export interface ReviewView {
  id: number;
  white: string;
  black: string;
  result: ColorName | "draw" | null;
  userColor: ColorName | null;
  source: string;
  accWhite: number | null;
  accBlack: number | null;
  moves: ReviewMove[];
  fens: string[];
  counts: Record<string, number>;
}

const hasTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!hasTauri) {
    return Promise.reject(
      new Error("Cleopatra Chess UI must run inside its Tauri shell"),
    );
  }
  return invoke<T>(command, args);
}

export const api = {
  appSettings: () => call<AppSettings>("app_settings"),
  saveAppSettings: (settings: AppSettings) =>
    call<AppSettings>("save_app_settings", { settings }),
  lessons: () => call<LessonChapter[]>("lessons"),
  homeState: () => call<HomeState>("home_state"),
  newBotGame: (botLevel: string, userColor: ColorName) =>
    call<GameView>("new_bot_game", { botLevel, userColor }),
  playMove: (from: string, to: string, promotion?: string | null) =>
    call<GameView>("play_move", { from, to, promotion: promotion ?? null }),
  botMove: () => call<GameView>("bot_move"),
  undo: () => call<GameView>("undo"),
  legalTargets: (from: string) => call<string[]>("legal_targets", { from }),
  resign: () => call<GameView>("resign"),
  hint: () => call<[string, string]>("hint"),

  puzzleNew: (minRating?: number) =>
    call<PuzzleView>("puzzle_new", { minRating: minRating ?? null }),
  puzzleTargets: (from: string) =>
    call<string[]>("puzzle_targets", { from }),
  puzzleMove: (from: string, to: string, promotion?: string | null) =>
    call<PuzzleView>("puzzle_move", {
      from,
      to,
      promotion: promotion ?? null,
    }),
  puzzleHint: () => call<[string, string]>("puzzle_hint"),

  accountState: () => call<AccountState>("account_state"),
  connectLichess: (username: string, token: string) =>
    call<LichessProfile>("connect_lichess", { username, token }),
  connectChesscom: (username: string) =>
    call<ChesscomProfile>("connect_chesscom", { username }),
  disconnectLichess: () => call<AccountState>("disconnect_lichess"),
  disconnectChesscom: () => call<AccountState>("disconnect_chesscom"),
  importGames: (source: "lichess" | "chesscom") =>
    call<ImportResult>("import_games", { source }),

  reviewGames: (limit?: number) =>
    call<ReviewRow[]>("review_games", { limit: limit ?? null }),
  reviewGame: (id: number) => call<ReviewView>("review_game", { id }),
};
