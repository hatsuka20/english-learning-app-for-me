import { useId, useState } from "react";

interface Props {
  tags: string[];
  suggestions: string[];
  onChange: (tags: string[]) => void;
}

export function TagInput({ tags, suggestions, onChange }: Props) {
  const [text, setText] = useState("");
  const inputId = useId();
  const listId = useId();

  function add(value: string) {
    const names = value
      .split(/[,、]/)
      .map((name) => name.trim())
      .filter(Boolean);
    const added = [...new Set(names)].filter((name) => !tags.includes(name));
    if (added.length > 0) onChange([...tags, ...added]);
    setText("");
  }

  return (
    <div className="field">
      <label htmlFor={inputId}>タグ(任意)</label>
      <div className="tag-input">
        {tags.map((tag) => (
          <button
            key={tag}
            type="button"
            className="tag"
            aria-label={`タグ「${tag}」を外す`}
            onClick={() => onChange(tags.filter((other) => other !== tag))}
          >
            {tag} <span aria-hidden="true">×</span>
          </button>
        ))}
        <input
          id={inputId}
          list={listId}
          value={text}
          placeholder="書籍名・ゲーム名など。Enter で追加"
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            // Enter also confirms an IME conversion, which must not add the tag yet.
            if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
            event.preventDefault();
            add(text);
          }}
          onBlur={() => add(text)}
        />
        <datalist id={listId}>
          {suggestions
            .filter((name) => !tags.includes(name))
            .map((name) => (
              <option key={name} value={name} />
            ))}
        </datalist>
      </div>
    </div>
  );
}
