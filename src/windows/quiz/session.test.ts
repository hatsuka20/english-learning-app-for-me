import { describe, expect, test } from "vitest";
import type { Card, Quiz } from "../../lib/types";
import { type Session, initialSession, reduce } from "./session";

const card = { id: 1, english: "ephemeral", japanese: "はかない" } as Card;
const choiceQuiz: Quiz = {
  quiz_type: "en_to_ja",
  prompt: "ephemeral",
  hint: null,
  choices: ["永遠の", "はかない", "巨大な", "重い"],
  correct_index: 1,
  card,
};
const selfQuiz: Quiz = { ...choiceQuiz, quiz_type: "self", choices: [], correct_index: null };

const asking = (quiz: Quiz): Session =>
  reduce(initialSession, { type: "loaded", quiz, remaining: 3 });

describe("quiz session", () => {
  test("a loaded quiz waits for an answer", () => {
    expect(asking(choiceQuiz)).toEqual({ phase: "asking", quiz: choiceQuiz, remaining: 3 });
  });

  test("no quiz ends the session and keeps the number of waiting cards", () => {
    expect(reduce(initialSession, { type: "loaded", quiz: null, remaining: 2 })).toEqual({
      phase: "finished",
      remaining: 2,
    });
  });

  test("choosing the correct answer", () => {
    expect(reduce(asking(choiceQuiz), { type: "select", index: 1 })).toEqual({
      phase: "answered",
      quiz: choiceQuiz,
      remaining: 3,
      selected: 1,
      correct: true,
    });
  });

  test("choosing a wrong answer", () => {
    expect(reduce(asking(choiceQuiz), { type: "select", index: 0 })).toMatchObject({
      phase: "answered",
      selected: 0,
      correct: false,
    });
  });

  test("giving up counts as wrong without a selected choice", () => {
    expect(reduce(asking(choiceQuiz), { type: "giveUp" })).toMatchObject({
      phase: "answered",
      selected: null,
      correct: false,
    });
  });

  test("a second click after answering changes nothing", () => {
    const answered = reduce(asking(choiceQuiz), { type: "select", index: 0 });
    expect(reduce(answered, { type: "select", index: 1 })).toBe(answered);
    expect(reduce(answered, { type: "giveUp" })).toBe(answered);
  });

  test("a self-report quiz reveals the answer instead of being graded", () => {
    expect(reduce(asking(selfQuiz), { type: "reveal" })).toEqual({
      phase: "revealed",
      quiz: selfQuiz,
      remaining: 3,
    });
  });

  test("moving on loads the next quiz, from both the answered and the revealed state", () => {
    const answered = reduce(asking(choiceQuiz), { type: "select", index: 0 });
    const revealed = reduce(asking(selfQuiz), { type: "reveal" });
    expect(reduce(answered, { type: "next" })).toEqual({ phase: "loading" });
    expect(reduce(revealed, { type: "next" })).toEqual({ phase: "loading" });
  });

  test("an unanswered quiz cannot be skipped", () => {
    const state = asking(choiceQuiz);
    expect(reduce(state, { type: "next" })).toBe(state);
  });

  test("a failure is shown and can be retried", () => {
    const failed = reduce(asking(choiceQuiz), { type: "failed", message: "保存できません" });
    expect(failed).toEqual({ phase: "failed", message: "保存できません" });
    expect(reduce(failed, { type: "next" })).toEqual({ phase: "loading" });
  });
});
