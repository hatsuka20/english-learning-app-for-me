import type { Quiz } from "../../lib/types";

export type Session =
  | { phase: "loading" }
  | { phase: "asking"; quiz: Quiz; remaining: number }
  /** Self-report quizzes only: the answer is visible and the user has yet to rate it. */
  | { phase: "revealed"; quiz: Quiz; remaining: number }
  | {
      phase: "answered";
      quiz: Quiz;
      remaining: number;
      /** Null if the user gave up. */
      selected: number | null;
      correct: boolean;
    }
  /** Nothing can be asked now. `remaining` cards are still waiting for a retry today. */
  | { phase: "finished"; remaining: number }
  | { phase: "failed"; message: string };

export type Action =
  | { type: "loaded"; quiz: Quiz | null; remaining: number }
  | { type: "select"; index: number }
  | { type: "giveUp" }
  | { type: "reveal" }
  | { type: "next" }
  | { type: "failed"; message: string };

export const initialSession: Session = { phase: "loading" };

export function reduce(session: Session, action: Action): Session {
  switch (action.type) {
    case "loaded": {
      const { quiz, remaining } = action;
      return quiz ? { phase: "asking", quiz, remaining } : { phase: "finished", remaining };
    }
    case "select":
    case "giveUp": {
      if (session.phase !== "asking") return session;
      const { quiz, remaining } = session;
      const selected = action.type === "select" ? action.index : null;
      const correct = selected !== null && selected === quiz.correct_index;
      return { phase: "answered", quiz, remaining, selected, correct };
    }
    case "reveal":
      return session.phase === "asking" ? { ...session, phase: "revealed" } : session;
    case "next":
      return session.phase === "asking" ? session : { phase: "loading" };
    case "failed":
      return { phase: "failed", message: action.message };
  }
}
