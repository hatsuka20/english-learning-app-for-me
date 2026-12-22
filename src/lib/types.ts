// Mirrors the serialized types of eitan-core.

export type CardKind = "word" | "sentence";
export type QuizType = "en_to_ja" | "ja_to_en" | "cloze" | "self";
export type Rating = "again" | "good" | "easy";

export interface Card {
  id: number;
  kind: CardKind;
  english: string;
  japanese: string;
  context: string | null;
  cloze_target: string | null;
  note: string | null;
  origin: "manual" | "mcp";
  suspended: boolean;
  created_at: string;
  updated_at: string;
  /** YYYY-MM-DD */
  due_date: string;
  review_count: number;
  correct_count: number;
  tags: string[];
  distractors_ja: string[];
  distractors_en: string[];
}

export interface NewCard {
  kind: CardKind;
  english: string;
  japanese: string;
  context: string;
  note: string;
  tags: string[];
  /** Sentence cards only. Empty lets eitan-core decide for word cards. */
  cloze_target?: string;
  distractors_ja?: string[];
  distractors_en?: string[];
}

/** Omitted fields stay unchanged. An empty string clears an optional field. */
export type CardUpdate = Partial<NewCard & { suspended: boolean }>;

export interface CardFilter {
  query?: string;
  tag?: string;
  limit?: number;
}

export interface AddOutcome {
  result: "added" | "duplicate";
  card: Card;
}

export interface Tag {
  id: number;
  name: string;
}

export interface Quiz {
  quiz_type: QuizType;
  prompt: string;
  /** Under the prompt: the context for en_to_ja, the translation for cloze. */
  hint: string | null;
  choices: string[];
  /** Null for the "self" type, which has no choices. */
  correct_index: number | null;
  card: Card;
}

export interface DueSummary {
  remaining_today: number;
  total_cards: number;
}

export interface ClaudeSetup {
  /** To paste into claude_desktop_config.json. */
  snippet: string;
  server_path: string;
  server_exists: boolean;
  config_files: { path: string; exists: boolean }[];
}

export interface Settings {
  desired_retention: number;
  max_interval_days: number;
  daily_limit: number;
  day_start_hour: number;
  choice_count: number;
  quiz_types: { en_to_ja: boolean; ja_to_en: boolean; cloze: boolean };
  popup_interval_min: number;
  session_size: number;
  /** Local times as HH:MM:SS. */
  quiet_hours: { start: string; end: string } | null;
  pause_in_fullscreen: boolean;
  autostart_configured: boolean;
  /** Such as "Ctrl+Alt+E". Empty turns it off. */
  shortcut: string;
  debug_day_offset: number;
}

export interface ImportSummary {
  added: number;
  /** Cards whose English text was already there. They were left as they were. */
  skipped: number;
}
