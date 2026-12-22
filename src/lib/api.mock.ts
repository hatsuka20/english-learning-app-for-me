// An in-memory backend for checking the screens in a browser (`npm run dev`).
// It only imitates the shape of the real behavior; the rules live in eitan-core.

import type { Api } from "./api";
import type { Card, NewCard, Quiz, Settings } from "./types";

/** A function, so that release builds can drop all of this. */
export function createMockApi(): Api {
  let nextId = 1;

  function makeCard(card: Partial<NewCard> & { english: string; japanese: string }): Card {
    return {
      id: nextId++,
      kind: card.kind ?? "word",
      english: card.english.trim(),
      japanese: card.japanese.trim(),
      context: card.context || null,
      cloze_target: card.cloze_target || null,
      note: card.note || null,
      origin: "manual",
      suspended: false,
      created_at: "2026-01-10T03:00:00Z",
      updated_at: "2026-01-10T03:00:00Z",
      due_date: "2026-01-11",
      review_count: 0,
      correct_count: 0,
      tags: card.tags ?? [],
      distractors_ja: card.distractors_ja ?? [],
      distractors_en: card.distractors_en ?? [],
    };
  }

  let cards: Card[] = [
    makeCard({
      english: "ephemeral",
      japanese: "はかない、つかの間の",
      context: "Fame in this world is ephemeral.",
      note: "lasting の対義語として出てきた",
      tags: ["Elden Ring"],
      distractors_ja: ["永遠の", "巨大な"],
    }),
    makeCard({ english: "tarnished", japanese: "色あせた", tags: ["Elden Ring"] }),
    makeCard({ english: "reluctant", japanese: "気が進まない", tags: ["ハリー・ポッター 1巻"] }),
    makeCard({ english: "give up", japanese: "諦める" }),
    makeCard({
      kind: "sentence",
      english: "It does not do to dwell on dreams and forget to live.",
      japanese: "夢にふけって、生きることを忘れてしまうのはよくない。",
      tags: ["ハリー・ポッター 1巻"],
      cloze_target: "dwell",
      distractors_en: ["linger", "dream", "forget"],
    }),
  ];
  let queue = cards.map((card) => card.id);
  let autostart = true;
  let settings: Settings = {
    desired_retention: 0.9,
    max_interval_days: 365,
    daily_limit: 50,
    day_start_hour: 4,
    choice_count: 4,
    quiz_types: { en_to_ja: true, ja_to_en: true, cloze: true },
    popup_interval_min: 30,
    session_size: 3,
    quiet_hours: null,
    pause_in_fullscreen: true,
    autostart_configured: true,
    shortcut: "Ctrl+Alt+E",
    debug_day_offset: 0,
  };

  function find(id: number): Card {
    const card = cards.find((card) => card.id === id);
    if (!card) throw { kind: "card_not_found", detail: `card ${id}` };
    return card;
  }

  const sameText = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

  return {
    async addCard(card) {
      const existing = cards.find((other) => sameText(other.english, card.english));
      if (existing) return { result: "duplicate", card: existing };
      const added = makeCard(card);
      cards = [added, ...cards];
      return { result: "added", card: added };
    },
    async updateCard(id, update) {
      const { english } = update;
      if (english && cards.some((other) => other.id !== id && sameText(other.english, english))) {
        throw { kind: "duplicate_english", detail: english };
      }
      const updated = { ...find(id), ...update };
      cards = cards.map((card) => (card.id === id ? updated : card));
      return updated;
    },
    async deleteCard(id) {
      find(id);
      cards = cards.filter((card) => card.id !== id);
      queue = queue.filter((queued) => queued !== id);
    },
    async getCard(id) {
      return find(id);
    },
    async listCards({ query = "", tag }) {
      return cards.filter(
        (card) =>
          (card.english + card.japanese).toLowerCase().includes(query.toLowerCase()) &&
          (!tag || card.tags.includes(tag)),
      );
    },
    async listTags() {
      const names = [...new Set(cards.flatMap((card) => card.tags))].sort();
      return names.map((name, id) => ({ id, name }));
    },
    async nextQuiz(): Promise<Quiz | null> {
      if (queue.length === 0) return null;
      const card = find(queue[0]);
      // Show the fallback for a card without distractors once as well.
      if (card.english === "give up") {
        const quiz_type = "self";
        return {
          quiz_type,
          prompt: card.english,
          hint: null,
          choices: [],
          correct_index: null,
          card,
        };
      }
      const others = cards.filter((other) => other.id !== card.id);
      const cloze = card.kind === "sentence" && card.cloze_target;
      const answer = cloze ? card.cloze_target! : card.japanese;
      const pool = cloze
        ? [...card.distractors_en, ...others.filter((o) => o.kind === "word").map((o) => o.english)]
        : [...card.distractors_ja, ...others.map((other) => other.japanese), "重い", "軽い"];
      const choices = [...new Set(pool.filter((text) => text !== answer))].slice(
        0,
        settings.choice_count - 1,
      );
      // Puts the answer at a different place for each card.
      const correct_index = card.id % (choices.length + 1);
      choices.splice(correct_index, 0, answer);
      return cloze
        ? {
            quiz_type: "cloze",
            prompt: card.english.replace(answer, "_____"),
            hint: card.japanese,
            choices,
            correct_index,
            card,
          }
        : {
            quiz_type: "en_to_ja",
            prompt: card.english,
            hint: card.context,
            choices,
            correct_index,
            card,
          };
    },
    async submitReview(cardId, _quizType, rating) {
      queue = queue.filter((id) => id !== cardId);
      if (rating === "again") queue.push(cardId);
    },
    async dueSummary() {
      return { remaining_today: queue.length, total_cards: cards.length };
    },
    async getSettings() {
      return settings;
    },
    async setSettings(changed) {
      // Roughly what the app accepts: modifiers, then one key.
      const keys = /^((Ctrl|Alt|Shift|Super)\+)+([A-Z0-9]|F[0-9]{1,2})$/;
      if (changed.shortcut !== "" && !keys.test(changed.shortcut)) {
        throw { kind: "shortcut", detail: changed.shortcut };
      }
      settings = changed;
    },
    async exportData() {
      return "C:\\Users\\me\\Documents\\eitan-2026-12-23.json";
    },
    async importData() {
      // As if the file held "imported", "another import" and the existing "tarnished".
      for (const english of ["imported", "another import"]) {
        cards = [makeCard({ english, japanese: "読み込んだ" }), ...cards];
      }
      return { added: 2, skipped: 1 };
    },
    async getAutostart() {
      return autostart;
    },
    async setAutostart(enabled) {
      autostart = enabled;
    },
    async getClaudeSetup() {
      const home = "C:\\Users\\me";
      const server = `${home}\\.eitan\\bin\\eitan-mcp.exe`;
      const config = "Claude\\claude_desktop_config.json";
      const msix = `${home}\\AppData\\Local\\Packages\\Claude_pzs8sxrjxfjjc\\LocalCache\\Roaming`;
      // `?no-claude-config` imitates a PC where Claude has not written its configuration yet.
      const exists = !location.search.includes("no-claude-config");
      return {
        snippet: JSON.stringify({ mcpServers: { eitan: { command: server, args: [] } } }, null, 2),
        server_path: server,
        server_exists: true,
        config_files: [
          { path: `${home}\\AppData\\Roaming\\${config}`, exists: false },
          { path: `${msix}\\${config}`, exists },
        ],
      };
    },
    async revealClaudeConfig(index) {
      console.info(`revealClaudeConfig ${index}`);
    },
    async closeWindow() {
      console.info("closeWindow");
    },
  };
}
