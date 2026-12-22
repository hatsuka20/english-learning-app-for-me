# 英語学習ツール 実装計画書

Dec 15, 2026 @hatsuka

## 1. 概要

本ツール(仮称 `eitan`)は、Windows 11 のタスクトレイに常駐し、登録済みの英単語・英文を忘却曲線に基づく間隔で選択式クイズとして出題する個人用デスクトップアプリである。

- 登録: アプリの登録画面から手入力するか、Claude デスクトップアプリとの会話からローカル MCP サーバ経由で自動登録する。
- 復習: 日単位のスケジュールで期日が来たカードを、画面右下の小さなウィンドウに出題する。回答はマウスクリックだけで完結する。
- 分類: 各カードに情報源タグ(書籍名・ゲーム名など)を付ける。

初期版のスコープ外: 複数PC間の同期、スマホ対応、Claude API によるアプリ内での訳の自動生成、音声読み上げ。

この文書はリポジトリの `docs/PLAN.md` として置き、Claude Code に「docs/PLAN.md のフェーズ N を実装して」と指示して使う。1フェーズ = 1プルリクエストを想定する。

## 2. 確定事項と前提

「仮定」の行は依頼者に未確認の初期値で、変更しても設計全体には影響しない。

| 項目 | 決定 | 由来 |
| --- | --- | --- |
| 動作環境 | Windows 11 (x64) のみ | 仕様 |
| 開発環境 | WSL2 (Ubuntu) + Claude Code、コード管理は GitHub。Rust・Node.js などの道具はすべて Docker コンテナに入れ、ホストには入れない | 仕様 + 回答 |
| 言語 | ロジック・DB・常駐処理・MCP サーバは Rust。画面のみ TypeScript | 仕様 + 回答 |
| 管理単位 | 日単位。分単位の精度は持たない | 仕様 |
| 出題形式 | 英→日の選択、日→英の選択、英文の穴埋めの3種 | 回答 |
| 選択肢数 | 既定 4、設定で 6 に変更可 | 仕様 |
| Claude 連携 | Claude デスクトップアプリ (Windows) + ローカル MCP サーバ (stdio) | 回答 |
| Claude API | 使わない。訳と誤答選択肢の生成は Claude との会話側が担う | 回答 |
| 利用者 | 1人・1台。認証・同期は持たない | 仮定 |
| 1日の区切り | ローカル時刻 04:00(設定可) | 仮定 |
| データ保存先 | `%USERPROFILE%\.eitan\eitan.db`(SQLite 1ファイル) | 仮定 |
| 名称 | `eitan`(リポジトリ名・クレート接頭辞) | 仮定 |

## 3. 技術スタック

Tauri 2 の常駐アプリ、SQLite、FSRS、公式 Rust SDK による MCP サーバで構成する。版数は 2026-12-15 時点の確認値で、実装時は `cargo add` で最新安定版を入れて `Cargo.lock` をコミットする。

