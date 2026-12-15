import { useEffect, useState } from "react";
import { api, errorMessage } from "../../lib/api";
import type { Card, Tag } from "../../lib/types";

export function ListTab() {
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState("");
  const [cards, setCards] = useState<Card[] | null>(null);
  const [tags, setTags] = useState<Tag[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let stale = false;
    const load = () => {
      Promise.all([api.listCards({ query, tag }), api.listTags()]).then(
        ([cards, tags]) => {
          if (stale) return;
          setCards(cards);
          setTags(tags);
          setError(null);
        },
        (error) => {
          if (!stale) setError(errorMessage(error));
        },
      );
    };
    load();
    // The quiz window and the MCP server may have changed the data in the meantime.
    window.addEventListener("focus", load);
    return () => {
      stale = true;
      window.removeEventListener("focus", load);
    };
  }, [query, tag]);

  return (
    <>
      <div className="filters">
        <input
          type="search"
          aria-label="英語・訳で検索"
          placeholder="英語・訳で検索"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <select
          aria-label="タグで絞り込み"
          value={tag}
          onChange={(event) => setTag(event.target.value)}
        >
          <option value="">すべてのタグ</option>
          {tags.map(({ id, name }) => (
            <option key={id} value={name}>
              {name}
            </option>
          ))}
        </select>
        {cards && <span className="count">{cards.length} 件</span>}
      </div>
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      {cards?.length === 0 ? (
        <p className="empty">
          {query || tag
            ? "条件に合うカードはありません。"
            : "カードがまだありません。「登録」から追加してください。"}
        </p>
      ) : (
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>英語</th>
                <th>訳</th>
                <th>タグ</th>
                <th>次回出題日</th>
                <th>正答率</th>
              </tr>
            </thead>
            <tbody>
              {cards?.map((card) => (
                <tr key={card.id} onClick={() => (location.hash = `#edit/${card.id}`)}>
                  <td>
                    <a href={`#edit/${card.id}`}>{card.english}</a>
                  </td>
                  <td>{card.japanese}</td>
                  <td>{card.tags.join("、")}</td>
                  <td className="nowrap">{card.suspended ? "休止中" : card.due_date}</td>
                  <td className="nowrap">{accuracy(card)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function accuracy({ correct_count, review_count }: Card): string {
  if (review_count === 0) return "–";
  return `${Math.round((correct_count / review_count) * 100)}% (${correct_count}/${review_count})`;
}
