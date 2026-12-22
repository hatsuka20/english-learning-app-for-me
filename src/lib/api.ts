import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { createMockApi } from "./api.mock";
import type {
  AddOutcome,
  Card,
  CardFilter,
  CardUpdate,
  ClaudeSetup,
  DueSummary,
  ImportSummary,
  NewCard,
  Quiz,
  QuizType,
  Rating,
  Settings,
  Tag,
} from "./types";

export interface Api {
  addCard(card: NewCard): Promise<AddOutcome>;
  updateCard(id: number, update: CardUpdate): Promise<Card>;
  deleteCard(id: number): Promise<void>;
  getCard(id: number): Promise<Card>;
  listCards(filter: CardFilter): Promise<Card[]>;
  listTags(): Promise<Tag[]>;
  nextQuiz(): Promise<Quiz | null>;
  submitReview(
    cardId: number,
    quizType: QuizType,
    rating: Rating,
    elapsedMs: number,
  ): Promise<void>;
  dueSummary(): Promise<DueSummary>;
  getSettings(): Promise<Settings>;
  setSettings(settings: Settings): Promise<void>;
  /** Null if this build cannot start with Windows. */
  getAutostart(): Promise<boolean | null>;
  setAutostart(enabled: boolean): Promise<void>;
  getClaudeSetup(): Promise<ClaudeSetup>;
  /** Opens Explorer at `config_files[index]` of the setup. */
  revealClaudeConfig(index: number): Promise<void>;
  /** Asks where to save. The path written, or null if the user cancelled. */
  exportData(): Promise<string | null>;
  /** Asks for a file. Null if the user cancelled. */
  importData(): Promise<ImportSummary | null>;
  closeWindow(): Promise<void>;
}

const tauriApi: Api = {
  addCard: (card) => invoke("add_card", { card }),
  updateCard: (id, update) => invoke("update_card", { id, update }),
  deleteCard: (id) => invoke("delete_card", { id }),
  getCard: (id) => invoke("get_card", { id }),
  listCards: (filter) => invoke("list_cards", { filter }),
  listTags: () => invoke("list_tags"),
  nextQuiz: () => invoke("next_quiz"),
  submitReview: (cardId, quizType, rating, elapsedMs) =>
    invoke("submit_review", { cardId, quizType, rating, elapsedMs }),
  dueSummary: () => invoke("due_summary"),
  getSettings: () => invoke("get_settings"),
  setSettings: (settings) => invoke("set_settings", { settings }),
  getAutostart: () => invoke("get_autostart"),
  setAutostart: (enabled) => invoke("set_autostart", { enabled }),
  getClaudeSetup: () => invoke("get_claude_setup"),
  revealClaudeConfig: (index) => invoke("reveal_claude_config", { index }),
  exportData: () => invoke("export_data"),
  importData: () => invoke("import_data"),
  closeWindow: () => getCurrentWindow().close(),
};

/** In a plain browser during development there is no backend, so a mock stands in. */
export const api: Api =
  import.meta.env.DEV && !("__TAURI_INTERNALS__" in window) ? createMockApi() : tauriApi;

const ERROR_MESSAGES: Record<string, string> = {
  card_not_found: "このカードはすでに削除されています。",
  duplicate_english: "同じ英語のカードがすでにあります。",
  invalid: "入力内容に誤りがあります。",
  file: "ファイルを読み書きできませんでした。",
  not_an_export: "eitan のエクスポートファイルとして読めませんでした。何も変更していません。",
  shortcut:
    "ショートカットを登録できません。書き方が違うか、ほかのアプリが同じキーを使っています。",
};

/** A message for the user. The details go to the console. */
export function errorMessage(error: unknown): string {
  console.error(error);
  const kind = (error as { kind?: string } | null)?.kind ?? "";
  return ERROR_MESSAGES[kind] ?? "処理に失敗しました。もう一度お試しください。";
}