| 領域 | 採用 | 選定理由 |
| --- | --- | --- |
| アプリ枠組み | Tauri 2(Rust + WebView2) | トレイは本体の `tray-icon` フィーチャ、自動起動・多重起動防止・ウィンドウ配置は公式プラグインで揃う([System Tray](https://v2.tauri.app/learn/system-tray/#configuration)、[プラグイン一覧](https://v2.tauri.app/plugin/))。WebView なので日本語入力と日本語フォントに追加対応が要らない |
| 画面 | React + TypeScript + Vite | 画面は4つと小さい。`create-tauri-app` の `react-ts` テンプレートから始める |
| DB | SQLite + `rusqlite`(`bundled`) | 1ファイルでサーバ不要。WAL モードでアプリと MCP サーバの2プロセスから同時に開ける |
| 復習アルゴリズム | `fsrs` クレート 7.0.0 | FSRS の Rust 実装。日単位の経過日数を渡して次回間隔を得る API で、仕様の「日単位」と合う([docs.rs](https://docs.rs/crate/fsrs/latest)) |
| MCP サーバ | `rmcp` 3.x、stdio | Model Context Protocol の公式 Rust SDK([docs.rs](https://docs.rs/crate/rmcp)、リポジトリは `modelcontextprotocol/rust-sdk`) |
| Windows API | `windows` クレート | フルスクリーン中の出題抑止に使う |
| 共通 | `serde` / `serde_json` / `chrono` / `thiserror` / `anyhow` | シリアライズ、日付、エラー型 |
| ビルド・配布 | GitHub Actions + `tauri-apps/tauri-action`、NSIS インストーラ | Windows 上でのビルドが公式の本線。WSL からのクロスビルドは手元確認用 |

使う Tauri プラグイン: `autostart`、`single-instance`、`global-shortcut`、`clipboard-manager`、`log`。

採用しなかった代替:

- egui / iced / Slint: 日本語 IME とフォント埋め込みに個別対応が必要になる。
- Tauri + Leptos: 画面も Rust で書けるが、WASM のビルド構成が増える。TypeScript 可との回答により不要。
- `tauri-plugin-sql`: SQL を画面側に書く形になり、MCP サーバとロジックを共有できない。
- SM-2: Anki の公式マニュアルは、同じ保持率に必要な復習回数が FSRS のほうが少ないとしている([Anki FAQ](https://docs.ankiweb.net/faqs/what-spaced-repetition-algorithm#fsrs))。

## 4. アーキテクチャ

全ロジックを1つのライブラリクレートに集め、常駐アプリと MCP サーバの2つの実行ファイルがそれを呼ぶ。2つの実行ファイルは互いに通信せず、同じ SQLite ファイルを共有する。

*Diagram: 常駐アプリと MCP サーバは同じ DB ファイルを共有する (構成図 · 3 つの実行単位と共有 DB)*

Claude デスクトップアプリは stdio で `eitan-mcp.exe` を呼ぶ。2 つの実行ファイルはどちらも `eitan-core` を通して同じ SQLite ファイルを読み書きする。

| 構成要素 | 種別 | 役割 |
| --- | --- | --- |
| `eitan-core` | ライブラリ | DB アクセス、カードとタグの操作、FSRS による日程計算、クイズ生成、設定。Tauri にも rmcp にも依存しない |
| `eitan-app` | 実行ファイル (Tauri) | トレイ、ウィンドウ管理、出題タイマー。Tauri コマンドは core の薄いラッパー |
| `eitan-mcp` | 実行ファイル | stdio の MCP サーバ。Claude デスクトップアプリが子プロセスとして起動する |
| 画面 (`src/`) | React | 表示と入力のみ。DB には直接触れず、すべて Tauri コマンド経由 |

### リポジトリ構成

```text
eitan/
├─ CLAUDE.md
├─ docs/
│  ├─ PLAN.md              # この文書
│  └─ MANUAL_TEST.md       # Windows 実機での確認手順
├─ Cargo.toml              # workspace
├─ crates/
│  ├─ eitan-core/
│  │  ├─ migrations/       # 0001_init.sql, 0002_*.sql ...
│  │  └─ src/              # db, card, tag, srs, queue, quiz, settings, clock
│  └─ eitan-mcp/
│     └─ src/main.rs
├─ src-tauri/              # eitan-app
│  ├─ src/                 # main, commands, tray, scheduler, windows, fullscreen
│  ├─ capabilities/
│  └─ tauri.conf.json
├─ src/                    # React + TypeScript
│  ├─ windows/             # quiz, main(登録・一覧・設定のタブ)
│  └─ lib/api.ts           # Tauri コマンドの型付きラッパー
├─ scripts/                # build-win.sh, run-win.sh
└─ .github/workflows/      # ci.yml(検査・ビルド・リリース)
```

### 設計上の決まり

- DB のパスは core の `default_db_path()` だけが決める。優先順は 起動引数 `--db` > 環境変数 `EITAN_DB_PATH` > 既定値。
- 既定値は `%USERPROFILE%\.eitan\eitan.db`。AppData の外に置き、MSIX 版 Claude デスクトップアプリのファイル仮想化の影響を避ける。
- 接続時に必ず `PRAGMA journal_mode=WAL`、`busy_timeout=5000`、`foreign_keys=ON` を設定する。
- 現在時刻と乱数は core に引数で渡す(`Clock` トレイトと乱数生成器)。テストで日付を進められるようにする。
- アプリは一覧表示・出題のたびに DB を読み直す。MCP サーバからの追加を通知で受け取る仕組みは作らない。

## 5. データモデル

SQLite 1ファイルに7テーブルを置く。カード本体、タグ、誤答選択肢、復習状態、回答ログ、設定である。

```sql
-- crates/eitan-core/migrations/0001_init.sql
CREATE TABLE cards (
  id            INTEGER PRIMARY KEY,
  kind          TEXT NOT NULL CHECK (kind IN ('word','sentence')),
  english       TEXT NOT NULL,
  english_norm  TEXT NOT NULL UNIQUE,   -- trim + 小文字化 + 連続空白の圧縮。重複検出用
  japanese      TEXT NOT NULL,
  context       TEXT,                   -- 単語が出てきた元の英文(任意)
  cloze_target  TEXT,                   -- 穴埋めで空欄にする語句(任意)
  note          TEXT,
  origin        TEXT NOT NULL DEFAULT 'manual' CHECK (origin IN ('manual','mcp')),
  suspended     INTEGER NOT NULL DEFAULT 0,
  created_at    TEXT NOT NULL,          -- UTC, RFC 3339
  updated_at    TEXT NOT NULL
);

CREATE TABLE tags (
  id          INTEGER PRIMARY KEY,
  name        TEXT NOT NULL UNIQUE COLLATE NOCASE,   -- 例: 'Elden Ring', 'ハリー・ポッター 1巻'
  kind        TEXT NOT NULL DEFAULT 'source' CHECK (kind IN ('source','topic')),
  created_at  TEXT NOT NULL
);

CREATE TABLE card_tags (
  card_id  INTEGER NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  tag_id   INTEGER NOT NULL REFERENCES tags(id)  ON DELETE CASCADE,
  PRIMARY KEY (card_id, tag_id)
);

CREATE TABLE distractors (                -- 誤答選択肢。主に Claude が登録時に生成
  id       INTEGER PRIMARY KEY,
  card_id  INTEGER NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  lang     TEXT NOT NULL CHECK (lang IN ('ja','en')),
  text     TEXT NOT NULL
);

CREATE TABLE srs_state (
  card_id           INTEGER PRIMARY KEY REFERENCES cards(id) ON DELETE CASCADE,
  stability         REAL,                 -- 3列とも NULL = まだ一度も回答していない
  difficulty        REAL,
  stability_fast    REAL,
  due_date          TEXT NOT NULL,        -- 学習日 YYYY-MM-DD
  last_review_date  TEXT,                 -- 学習日 YYYY-MM-DD
  reps              INTEGER NOT NULL DEFAULT 0,
  lapses            INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_srs_due ON srs_state (due_date);

CREATE TABLE review_logs (
  id             INTEGER PRIMARY KEY,
  card_id        INTEGER NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  reviewed_at    TEXT NOT NULL,           -- UTC, RFC 3339
  study_date     TEXT NOT NULL,           -- 学習日 YYYY-MM-DD
  quiz_type      TEXT NOT NULL CHECK (quiz_type IN ('en_to_ja','ja_to_en','cloze','self')),
  rating         INTEGER NOT NULL,        -- 1=Again 3=Good 4=Easy
  correct        INTEGER NOT NULL,
  counted        INTEGER NOT NULL,        -- 1 = この回答で srs_state を更新した
  elapsed_ms     INTEGER,
  interval_days  INTEGER                  -- この回答で決まった次回までの日数
);
CREATE INDEX idx_logs_card ON review_logs (card_id, reviewed_at);

CREATE TABLE settings (
  key    TEXT PRIMARY KEY,
  value  TEXT NOT NULL                    -- JSON
);
```

- 学習日: ローカル時刻から「1日の区切り時刻」を引いた日付。04:00 区切りなら 03:59 までは前日扱い。
- `srs_state` の3つの REAL 列は `fsrs::MemoryState` の `stability` / `difficulty` / `stability_fast` に対応する([docs.rs](https://docs.rs/fsrs/latest/fsrs/struct.MemoryState.html))。core 内に自前の `SrsState` 型を定義して相互変換し、クレートの型を DB や画面に直接出さない。
- マイグレーションは `PRAGMA user_version` で管理する。SQL は `include_str!` で埋め込み、DB を開いたプロセスが未適用分をトランザクション内で実行する。既存の SQL ファイルは書き換えず、連番で追加する。
- カード登録時に `srs_state` の行を同時に作る。`due_date` は登録した学習日の翌日とする。
- 同じ `english_norm` のカードは1枚だけ。重複登録は拒否して既存カードを返す。

## 6. 復習スケジューリング

復習間隔は FSRS で計算する。カードごとに記憶の状態を持ち、想起できる確率が目標保持率(既定 90%)まで下がる日を次回の出題日とする。

### モデル

FSRS はカードごとに3つの値を扱う([Anki FAQ](https://docs.ankiweb.net/faqs/what-spaced-repetition-algorithm#fsrs))。

- 想起可能性 R: その時点で思い出せる確率。前回の復習からの経過時間と安定性で決まり、日々下がる。これが忘却曲線にあたる。
- 安定性 S: R が 100% から 90% に下がるまでの日数。
- 難易度 D: 復習しても安定性が伸びにくい度合い。

`fsrs` 7.0.0 は FSRS-7 を実装しており、長期と短期の2つの忘却曲線を合成して R を求める。次回間隔は目標保持率に合う値を反復計算で探す([FSRS-7 の式](https://github.com/open-spaced-repetition/awesome-fsrs/wiki/The-Algorithm#fsrs-7))。この計算はクレートに任せ、自前で式を実装しない。

### 回答から次回出題日までの処理

core に純粋関数 `schedule(prev: Option<SrsState>, rating, elapsed_days, cfg) -> SrsUpdate` を置く。

1. `elapsed_days` = 今日の学習日 − `last_review_date`。未回答カードは 0。
2. `FSRS::default().next_states(prev, desired_retention, elapsed_days)` を呼ぶ。`prev` は未回答なら `None`。
3. 評価に対応する結果(again / good / easy)を選ぶ。
4. 間隔 = `interval.round()` を 1 以上 `max_interval_days` 以下に丸める。
5. `due_date` = 今日の学習日 + 間隔。状態3列、`last_review_date`、`reps`、`lapses` を更新する。
6. `review_logs` に1行追加する。5 と 6 は1トランザクションで行う。

`next_states` の引数と戻り値の正確な型は、実装時に [docs.rs の fsrs](https://docs.rs/crate/fsrs/latest) で確認する。

### 評価の対応

| 回答 | FSRS の評価 |
| --- | --- |
| 不正解、または「わからない」ボタン | Again (1) |
| 正解 | Good (3) |
| 正解後に「簡単」ボタン | Easy (4) |

Hard (2) は使わない。

### 出題キューの規則

- 当日キュー = `due_date` が今日の学習日以前で、`suspended = 0` のカード。`due_date` の古い順、同日内はランダム。
- 1日の上限は `daily_limit`(既定 50 枚)。超えた分は翌日に回る。
- 不正解だったカードは当日キューに残し、10 分以上あけて再出題する。正解すると当日キューから外れる。
- その日の最初の回答だけが `srs_state` を更新する(`counted = 1`)。再出題への回答は `counted = 0` で記録だけ残す。
- 数日間起動しなかった場合も特別な処理はしない。期日超過カードは当日キューに入り、実際の経過日数が `elapsed_days` として渡る。
- 出題形式は、そのカードで作れる形式のうち前回と違うものを選ぶ。記憶の状態は形式ごとに分けず、カードに1つとする。

### 設定値

| キー | 既定値 | 範囲 |
| --- | --- | --- |
| `desired_retention` | 0.90 | 0.80–0.95 |
| `max_interval_days` | 365 | 30–3650 |
| `daily_limit` | 50 | 1–500 |
| `day_start_hour` | 4 | 0–23 |

FSRS のパラメータはクレートの既定値を使う。`review_logs` から個人向けに最適化する機能は初期版では作らない。

## 7. 常駐とポップアップ

アプリは Windows ログイン時にトレイへ常駐し、60 秒ごとに出題条件を調べて、条件を満たすと画面右下にクイズウィンドウを出す。

### 常駐

- 自動起動: `autostart` プラグインでログイン時に起動する([Autostart](https://v2.tauri.app/plugin/autostart))。設定でオフにできる。起動時はウィンドウを出さない。
- 多重起動防止: `single-instance` プラグイン。2回目の起動は既存プロセスのメインウィンドウを前面に出して終了する。
- ウィンドウをすべて閉じてもプロセスは終了しない。終了はトレイメニューの「終了」だけ。
- トレイアイコンの左クリックで「今すぐ復習」を開く。Tauri は既定で左クリックでもメニューを出すため、`show_menu_on_left_click(false)` を指定する([Add a Menu](https://v2.tauri.app/learn/system-tray/#add-a-menu))。
- ツールチップに「今日の残り N 件」を出す。

トレイメニュー(右クリック):

1. 今すぐ復習(残り N 件)
2. 単語を登録
3. カード一覧
4. 設定
5. 1 時間休止 / 休止を解除
6. 終了

### ポップアップを出す条件

次のすべてを満たしたときだけ出す。

1. 当日キューに、いま出題できるカードが 1 枚以上ある。
2. 前回のポップアップを閉じてから `popup_interval_min`(既定 30 分)以上たっている。
3. 休止中でない。
4. 静音時間帯(既定なし、例 23:00–07:00)の外である。
5. フルスクリーンのアプリやゲーム、プレゼンテーションの実行中でない。Win32 の `SHQueryUserNotificationState` が `QUNS_ACCEPTS_NOTIFICATIONS` を返すときだけ出す。
6. クイズウィンドウが開いていない。

「今すぐ復習」は条件 2–5 を無視して開く。

### クイズウィンドウの振る舞い

- 大きさは 420 × 440 px 程度。枠なし、常に最前面、タスクバー非表示。画面右下に置く。位置は Tauri の `work_area()` から計算する(`positioner` プラグインの右下配置はタスクバーに重なるため使わない)。
- 自動で出すときはフォーカスを奪わない。入力中の作業を邪魔しないためである。
- 1 回のポップアップで最大 `session_size`(既定 5)問を続けて出し、終わると自動で閉じる。
- 「あとで」ボタンで閉じる。次のポップアップは `popup_interval_min` 後。
- 5 分間操作がなければ自動で閉じる。未回答の問題は回答扱いにしない。
- タイマーは毎回学習日を計算し直す。日付が変わるか、スリープから復帰すると、次のチェックで当日キューが作り直される。

## 8. 画面仕様

ウィンドウは2つ。クイズウィンドウと、登録・一覧・設定の3タブを持つメインウィンドウである。どちらも必要なときに生成する。

### クイズ

表示と操作:

- 問題文、選択肢ボタン(4 または 6 個、2 列)、「わからない」ボタン、残り問数、「あとで」ボタンを出す。
- 選択肢をクリックすると、正解を緑、選んだ誤答を赤で示し、英語・訳・元の英文・メモ・タグを表示する。
- 正解時は 1.5 秒後に自動で次の問題へ進む。その間だけ「簡単」ボタンを出す。
- 不正解時は自動で進まず、「次へ」のクリックを待つ。答えを読む時間を確保するためである。
- キーボードでも操作できる(1–6 で選択、Enter で次へ)。マウスだけでも全操作が完結すること。

3 つの出題形式:

| 形式 | 問題文 | 正解 | 誤答の候補(優先順) | 使えるカード |
| --- | --- | --- | --- | --- |
| `en_to_ja` | `english`(あれば `context` を小さく添える) | `japanese` | そのカードの `distractors`(ja) → 他カードの `japanese` | すべて |
| `ja_to_en` | `japanese` | `english` | `distractors`(en) → 他カードの `english` | すべて |
| `cloze` | 英文の `cloze_target` を空欄にしたものと `japanese` | `cloze_target` | `distractors`(en) → 他の単語カードの `english` | `cloze_target` があり、`context` または文カードの `english` に含まれるもの |

選択肢生成の規則(core の `quiz::build`):

- 他カードから借りるときは、同じ `kind`、同じタグのカードを優先する。
- 正解と同じ文字列、互いに同じ文字列の誤答は除く。
- 誤答が必要数に足りない形式は、そのカードでは使わない。どの形式も足りなければ、作れる最大数(2 択以上)で出す。
- カードが 1 枚しかなく誤答を作れないときは、「答えを見る → 覚えていた / 忘れていた」の自己申告形式(`self`)で出す。
- 並び順は引数で渡された乱数生成器でシャッフルする。

### 登録

| 項目 | 必須 | 備考 |
| --- | --- | --- |
| 英語 | 必須 | 単語・熟語・文 |
| 訳 | 必須 |  |
| 種別 | 自動 | 英語が 4 語以上なら「文」、それ未満は「単語」を初期選択。手で変更可 |
| タグ | 任意 | 既存タグを候補表示。前回登録時のタグを初期値として残す |
| 元の英文 | 任意 | 単語カードで入力すると、`cloze_target` に英語欄の値を自動設定 |
| 穴埋め対象 | 任意 | 文カードのみ。英文中の語をクリックして指定 |
| メモ | 任意 |  |

- 保存後はタグを残したまま他の欄を空にし、英語欄にフォーカスを戻す。同じ本やゲームから続けて登録できる。
- 重複時は既存カードを表示し、編集へ誘導する。
- グローバルショートカット(既定 Ctrl+Alt+E)で登録タブを開き、クリップボードの文字列を英語欄に入れる。

### 一覧

- 列: 英語、訳、タグ、次回出題日、正答率。
- 英語・訳の部分一致検索と、タグによる絞り込み。
- 行をクリックすると編集。削除と、出題の休止(`suspended`)ができる。

### 設定

選択肢数(4 / 6)、出題形式 3 種それぞれのオン・オフ、ポップアップ間隔、1 回の問題数、1 日の上限、目標保持率、1 日の区切り時刻、静音時間帯、フルスクリーン中の抑止、自動起動、ショートカット、Claude 連携の設定スニペット表示、データのエクスポートとインポート。

### Tauri コマンド

すべて core の関数を呼ぶだけの薄い層とする。

```text
add_card / update_card / delete_card / get_card / list_cards(filter)
list_tags
next_quiz() -> Option<Quiz>            # 当日キューの次の1問。正解の位置も含む
submit_review(card_id, quiz_type, correct, rating, elapsed_ms)
due_summary() -> { remaining_today, total_cards }
get_settings / set_settings
snooze(minutes) / resume
export_data() / import_data()          # ファイルの選択ダイアログは Rust 側で出す
mcp_setup_info() -> { exe_path, config_snippet, config_file_candidates }
```

`submit_review` は 1 問につき 1 回だけ呼ぶ。不正解時は選択の直後、正解時は自動送りまたは「簡単」ボタンの時点で呼ぶ。

見た目は OS のライト / ダーク設定に追従させる。フォントは `system-ui` を使い、追加のフォントファイルを同梱しない。

## 9. Claude 連携

Claude デスクトップアプリにローカル MCP サーバ `eitan-mcp.exe` を登録し、会話の中で Claude が訳と誤答選択肢を作ってカードを直接 DB に書き込む。利用者が訳を調べて入力する手間がなくなる。

### 使い方の想定

- 「"ephemeral" の意味は? Elden Ring に出てきた」→ Claude が説明し、`add_cards` でタグ `Elden Ring` を付けて登録する。
- 英文を貼って「この文のわからないところを教えて」→ 説明後、利用者が尋ねた語句だけを登録する。
- 「いまの会話で調べた単語をまとめて登録して」→ 1 回の `add_cards` で複数枚を登録する。

毎回「登録して」と言わずに済ませるには、Claude 側のプロジェクト指示に次の文を入れる。

```text
英単語・英文の意味を尋ねられたら、説明したあと eitan の add_cards で登録する。
出典(書籍名・ゲーム名など)を私が言った場合だけタグに入れる。言っていなければタグは空にする。
登録したら「登録しました: <英語>」と1行だけ伝える。
```

### ツール

| ツール | 引数 | 動作 |
| --- | --- | --- |
| `add_cards` | `cards[]`: `english`、`japanese`、`kind`、`tags[]`、`context?`、`cloze_target?`、`note?`、`distractors_ja[]`、`distractors_en[]` | カードを追加する。重複は追加せず、既存カードを結果に含めて返す |
| `search_cards` | `query`、`tag?`、`limit?` | 登録済みかどうかを調べる |
| `list_tags` | なし | 既存タグを返す。表記ゆれを防ぐために使う |
| `update_card` | `id` と変更する項目。`tags` などは置き換え、`add_tags`・`add_distractors_ja`・`add_distractors_en` は追加 | 訳の修正、タグや誤答選択肢の追加 |
| `get_stats` | なし | カード総数、今日の残り、直近 7 日の正答率 |

削除ツールは作らない。削除はアプリの一覧画面からだけ行う。

`add_cards` のツール説明文には次の指示を含める。Claude はこの説明文を読んで引数を作るため、誤答選択肢の質はここで決まる。

```text
- japanese: その文脈での意味を簡潔に(目安 30 字以内)。複数の訳語を並べすぎない。
- kind: 単語・熟語は "word"、文は "sentence"。
- tags: 利用者が述べた出典だけを入れる。推測で付けない。既存の表記は list_tags で確認する。
- context: 利用者が示した原文があればそのまま入れる。自作の例文は入れない。
- cloze_target: context(文カードでは english)の中にそのまま現れる語句。穴埋め問題の空欄になる。
- distractors_ja: 正解と紛らわしいが明確に誤りである日本語訳を 5 個。正解の言い換えを含めない。
- distractors_en: 綴りまたは意味が紛らわしい別の英語を 5 個。context の空欄に入れると誤りになるもの。
```

### 実装

- `rmcp` の `server`、`macros`、`transport-io`、`schemars` フィーチャを使う([フィーチャ一覧](https://docs.rs/crate/rmcp))。API は 3.x 系の README と examples に従う。0.x 時代の記事は参考にしない。
- stdout には MCP のメッセージ以外を書かない。ログは stderr に出す。Claude デスクトップアプリが `mcp-server-eitan.log` に記録する([ログの場所](https://modelcontextprotocol.io/docs/develop/connect-local-servers#getting-logs-from-claude-desktop))。
- 各ツールは core の関数を呼ぶだけとする。DB はツール呼び出しごとに開いて閉じる。

### Claude デスクトップアプリへの登録

1. アプリは起動時に、同梱の `eitan-mcp.exe` を `%USERPROFILE%\.eitan\bin\` にコピーする。中身が違うときだけ上書きし、使用中で失敗したら次回起動時に再試行する。同梱には Tauri の `externalBin` を使い、Linux 上のビルドに影響しないよう `src-tauri/tauri.windows.conf.json` に書く。`--db` を付けた開発用の起動ではコピーせず、exe と同じ場所のサーバを `--db` 付きで案内する。
2. 設定画面に、実際のパスを埋めた次の JSON を表示し、コピーボタンを付ける。
3. 利用者が Claude デスクトップアプリの `claude_desktop_config.json` に貼り付け、アプリを完全に終了して再起動する([手順](https://modelcontextprotocol.io/docs/develop/connect-local-servers#installing-the-filesystem-server))。

```json
{
  "mcpServers": {
    "eitan": {
      "command": "C:\\Users\\<ユーザー名>\\.eitan\\bin\\eitan-mcp.exe",
      "args": []
    }
  }
}
```

設定ファイルの場所には注意が要る。公式文書上の場所は `%APPDATA%\Claude\claude_desktop_config.json` だが、MSIX 版では実際に読まれるファイルが `%LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\Claude\` 配下になり、Edit Config ボタンが別のファイルを開くという報告がある([claude-code issue #26073](https://github.com/anthropics/claude-code/issues/26073))。そのため次のようにする。

- 新しいストア版(19.39161 で確認)は `%LOCALAPPDATA%\Claude-Data\claude_pzs8sxrjxfjjc\claude_desktop_config.json` を使う。
- 設定画面でこれらのパスの存在を調べ、存在するものを「エクスプローラーで開く」ボタン付きで表示する。
- アプリが Claude の設定ファイルを自動で書き換えることはしない。
- フェーズ 6 で、設定ファイルを編集せずに済む `.mcpb`(デスクトップ拡張)も用意する。デスクトップ拡張はバイナリ形式の MCP サーバに対応している([Claude ヘルプセンター](https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop))。

Claude デスクトップアプリはツール実行の前に利用者の承認を求める。承認を省略できるかどうかはフェーズ 4 の実機確認で調べる。

## 10. 開発環境とビルド

編集・テスト・Git 操作はすべて WSL2 上の Claude Code で行う。Windows 用インストーラは GitHub Actions の Windows ランナーで作り、WSL からのクロスビルドは手元確認の補助とする。

### 方針

- リポジトリは WSL のファイルシステム(例 `~/src/eitan`)に置く。`/mnt/c` 配下はファイル操作が遅い。
- ロジックは `eitan-core` に集めてあるので、日常の開発ループは WSL 上の `cargo test -p eitan-core` で回る。
- トレイ・ポップアップ・自動起動は Windows 実機でしか確認できない。確認手順は `docs/MANUAL_TEST.md` にまとめる。
- 画面の見た目は、WSL で `npm run dev` を起動してブラウザで確認する。Tauri コマンドは `src/lib/api.mock.ts` で差し替える。

### Windows 用バイナリの作り方

| 方法 | 用途 | 備考 |
| --- | --- | --- |
| GitHub Actions `windows-latest` + `tauri-apps/tauri-action` | 正式なビルド。PR ごとに artifact、`v*` タグで Release | Windows 上のネイティブビルド |
| WSL から `cargo-xwin` でクロスビルド | 手元での素早い確認 | Tauri 公式は検証が少ない「最後の手段」と位置づけている。NSIS インストーラのみ、MSVC ターゲットのみ([Build Windows apps on Linux and macOS](https://v2.tauri.app/distribute/windows-installer/#build-windows-apps-on-linux-and-macos)) |

クロスビルドが 30 分で通らなければ深追いしない。CI の artifact を `gh run download` で取得して実機確認する運用に切り替える。

### 開発コンテナ

Rust、Node.js、Tauri の Linux 依存、クロスビルドの道具(`nsis`、`lld`、`llvm`、`clang`、`cargo-xwin`)は `docker/Dockerfile` のイメージに入れる。WSL 側に必要なのは Docker だけである。以下の章の `cargo` と `npm` のコマンドは、すべて `scripts/dev.sh` を付けてコンテナ内で実行する。

```bash
scripts/dev.sh cargo test --workspace
scripts/build-win.sh   # クロスビルド。内部で scripts/dev.sh を使う
# 出力: target/x86_64-pc-windows-msvc/release/bundle/nsis/
```

イメージに入れる依存は [Tauri Prerequisites の Linux 節](https://v2.tauri.app/start/prerequisites/#linux)、クロスビルドの手順は上記の Tauri 公式ページによる。Node.js は LTS 版を使う。CI は GitHub のランナー上で直接ビルドし、このイメージは使わない。

### 手元での実行

- `scripts/build-win.sh`: 上記のクロスビルドを実行し、`eitan-mcp.exe` も同じターゲットでビルドする。
- `scripts/run-win.sh`: 生成した exe を `/mnt/c/Users/<ユーザー名>/eitan-dev/` にコピーし、WSL から起動する。`--db` 引数で開発用 DB を指定し、本番の DB と分ける。
- Windows 11 には WebView2 が標準で入っているため、ランタイムの追加インストールは不要([WebView2](https://v2.tauri.app/start/prerequisites/#webview2))。

### GitHub と CI

- ブランチ: 1 フェーズ = 1 ブランチ(`phase-N-<名前>`)= 1 プルリクエスト。`main` へは PR 経由でのみ入れる。
- `ci.yml`(push と PR で実行):
  - `ubuntu-latest`: `cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test --workspace`、`npm run typecheck`、`npm run lint`、`npm test`、`npm run test:ui`
  - `windows-latest`: `tauri build` を実行し、インストーラと `eitan-mcp.exe` を artifact に保存
- `ci.yml` は push でだけ、両方のジョブが通ったあとにインストーラと `eitan.mcpb` を GitHub Release に添付する。`main` へのマージでは開発版(タグ `build-<実行番号>`、依頼者の要望で追加)を、`v*` タグではその版を作る。タグと `Cargo.toml` の版が食い違うと失敗する。
- 当初は別の `release.yml` で `tauri-action` を使う予定だった。ビルド手順を二重に持たないよう、フェーズ 6 で `ci.yml` の `release` ジョブにまとめた。
- コード署名はしない。初回実行時に SmartScreen の警告が出ることを許容する。

## 11. 実装フェーズ

7 フェーズに分ける。フェーズ 3 の完了で仕様の最低機能がそろい、フェーズ 4 で Claude からの自動登録が使えるようになる。

| フェーズ | 内容 | 完了時の状態 | 版 |
| --- | --- | --- | --- |
| 0 | 土台とビルド経路の検証 | 空のトレイアプリが Windows 11 で起動する | – |
| 1 | core(DB・日程計算・クイズ生成) | ロジックがテスト付きでそろう | – |
| 2 | 登録・一覧・手動復習の画面 | 手で登録して手で復習できる | – |
| 3 | 常駐とポップアップ | 最低機能が完成 | v0.1.0 |
| 4 | MCP サーバと Claude 連携 | Claude との会話から登録できる | v0.2.0 |
| 5 | 出題形式の追加と操作の簡素化 | 3 形式・6 択・ショートカット登録 | v0.3.0 |
| 6 | 仕上げ | バックアップ、配布、`.mcpb` | v1.0.0 |

### フェーズ 0: 土台とビルド経路の検証

作業:

- `npm create tauri-app@latest` の `react-ts` テンプレートで初期化し、Cargo workspace にする。
- `crates/eitan-core` と `crates/eitan-mcp` の空クレートを作る。
- `CLAUDE.md`、`docs/PLAN.md`、`docs/MANUAL_TEST.md`、`.gitignore`、`README.md` を置く。
- `ci.yml` を作る(ubuntu の検査と windows のビルド)。
- トレイアイコンと「終了」メニューだけを持つアプリにする。
- `scripts/build-win.sh` と `scripts/run-win.sh` を作り、クロスビルドを試す。

受け入れ条件:

- [ ] WSL で `cargo test --workspace` と `cargo clippy --workspace -- -D warnings` が通る
- [ ] GitHub Actions の ubuntu ジョブと windows ジョブがどちらも成功する
- [ ] CI の artifact、またはクロスビルドの exe が Windows 11 で起動し、トレイにアイコンが出る(要実機確認)
- [ ] クロスビルドの成否と、以後の実機確認にどちらの経路を使うかを `README.md` に記録してある

### フェーズ 1: core

作業:

- `db`: 接続、PRAGMA 設定、マイグレーション、`default_db_path()`。
- `card` / `tag`: 追加・更新・削除・検索、重複検出、誤答選択肢の保存。
- `clock`: `Clock` トレイトと学習日の計算。
- `srs`: `schedule()` と `fsrs` クレートのラッパー。
- `queue`: 当日キュー、上限、当日再出題、`submit_review`。
- `quiz`: `en_to_ja` と `self` の生成。
- `settings`: 型付きの読み書きと既定値。

受け入れ条件:

- [ ] 12 章の core のテスト項目がすべて実装され、通る
- [ ] core が `tauri` と `rmcp` に依存していない
- [ ] core の中で現在時刻と乱数を直接取得していない

### フェーズ 2: 登録・一覧・手動復習

作業:

- 8 章の Tauri コマンドを実装する(`snooze`、`export_data`、`import_data`、`mcp_setup_info` は後のフェーズ)。
- メインウィンドウの登録タブ・一覧タブと、最小限の設定タブを作る。
- クイズウィンドウを作り、トレイメニューの「今すぐ復習」から開く。
- 実機確認用に、学習日を N 日進める設定 `debug_day_offset` を用意する(デバッグビルドのみ)。
- `src/lib/api.mock.ts` を作り、ブラウザ単体で画面を確認できるようにする。

受け入れ条件:

- [ ] 単語とタグを登録でき、アプリを再起動しても一覧に残る(要実機確認)
- [ ] 日本語入力(IME)で訳とタグを入力できる(要実機確認)
- [ ] 学習日を 1 日進めるとカードが出題され、正解すると次回出題日が先に延びる
- [ ] 不正解にすると同じ日のうちに再出題される
- [ ] 選択から次の問題まで、マウスクリックだけで進められる

### フェーズ 3: 常駐とポップアップ

作業:

- 7 章の常駐動作(自動起動、多重起動防止、トレイメニュー、ウィンドウを閉じても終了しない)。
- 出題タイマーと 6 つの条件判定。判定ロジックは core に純粋関数として置き、テストする。
- フルスクリーン検知(`windows` クレート、`cfg(windows)` で分岐し、他 OS では常に「出してよい」を返す)。
- クイズウィンドウの右下配置、最前面、フォーカスを奪わない表示、自動クローズ。
- 休止、静音時間帯、設定タブの残りの項目。

受け入れ条件(すべて要実機確認):

- [ ] PC 再起動後、ログインするとトレイに常駐する
- [ ] 期日のカードがあると、設定した間隔で右下にクイズが出る
- [ ] エディタで文字を入力中にポップアップが出ても、入力が途切れない
- [ ] フルスクリーンのゲームまたは動画の再生中は出ず、終了後に出る
- [ ] 「あとで」「1 時間休止」が効く
- [ ] スリープから復帰した翌日に、新しい学習日のカードが出る
- [ ] 2 重に起動してもプロセスが 1 つである

### フェーズ 4: MCP サーバと Claude 連携

作業:

- 9 章の 5 ツールを `eitan-mcp` に実装する。
- `eitan-mcp.exe` をアプリに同梱し、起動時に `%USERPROFILE%\.eitan\bin\` へ配置する。
- 設定タブに Claude 連携の節(スニペット、コピー、設定ファイル候補の表示)を作る。
- クイズ生成でカード固有の誤答選択肢を優先する。

受け入れ条件:

- [ ] 子プロセスとして起動した `eitan-mcp` に対し、初期化、ツール一覧、`add_cards` の呼び出しが成功する統合テストが通る
- [ ] アプリが起動中でも MCP サーバから書き込める(2 接続同時書き込みのテスト)
- [ ] Claude デスクトップアプリのツール一覧に `eitan` が出る(要実機確認)
- [ ] Claude に単語の意味を尋ねて登録させると、アプリの一覧にタグと誤答選択肢付きで出る(要実機確認)
- [ ] MCP サーバが書いた DB とアプリが読む DB が同じファイルである(要実機確認)

### フェーズ 5: 出題形式の追加と操作の簡素化

作業:

- `ja_to_en` と `cloze` の生成、形式のローテーション、形式ごとのオン・オフ設定。
- 6 択表示。
- 登録タブの穴埋め対象指定。
- グローバルショートカットとクリップボード取り込み。
- クイズのキーボード操作。

受け入れ条件:

- [ ] 3 形式それぞれについて、正解が必ず 1 つだけ含まれることをテストで確認している
- [ ] 穴埋めは `cloze_target` を持つカードだけに出る
- [ ] ブラウザで英単語をコピーしてショートカットを押すと、英語欄に入った状態で登録タブが開く(要実機確認)

### フェーズ 6: 仕上げ

作業:

- JSON エクスポートとインポート。起動時に 1 日 1 回、DB を `%USERPROFILE%\.eitan\backup\` にコピーし 7 世代残す。
- タグでのリリースとインストーラの動作確認(`ci.yml` の `release` ジョブ。`scripts/set-version.sh` で版をそろえる)。
- `.mcpb` パッケージの作成。
- `README.md` にインストール手順と Claude 連携の設定手順を書く。

受け入れ条件:

- [ ] タグ `v1.0.0` の push でインストーラが Release に添付される
- [ ] エクスポートしたファイルを空の DB にインポートすると、カード・タグ・復習状態が元と一致する
- [ ] 新しい Windows ユーザーで、README の手順だけでインストールから Claude 連携まで完了する(要実機確認)

## 12. テスト方針

自動テストは core に集中させ、Windows 固有の挙動は手順書に沿った実機確認で補う。

### core の単体テスト(メモリ上の SQLite、固定の時計と乱数シード)

| 対象 | 確認すること |
| --- | --- |
| 学習日 | 04:00 区切りで 03:59 は前日、04:00 は当日になる |
| `schedule` | 未回答 + Good で期日が翌日以降になる。Again の間隔は Good 以下。Easy の間隔は Good 以上。間隔が 1 以上 `max_interval_days` 以下に収まる |
| `schedule` | Good を繰り返すと間隔が単調に伸びる。途中の Again で短くなり `lapses` が増える |
| 当日キュー | 期日前・休止中のカードを含まない。`daily_limit` を超えない。古い期日が先に出る |
| 当日再出題 | 不正解カードが 10 分後に再び出題可能になる。再出題への回答で `srs_state` が変わらない |
| クイズ生成 | 正解が 1 つだけ含まれる。選択肢に重複がない。カード固有の誤答が優先される。不足時の縮退と `self` への切り替え。同じシードで同じ結果になる |
| カード | `english_norm` による重複検出。カード削除でタグ付け・誤答・状態・ログが消える |
| マイグレーション | 空の DB に適用できる。2 回実行しても結果が変わらない |
| 同時アクセス | 同じファイルへの 2 接続からの書き込みが両方成功する(一時ファイルを使う) |
| ポップアップ判定 | 7 章の 6 条件それぞれについて、満たさないときに出さない |

### そのほか

- `eitan-mcp`: 実行ファイルを子プロセスとして起動し、`rmcp` のクライアント機能で初期化・ツール一覧・各ツールの呼び出しを確認する。
- 画面: `tsc --noEmit`、ESLint、Vitest、Playwright。Vitest はクイズ画面の状態遷移(未回答 → 正解 / 不正解 → 次へ)だけを対象にする。Playwright は `e2e/` に置き、登録・一覧・設定・クイズの操作を、ブラウザと `src/lib/api.mock.ts` の組み合わせで確認する。
- 実機確認: 11 章で「要実機確認」とした項目を `docs/MANUAL_TEST.md` に手順として書き、フェーズごとに依頼者が実施する。

## 13. Claude Code 向け指示

リポジトリ直下の `CLAUDE.md` を次の内容で作る。フェーズ 0 で作成し、コマンドが変わったら更新する。

```text
# eitan

Windows 11 常駐の英語学習ツール。仕様と計画は docs/PLAN.md にある。
作業を始める前に、対象フェーズの節と、そこから参照される章を読むこと。

## 構成
- crates/eitan-core : 全ロジック(DB・日程計算・クイズ生成)。tauri と rmcp に依存させない
- crates/eitan-mcp  : MCP サーバ(stdio)
- src-tauri         : Tauri アプリ(トレイ・ウィンドウ・タイマー・コマンド)
- src               : React + TypeScript の画面

## コマンド
- cargo test --workspace
- cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
- npm run typecheck && npm run lint && npm test
- scripts/build-win.sh   # Windows 向けクロスビルド
- scripts/run-win.sh     # ビルドした exe を Windows 側で起動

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

## 進め方
- 1 フェーズ = 1 ブランチ(phase-N-<name>)= 1 PR
- PR の説明に、PLAN.md の受け入れ条件をチェックリストで転記する
- Windows 実機でしか確認できない項目は「要実機確認」として列挙し、確認済みと書かない
- クロスビルドの失敗に 30 分以上かけない。CI の windows ビルドに切り替えて報告する
- PLAN.md と食い違う実装が必要になったら、実装前に理由を述べて確認を求める
- PLAN.md の「仮定」と未決事項は、既定値のまま実装して設定で変えられるようにする
```

Claude Code への最初の指示例:

```text
docs/PLAN.md を読み、フェーズ 0 を実装してください。
完了したら受け入れ条件ごとに結果を報告し、私が Windows 実機で確認すべき項目を手順付きで列挙してください。
```

## 14. リスクと未決事項

最大のリスクは、WSL で開発しながら Windows 固有の挙動を確認する経路である。フェーズ 0 で先に検証する。

| リスク | 対処 |
| --- | --- |
| WSL からの Windows クロスビルドが通らない、または不安定 | CI の Windows ビルドを正とする。フェーズ 0 で両経路を試し、使う経路を決める |
| MSIX 版 Claude デスクトップアプリで設定ファイルの場所が文書と違う | 設定画面で実在するファイルを案内する。フェーズ 6 で `.mcpb` を用意する |
| MCP サーバとアプリが別の DB ファイルを見る | DB と exe を AppData の外(`%USERPROFILE%\.eitan\`)に置く。フェーズ 4 の受け入れ条件で確認する |
| フォーカスを奪わないウィンドウ表示が Tauri で期待どおり動かない | フェーズ 3 で検証する。不可なら Windows のトースト通知を出し、クリックでクイズを開く方式に切り替える |
| `fsrs` と `rmcp` は更新が速く、API が変わりやすい | `Cargo.lock` で固定する。core 内のラッパー越しにだけ使う |
| 選択式は当て推量で正解できる | 「わからない」ボタン、6 択設定、Claude が作る紛らわしい誤答で緩和する |
| カードが少ないうちは誤答候補が足りない | 8 章の縮退規則(選択肢数を減らす、自己申告形式)で出題を止めない |
| コード署名がなく SmartScreen の警告が出る | 個人利用のため許容する |
| DB ファイルの破損・誤削除 | フェーズ 6 で日次バックアップとエクスポートを入れる |

### 未決事項

どれも既定値のまま実装を進められる。変えたいものだけ指示すればよい。

- [ ] 名称を `eitan` とするか
- [ ] 既定値: 1 日の区切り 04:00、ポップアップ間隔 30 分、1 回 5 問、1 日の上限 50 枚、目標保持率 90%
- [ ] Claude に調べた語を毎回自動で登録させるか、「登録して」と言ったときだけにするか
- [ ] 手入力での登録時に、誤答選択肢を自分で入力する欄が要るか(現状はなし。他カードから借りる)
- [ ] 新規カードの初回出題を登録の翌日とするか、当日にも 1 回出すか

## 15. 参考リンク

2026-12-15 に参照した。issue #26073 は 2026 年 9 月時点の内容を見ており、その後修正されている可能性がある。

| 対象 | ページ |
| --- | --- |
| Tauri: Windows 向けクロスビルド | [Windows Installer – Build Windows apps on Linux and macOS](https://v2.tauri.app/distribute/windows-installer/#build-windows-apps-on-linux-and-macos) |
| Tauri: 開発環境の依存 | [Prerequisites – Linux](https://v2.tauri.app/start/prerequisites/#linux) |
| Tauri: トレイ | [System Tray](https://v2.tauri.app/learn/system-tray/) |
| Tauri: プラグイン | [Features & Recipes](https://v2.tauri.app/plugin/)、[Autostart](https://v2.tauri.app/plugin/autostart) |
| FSRS: Rust 実装 | [fsrs クレート](https://docs.rs/crate/fsrs/latest)、[MemoryState](https://docs.rs/fsrs/latest/fsrs/struct.MemoryState.html) |
| FSRS: アルゴリズムの式 | [The Algorithm – FSRS-7](https://github.com/open-spaced-repetition/awesome-fsrs/wiki/The-Algorithm#fsrs-7) |
| FSRS: 概要と SM-2 との比較 | [Anki FAQ – FSRS](https://docs.ankiweb.net/faqs/what-spaced-repetition-algorithm#fsrs) |
| MCP: Rust SDK | [rmcp クレート](https://docs.rs/crate/rmcp) |
| MCP: Claude デスクトップアプリへのローカルサーバ登録 | [Connect to local MCP servers](https://modelcontextprotocol.io/docs/develop/connect-local-servers#installing-the-filesystem-server) |
| MCP: デスクトップ拡張 (`.mcpb`) | [Getting Started with Local MCP Servers on Claude Desktop](https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop) |
| MSIX 版の設定ファイルパスの問題 | [anthropics/claude-code issue #26073](https://github.com/anthropics/claude-code/issues/26073) |
| cargo-xwin | [cargo-xwin クレート](https://docs.rs/crate/cargo-xwin/latest) |
