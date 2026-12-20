interface Props {
  sentence: string;
  /** Empty when nothing is picked. */
  target: string;
  onChange: (target: string) => void;
}

interface Word {
  text: string;
  start: number;
  end: number;
}

const BLANK = "_____";

function words(sentence: string): Word[] {
  return [...sentence.matchAll(/[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu)].map((match) => ({
    text: match[0],
    start: match.index,
    end: match.index + match[0].length,
  }));
}

/** Indexes of the first and last picked word, or null. */
function pickedRange(list: Word[], sentence: string, target: string): [number, number] | null {
  const at = target ? sentence.indexOf(target) : -1;
  if (at < 0) return null;
  const inside = list.flatMap((word, index) =>
    word.start >= at && word.end <= at + target.length ? [index] : [],
  );
  return inside.length > 0 ? [inside[0], inside[inside.length - 1]] : null;
}

/** Picks the words that a cloze hides: one word, or a run of words between two clicks. */
export function ClozePicker({ sentence, target, onChange }: Props) {
  const list = words(sentence);
  const range = pickedRange(list, sentence, target);

  function pick(index: number) {
    if (range && index >= range[0] && index <= range[1]) {
      onChange(""); // Clicking a picked word starts over.
      return;
    }
    const [first, last] = range
      ? [Math.min(range[0], index), Math.max(range[1], index)]
      : [index, index];
    onChange(sentence.slice(list[first].start, list[last].end));
  }

  return (
    <fieldset className="cloze-picker">
      <legend>穴埋め対象(任意)</legend>
      <p className="help">
        穴埋め問題で隠す語をクリックします。2 語目をクリックすると、その間をまとめて隠します。
      </p>
      <div className="words" lang="en">
        {list.map((word, index) => (
          <button
            key={`${word.start}`}
            type="button"
            aria-pressed={range !== null && index >= range[0] && index <= range[1]}
            onClick={() => pick(index)}
          >
            {word.text}
          </button>
        ))}
      </div>
      {range && (
        <p className="preview" lang="en">
          {sentence.replace(target, BLANK)}
        </p>
      )}
    </fieldset>
  );
}
