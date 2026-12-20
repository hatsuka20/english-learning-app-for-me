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
      cloze_target: null,
      note: card.note || null,
      origin: "manual",
      suspended: false,
      created_at: "2026-01-10T03:00:00Z",
      updated_at: "2026-01-10T03:00:00Z",
      due_date: "2026-01-11",
      review_count: 0,
      correct_count: 0,
      tags: card.tags ?? [],
      distractors_ja: [],
      distractors_en: [],
    };
  }

  let cards: Card[] = [
    makeCard({
      english: "ephemeral",
      japanese: "はかない、つかの間の",
      context: "Fame in this world is ephemeral.",
      note: "lasting の対義語として出てきた",
      tags: ["Elden Ring"],
    }),
    makeCard({ english: "tarnished", japanese: "色あせた", tags: ["Elden Ring"] }),
    makeCard({ english: "reluctant", japanese: "気が進まない", tags: ["ハリー・ポッター 1巻"] }),
    makeCard({ english: "give up", japanese: "諦める" }),
    makeCard({
      kind: "sentence",
      english: "It does not do to dwell on dreams and forget to live.",
      japanese: "夢にふけって、生きることを忘れてしまうのはよくない。",
      tags: ["ハリー・ポッター 1巻"],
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
    popup_interval_min: 30,
    session_size: 3,
    quiet_hours: null,
    pause_in_fullscreen: true,
    autostart_configured: true,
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
        return { quiz_type: "self", prompt: card.english, choices: [], correct_index: null, card };
      }
      const wrong = cards.filter((other) => other.id !== card.id).map((other) => other.japanese);
      const correct_index = card.id % 4;
      const choices = wrong.slice(0, 3);
      choices.splice(correct_index, 0, card.japanese);
      return { quiz_type: "en_to_ja", prompt: card.english, choices, correct_index, card };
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
      settings = changed;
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
