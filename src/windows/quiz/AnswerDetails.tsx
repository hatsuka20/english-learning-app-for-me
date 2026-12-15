import type { Card } from "../../lib/types";

export function AnswerDetails({ card }: { card: Card }) {
  return (
    <section className="answer">
      <p>
        <strong>{card.english}</strong> {card.japanese}
      </p>
      {card.context && <p className="answer-context">{card.context}</p>}
      {card.note && <p>{card.note}</p>}
      {card.tags.length > 0 && (
        <ul className="tags">
          {card.tags.map((tag) => (
            <li key={tag}>{tag}</li>
          ))}
        </ul>
      )}
    </section>
  );
}
