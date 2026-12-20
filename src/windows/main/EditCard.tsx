import { useEffect, useState } from "react";
import { api, errorMessage } from "../../lib/api";
import type { Card, CardUpdate } from "../../lib/types";
import { CardForm } from "./CardForm";

function backToList() {
  location.hash = "#list";
}

export function EditCard({ id }: { id: number }) {
  const [card, setCard] = useState<Card | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmingDelete, setConfirmingDelete] = useState(false);

  useEffect(() => {
    api.getCard(id).then(setCard, (error) => setError(errorMessage(error)));
  }, [id]);

  async function run(action: () => Promise<unknown>) {
    setError(null);
    try {
      await action();
      backToList();
    } catch (error) {
      setError(errorMessage(error));
    }
  }
  const update = (change: CardUpdate) => run(() => api.updateCard(id, change));

  return (
    <>
      <p>
        <a href="#list">← 一覧に戻る</a>
      </p>
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      {card && (
        <CardForm
          initial={{
            ...card,
            context: card.context ?? "",
            cloze_target: card.cloze_target ?? "",
            note: card.note ?? "",
          }}
          submitLabel="保存"
          showDistractors
          onSubmit={(form) =>
            update({
              kind: form.kind,
              english: form.english,
              japanese: form.japanese,
              context: form.context,
              cloze_target: form.cloze_target,
              note: form.note,
              tags: form.tags,
              distractors_ja: form.distractors_ja,
              distractors_en: form.distractors_en,
            })
          }
        >
          <button type="button" onClick={() => void update({ suspended: !card.suspended })}>
            {card.suspended ? "出題を再開" : "出題を休止"}
          </button>
          {confirmingDelete ? (
            <>
              <button
                type="button"
                className="danger"
                onClick={() => void run(() => api.deleteCard(id))}
              >
                復習の記録ごと削除する
              </button>
              <button type="button" onClick={() => setConfirmingDelete(false)}>
                やめる
              </button>
            </>
          ) : (
            <button type="button" onClick={() => setConfirmingDelete(true)}>
              削除
            </button>
          )}
        </CardForm>
      )}
    </>
  );
}
