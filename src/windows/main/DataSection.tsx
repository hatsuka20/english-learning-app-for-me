import { useState } from "react";
import { api, errorMessage } from "../../lib/api";

/** Export, import and the automatic backups. */
export function DataSection() {
  const [notice, setNotice] = useState<{ text: string; isError: boolean } | null>(null);
  const [busy, setBusy] = useState(false);

  async function run(action: () => Promise<string | null>) {
    setBusy(true);
    setNotice(null);
    try {
      const text = await action();
      // Null: the user closed the file dialog.
      if (text !== null) setNotice({ text, isError: false });
    } catch (error) {
      setNotice({ text: errorMessage(error), isError: true });
    } finally {
      setBusy(false);
    }
  }

  const exportData = () =>
    run(async () => {
      const path = await api.exportData();
      return path && `書き出しました: ${path}`;
    });

  const importData = () =>
    run(async () => {
      const summary = await api.importData();
      if (!summary) return null;
      const skipped =
        summary.skipped > 0
          ? `同じ英語のカードがすでにある ${summary.skipped} 枚は、そのままにしました。`
          : "";
      return `${summary.added} 枚を追加しました。${skipped}`;
    });

  return (
    <section aria-labelledby="data-heading">
      <h2 id="data-heading">データ</h2>
      <p className="help">
        カード・タグ・復習の記録を JSON ファイルに書き出し、別の PC
        などで読み込めます。読み込むと、今のカードに追加されます。
      </p>
      <div className="actions">
        <button type="button" disabled={busy} onClick={() => void exportData()}>
          エクスポート
        </button>
        <button type="button" disabled={busy} onClick={() => void importData()}>
          インポート
        </button>
      </div>
      {notice && (
        <p
          className={notice.isError ? "notice error" : "notice"}
          role={notice.isError ? "alert" : "status"}
        >
          {notice.text}
        </p>
      )}
      <p className="help">
        データベースは起動中に 1 日 1 回、<code>%USERPROFILE%\.eitan\backup</code>
        に自動でコピーされ、7 日分残ります。
      </p>
    </section>
  );
}
