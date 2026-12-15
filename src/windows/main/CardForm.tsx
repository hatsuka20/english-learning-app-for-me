import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { api } from "../../lib/api";
import type { CardKind, NewCard } from "../../lib/types";
import { TagInput } from "./TagInput";

interface Props {
  initial: NewCard;
  /** Suggest the kind from the English text until the user picks one. */
  suggestKind?: boolean;
  submitLabel: string;
  onSubmit: (card: NewCard) => Promise<void>;
  /** More buttons next to the submit button. */
  children?: ReactNode;
}

function suggestedKind(english: string): CardKind {
  return english.trim().split(/\s+/).length >= 4 ? "sentence" : "word";
}

export function CardForm({ initial, suggestKind = false, submitLabel, onSubmit, children }: Props) {
  const [card, setCard] = useState(initial);
  const [kindIsSuggested, setKindIsSuggested] = useState(suggestKind);
  const [saving, setSaving] = useState(false);
  const [knownTags, setKnownTags] = useState<string[]>([]);
  const englishRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    englishRef.current?.focus();
    // Suggestions are optional, so a failure here is not worth interrupting the user.
    api.listTags().then((tags) => setKnownTags(tags.map((tag) => tag.name)), console.error);
  }, []);

  const set = (change: Partial<NewCard>) => setCard((current) => ({ ...current, ...change }));
  const kind = kindIsSuggested ? suggestedKind(card.english) : card.kind;
  const canSubmit = card.english.trim() !== "" && card.japanese.trim() !== "" && !saving;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!canSubmit) return;
    setSaving(true);
    try {
      await onSubmit({ ...card, kind });
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="card-form" onSubmit={(event) => void submit(event)}>
      <label>
        <span>英語</span>
        <textarea
          ref={englishRef}
          rows={2}
          lang="en"
          spellCheck={false}
          value={card.english}
          onChange={(event) => set({ english: event.target.value })}
        />
      </label>
      <label>
        <span>訳</span>
        <textarea
          rows={2}
          value={card.japanese}
          onChange={(event) => set({ japanese: event.target.value })}
        />
      </label>
      <fieldset>
        <legend>種別</legend>
        {(["word", "sentence"] as const).map((value) => (
          <label key={value} className="radio">
            <input
              type="radio"
              name="kind"
              checked={kind === value}
              onChange={() => {
                setKindIsSuggested(false);
                set({ kind: value });
              }}
            />
            {value === "word" ? "単語・熟語" : "文"}
          </label>
        ))}
      </fieldset>
      <TagInput tags={card.tags} suggestions={knownTags} onChange={(tags) => set({ tags })} />
      {kind === "word" && (
        <label>
          <span>元の英文(任意)</span>
          <textarea
            rows={2}
            lang="en"
            spellCheck={false}
            value={card.context}
            onChange={(event) => set({ context: event.target.value })}
          />
        </label>
      )}
      <label>
        <span>メモ(任意)</span>
        <textarea
          rows={2}
          value={card.note}
          onChange={(event) => set({ note: event.target.value })}
        />
      </label>
      <div className="actions">
        <button type="submit" className="primary" disabled={!canSubmit}>
          {submitLabel}
        </button>
        {children}
      </div>
    </form>
  );
}
