# eitan

Windows 11 常駐の英語学習ツール。仕様と計画は docs/PLAN.md にある。
作業を始める前に、対象フェーズの節と、そこから参照される章を読むこと。

## 構成
- crates/eitan-core : 全ロジック(DB・日程計算・クイズ生成)。tauri と rmcp に依存させない
- crates/eitan-mcp  : MCP サーバ(stdio)
- src-tauri         : Tauri アプリ(トレイ・ウィンドウ・タイマー・コマンド)
- src               : React + TypeScript の画面
- docker            : 開発環境のイメージ。Rust・Node・クロスビルドの道具はすべてここに入れる

## コマンド
ホストに Rust や Node を入れない。cargo と npm は必ず scripts/dev.sh 経由で実行する。

- scripts/dev.sh cargo test --workspace
- scripts/dev.sh bash -c 'cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings'
- scripts/dev.sh bash -c 'npm run typecheck && npm run lint && npm test'
- scripts/dev.sh npm run test:ui   # 画面の操作テスト(Playwright。バックエンドは api.mock.ts)
- scripts/dev.sh npm run dev   # 画面をブラウザで確認(http://localhost:1420)
- scripts/build-win.sh         # Windows 向けクロスビルド(ホストで実行)
- scripts/run-win.sh           # ビルドした exe を Windows 側で起動(ホストで実行)
  どちらも --debug を付けると、学習日を進められる開発用ビルドになる

## 規約
- ロジックは必ず eitan-core に置き、テストを同じ PR に含める
- Tauri コマンドと MCP ツールは core の関数を呼ぶだけの薄い層にする
- 現在時刻と乱数は引数で受け取る。core の中で Utc::now() や thread_rng() を直接呼ばない
- eitan-mcp は stdout に MCP メッセージ以外を書かない。println! 禁止、ログは stderr
- スキーマ変更は migrations/ に連番ファイルを追加する。既存ファイルは書き換えない
- 依存クレートは cargo add で最新安定版を入れる。API は docs.rs と公式リポジトリの
  examples で確認してから書く。特に tauri 2・rmcp・fsrs は版による差が大きい
- テストと起動時の初期化以外で unwrap / expect を使わない
- 画面の文言は日本語。識別子とコードコメントは英語
- `--db` を付けた起動は開発用とみなし、多重起動防止と自動起動の登録をしない(インストール版と同時に動かせるようにするため)
- 画面の動作を変えたら e2e/ の Playwright テストも同じ PR で更新する
- Playwright の版を上げるときは package.json と docker/Dockerfile を同時に変える
- Rust の版を上げるときは rust-toolchain.toml と docker/Dockerfile を同時に変える

## 進め方
- 1 フェーズ = 1 ブランチ(phase-N-<name>)= 1 PR
- PR の説明に、PLAN.md の受け入れ条件をチェックリストで転記する
- Windows 実機でしか確認できない項目は「要実機確認」として列挙し、確認済みと書かない
- クロスビルドの失敗に 30 分以上かけない。CI の windows ビルドに切り替えて報告する
- PLAN.md と食い違う実装が必要になったら、実装前に理由を述べて確認を求める
- PLAN.md の「仮定」と未決事項は、既定値のまま実装して設定で変えられるようにする
