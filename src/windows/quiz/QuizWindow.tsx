import { useCallback, useEffect, useReducer, useRef } from "react";
import { api, errorMessage } from "../../lib/api";
import type { Quiz, Rating } from "../../lib/types";
import { AnswerDetails } from "./AnswerDetails";
import { initialSession, reduce } from "./session";
import { useIdleTimeout } from "./useIdleTimeout";

const AUTO_ADVANCE_MS = 1500;
const IDLE_CLOSE_MS = 5 * 60 * 1000;

interface Props {
  /** Opened by the timer: ends after a few cards and closes instead of showing a summary. */
  isPopup: boolean;
}

export function QuizWindow({ isPopup }: Props) {
  const [session, dispatch] = useReducer(reduce, initialSession);
  const askedAt = useRef(0);
  const elapsedMs = useRef(0);
  /** The one review sent for the current quiz. */
  const submission = useRef<Promise<void> | null>(null);
  const askedCount = useRef(0);

  useIdleTimeout(() => void api.closeWindow(), IDLE_CLOSE_MS);

  useEffect(() => {
    if (session.phase !== "loading") return;
    let stale = false;
    Promise.all([api.nextQuiz(), api.dueSummary(), api.getSettings()]).then(
      ([quiz, summary, settings]) => {
        if (stale) return;
        if (isPopup && (!quiz || askedCount.current >= settings.session_size)) {
          void api.closeWindow();
          return;
        }
        askedCount.current += 1;
        submission.current = null;
        askedAt.current = performance.now();
        dispatch({ type: "loaded", quiz, remaining: summary.remaining_today });
      },
      (error) => {
        if (!stale) dispatch({ type: "failed", message: errorMessage(error) });
      },
    );
    return () => {
      stale = true;
    };
  }, [session.phase, isPopup]);

  /** Only the first call per quiz sends anything; later calls wait for the same request. */
  const submit = useCallback((quiz: Quiz, rating: Rating) => {
    submission.current ??= api.submitReview(
      quiz.card.id,
      quiz.quiz_type,
      rating,
      Math.round(elapsedMs.current),
    );
    return submission.current;
  }, []);

  const submitAndAdvance = useCallback(
    async (quiz: Quiz, rating: Rating) => {
      try {
        await submit(quiz, rating);
        dispatch({ type: "next" });
      } catch (error) {
        dispatch({ type: "failed", message: errorMessage(error) });
      }
    },
    [submit],
  );

  useEffect(() => {
    if (session.phase !== "answered" || !session.correct) return;
    const { quiz } = session;
    const timer = setTimeout(() => void submitAndAdvance(quiz, "good"), AUTO_ADVANCE_MS);
    return () => clearTimeout(timer);
  }, [session, submitAndAdvance]);

  const stopClock = useCallback(() => {
    elapsedMs.current = performance.now() - askedAt.current;
  }, []);

  function answer(quiz: Quiz, index: number | null) {
    stopClock();
    dispatch(index === null ? { type: "giveUp" } : { type: "select", index });
    if (index === null || index !== quiz.correct_index) {
      submit(quiz, "again").catch((error) =>
        dispatch({ type: "failed", message: errorMessage(error) }),
      );
    }
  }

  async function close() {
    if (session.phase === "answered") {
      // Closing before the automatic advance must not lose the answer.
      try {
        await submit(session.quiz, session.correct ? "good" : "again");
      } catch (error) {
        dispatch({ type: "failed", message: errorMessage(error) });
        return;
      }
    }
    await api.closeWindow();
  }

  if (session.phase === "loading") return <main className="quiz" aria-busy="true" />;

  if (session.phase === "failed") {
    return (
      <main className="quiz quiz-message">
        <p role="alert">{session.message}</p>
        <div className="actions">
          <button className="primary" onClick={() => dispatch({ type: "next" })}>
            再試行
          </button>
          <button onClick={() => void api.closeWindow()}>閉じる</button>
        </div>
      </main>
    );
  }

  if (session.phase === "finished") {
    return (
      <main className="quiz quiz-message">
        {session.remaining > 0 ? (
          <p>
            いま出せる問題はありません。
            <br />
            間違えた {session.remaining} 問は、10 分ほどたつとまた出ます。
          </p>
        ) : (
          <p>今日の復習は終わりです。</p>
        )}
        <button className="primary" onClick={() => void api.closeWindow()}>
          閉じる
        </button>
      </main>
    );
  }

  const { quiz, remaining } = session;
  const isSelfReport = quiz.correct_index === null;
  return (
    <main className="quiz">
      <header className="quiz-header" data-tauri-drag-region>
        <span>残り {remaining} 問</span>
        <button className="quiet" onClick={() => void close()}>
          あとで
        </button>
      </header>

      <div className="quiz-body">
        <div className="prompt">
          <p className={quiz.card.kind === "sentence" ? "prompt-text sentence" : "prompt-text"}>
            {quiz.prompt}
          </p>
          {session.phase === "asking" && quiz.card.context && (
            <p className="prompt-context">{quiz.card.context}</p>
          )}
        </div>

        {!isSelfReport && (
          <div className="choices">
            {quiz.choices.map((choice, index) => (
              <button
                key={choice}
                className={choiceClass(
                  index,
                  quiz,
                  session.phase === "answered" ? session.selected : undefined,
                )}
                disabled={session.phase !== "asking"}
                onClick={() => answer(quiz, index)}
              >
                {choice}
              </button>
            ))}
          </div>
        )}

        {session.phase !== "asking" && <AnswerDetails card={quiz.card} />}
      </div>

      {session.phase === "asking" && (
        <div className="actions">
          {isSelfReport ? (
            <button
              className="primary"
              onClick={() => {
                stopClock();
                dispatch({ type: "reveal" });
              }}
            >
              答えを見る
            </button>
          ) : (
            <button onClick={() => answer(quiz, null)}>わからない</button>
          )}
        </div>
      )}

      {session.phase === "revealed" && (
        <div className="actions">
          <button className="primary" onClick={() => void submitAndAdvance(quiz, "good")}>
            覚えていた
          </button>
          <button onClick={() => void submitAndAdvance(quiz, "again")}>忘れていた</button>
        </div>
      )}

      {session.phase === "answered" && (
        <div className="actions">
          <strong role="status" className={session.correct ? "verdict correct" : "verdict wrong"}>
            {session.correct ? "正解" : session.selected === null ? "答えはこちら" : "不正解"}
          </strong>
          {session.correct ? (
            <button onClick={() => void submitAndAdvance(quiz, "easy")}>簡単</button>
          ) : (
            <button className="primary" onClick={() => void submitAndAdvance(quiz, "again")}>
              次へ
            </button>
          )}
        </div>
      )}
    </main>
  );
}

/** `selected` is undefined until the quiz is answered. */
function choiceClass(index: number, quiz: Quiz, selected: number | null | undefined): string {
  if (selected === undefined) return "choice";
  if (index === quiz.correct_index) return "choice correct";
  return index === selected ? "choice wrong" : "choice";
}
