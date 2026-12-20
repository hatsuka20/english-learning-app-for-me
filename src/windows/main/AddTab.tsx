import { useState } from "react";
import { api, errorMessage } from "../../lib/api";
import type { AddOutcome, NewCard } from "../../lib/types";
import { CardForm } from "./CardForm";

const LAST_TAGS_KEY = "eitan.lastTags";

function loadLastTags(): string[] {
  try {
    const tags: unknown = JSON.parse(localStorage.getItem(LAST_TAGS_KEY) ?? "[]");
    return Array.isArray(tags) ? tags.filter((tag) => typeof tag === "string") : [];
  } catch {
    return [];
  }
}

/** `prefill` goes into the English field of the first form. */
export function AddTab({ prefill }: { prefill: string }) {
  const [tags, setTags] = useState(loadLastTags);
  /** Changing the key starts an empty form, which also moves the focus back to the first field. */
  const [formKey, setFormKey] = useState(0);
  const [outcome, setOutcome] = useState<AddOutcome | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function add(card: NewCard) {
    setOutcome(null);
    setError(null);
    try {
      const outcome = await api.addCard(card);
      setOutcome(outcome);
      if (outcome.result === "added") {
        localStorage.setItem(LAST_TAGS_KEY, JSON.stringify(card.tags));
        setTags(card.tags);
        setFormKey((key) => key + 1);
      }
    } catch (error) {
      setError(errorMessage(error));
    }
  }

  return (
    <>
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      {outcome?.result === "added" && (
        <p className="notice" role="status">
          「{outcome.card.english}」を登録しました。
        </p>
      )}
      {outcome?.result === "duplicate" && (
        <div className="notice error" role="alert">
          <p>
            すでに登録されています: <strong>{outcome.card.english}</strong> {outcome.card.japanese}
          </p>
          <a href={`#edit/${outcome.card.id}`}>このカードを編集する</a>
        </div>
      )}
      <CardForm
        key={formKey}
        initial={{
          kind: "word",
          english: formKey === 0 ? prefill : "",
          japanese: "",
          context: "",
          note: "",
          tags,
        }}
        suggestKind
        submitLabel="登録"
        onSubmit={add}
      />
    </>
  );
}
