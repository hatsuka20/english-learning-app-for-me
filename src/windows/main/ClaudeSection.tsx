import { useEffect, useState } from "react";
import { api, errorMessage } from "../../lib/api";
import type { ClaudeSetup } from "../../lib/types";

/** How to connect the MCP server to the Claude desktop app. */
export function ClaudeSection() {
  const [setup, setSetup] = useState<ClaudeSetup | null>(null);
  const [notice, setNotice] = useState<{
    text: string;
    isError: boolean;
  } | null>(null);

  useEffect(() => {
    api
      .getClaudeSetup()
      .then(setSetup, (error) => setNotice({ text: errorMessage(error), isError: true }));
  }, []);

  async function copy(snippet: string) {
    try {
      await navigator.clipboard.writeText(snippet);
      setNotice({ text: "コピーしました。", isError: false });
    } catch {
      setNotice({
        text: "コピーできませんでした。枠内を選択してコピーしてください。",
        isError: true,
      });
    }
  }

  async function reveal(index: number) {
    try {
      await api.revealClaudeConfig(index);
    } catch (error) {
      setNotice({ text: errorMessage(error), isError: true });
    }
  }

  const existing = setup?.config_files
    .map((file, index) => ({ ...file, index }))
    .filter((file) => file.exists);
  return (
    <section className="settings claude" aria-labelledby="claude-heading">
      <h2 id="claude-heading">Claude 連携</h2>
      <p>
        Claude デスクトップアプリに単語の意味を尋ねると、そのまま eitan に登録されるようになります。
      </p>
      <p>
        いちばん簡単なのは、GitHub の Releases から <code>eitan.mcpb</code>{" "}
        をダウンロードしてダブルクリックし、Claude
        の画面で「インストール」を押す方法です。設定ファイルを編集せずに済みます。うまくいかないときは、次の手順で設定ファイルに登録します(両方は行わないでください)。
      </p>
      {setup && existing && (
        <ol>
          <li>
            <p>次の設定をコピーします。</p>
            <pre className="snippet">{setup.snippet}</pre>
            <div className="actions">
              <button type="button" onClick={() => void copy(setup.snippet)}>
                コピー
              </button>
              {notice && (
                <span
                  className={notice.isError ? "error" : ""}
                  role={notice.isError ? "alert" : "status"}
                >
                  {notice.text}
                </span>
              )}
            </div>
            {!setup.server_exists && (
              <p className="error">
                {setup.server_path} がまだありません。eitan を起動し直すと置かれます。
              </p>
            )}
          </li>
          <li>
            <p>
              Claude の設定ファイルに貼り付けて保存します。すでに <code>mcpServers</code>{" "}
              がある場合は、その中に <code>"eitan"</code> の項目だけを追加します。
            </p>
            {existing.length > 0 ? (
              <ul className="config-files">
                {existing.map((file) => (
                  <li key={file.index}>
                    <code>{file.path}</code>
                    <button type="button" onClick={() => void reveal(file.index)}>
                      エクスプローラーで開く
                    </button>
                  </li>
                ))}
              </ul>
            ) : (
              <p>
                設定ファイルが見つかりません。Claude
                デスクトップアプリの「設定」→「開発者」→「設定を編集」で作成してから、この画面を開き直してください。
              </p>
            )}
          </li>
          <li>
            <p>
              Claude をタスクトレイのアイコンからも終了し、起動し直します。ツールの一覧に eitan
              が出れば完了です。
            </p>
          </li>
        </ol>
      )}
      {!setup && notice && (
        <p className="notice error" role="alert">
          {notice.text}
        </p>
      )}
    </section>
  );
}
