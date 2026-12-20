import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { api } from "../../lib/api";
import type { CardKind, NewCard } from "../../lib/types";
import { ClozePicker } from "./ClozePicker";
import { TagInput } from "./TagInput";

interface Props {
  initial: NewCard;
  /** Suggest the kind from the English text until the user picks one. */
  suggestKind?: boolean;
  submitLabel: string;
  onSubmit: (card: NewCard) => Promise<void>;
  /** Shows the wrong choices of the card for editing. */
  showDistractors?: boolean;
  /** More buttons next to the submit button. */
  children?: ReactNode;
}

function suggestedKind(english: string): CardKind {
  return english.trim().split(/\s+/).length >= 4 ? "sentence" : "word";
}

const lines = (text: string) =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");

export function CardForm({
  initial,
  suggestKind = false,
  submitLabel,
  onSubmit,
  showDistractors = false,
  children,
}: Props) {
  const [card, setCard] = useState(initial);
  const [kindIsSuggested, setKindIsSuggested] = useState(suggestKind);
  const [saving, setSaving] = useState(false);
  const [knownTags, setKnownTags] = useState<string[]>([]);
  const [distractorsJa, setDistractorsJa] = useState((initial.distractors_ja ?? []).join("\n"));
  const [distractorsEn, setDistractorsEn] = useState((initial.distractors_en ?? []).join("\n"));
  const englishRef = useRef<HTMLTextAreaElement>(null);
  const japaneseRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    // With the English given (by the shortcut), the translation is what is left to type.
    (initial.english ? japaneseRef : englishRef).current?.focus();
    // Suggestions are optional, so a failure here is not worth interrupting the user.
    api.listTags().then((tags) => setKnownTags(tags.map((tag) => tag.name)), console.error);
    // Only on the first render: later changes to `initial` must not move the focus.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const set = (change: Partial<NewCard>) => setCard((current) => ({ ...current, ...change }));
  const kind = kindIsSuggested ? suggestedKind(card.english) : card.kind;
  const canSubmit = card.english.trim() !== "" && card.japanese.trim() !== "" && !saving;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!canSubmit) return;
    setSaving(true);
    try {
      await onSubmit({
        ...card,
        kind,
        // Word cards get their cloze target from the context, in eitan-core.
        cloze_target: kind === "sentence" ? (card.cloze_target ?? "") : undefined,
        ...(showDistractors && {
          distractors_ja: lines(distractorsJa),
          distractors_en: lines(distractorsEn),
        }),
      });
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
          ref={japaneseRef}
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
      {kind === "sentence" && card.english.trim() !== "" && (
        <ClozePicker
          sentence={card.english}
          target={card.cloze_target ?? ""}
          onChange={(cloze_target) => set({ cloze_target })}
        />
      )}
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
      {showDistractors && (
        <>
          <label>
            <span>誤答選択肢(日本語、1 行に 1 つ)</span>
            <textarea
              rows={4}
              value={distractorsJa}
              onChange={(event) => setDistractorsJa(event.target.value)}
            />
          </label>
          <label>
            <span>誤答選択肢(英語、1 行に 1 つ)</span>
            <textarea
              rows={4}
              lang="en"
              spellCheck={false}
              value={distractorsEn}
              onChange={(event) => setDistractorsEn(event.target.value)}
            />
          </label>
          <p className="help">
            クイズで正解と一緒に並ぶ、紛らわしい間違いです。足りない分はほかのカードから借ります。
          </p>
        </>
      )}
      <div className="actions">
        <button type="submit" className="primary" disabled={!canSubmit}>
          {submitLabel}
        </button>
        {children}
      </div>
    </form>
  );
}
