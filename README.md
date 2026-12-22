# eitan

Windows 11 のタスクトレイに常駐し、登録した英単語・英文を忘却曲線に基づく間隔で出題する個人用アプリ。
仕様と計画は [docs/PLAN.md](docs/PLAN.md) を参照。

- 期日のカードがあると、画面右下に小さなクイズ(英→日・日→英・穴埋め)が出る
- 英文をコピーしてショートカットを押すだけで登録画面が開く
- Claude デスクトップアプリに単語の意味を尋ねると、訳と紛らわしい選択肢付きでそのまま登録される

## インストール

1. [Releases の最新版](https://github.com/hatsuka20/english-learning-app-for-me/releases/latest) から `eitan_<版>_x64-setup.exe` をダウンロードして実行する。
   署名していないため「Windows によって PC が保護されました」と出ることがある。そのときは「詳細情報」→「実行」を押す。
2. インストールが終わると eitan が起動し、メインウィンドウが開く。タスクバー右端のトレイ(見えなければ「^」の中)に eitan のアイコンが出る。
3. 次回からは Windows にサインインすると自動で起動し、トレイにだけ常駐する。自動起動は「設定」タブでオフにできる。

## 使い方

- **登録**: 英文や英単語をコピーして Ctrl+Alt+E を押すと、英語欄に入った状態で登録画面が開く。訳を入れて「登録」を押す。トレイアイコンの右クリック →「単語を登録」からも開ける。登録した翌日から出題される。
- **復習**: 期日のカードがあると、30 分おきに画面右下へクイズが出る。1〜6 のキーかクリックで答え、Enter で次へ進み、Esc で閉じる。トレイアイコンの左クリックでいつでも始められる。
- **一覧**: 「一覧」タブで検索・編集・削除・出題の休止ができる。
- **設定**: 出題の間隔・問題数・選択肢の数(4 / 6)・出題形式・静かにする時間帯・ショートカットなどを変えられる。

## Claude 連携

Claude デスクトップアプリ([ダウンロード](https://claude.ai/download))との会話から、eitan にカードを登録できる。次のどちらか一方で設定する。

### A. 拡張機能で入れる(簡単)

1. eitan をインストールし、一度起動しておく。
2. [Releases の最新版](https://github.com/hatsuka20/english-learning-app-for-me/releases/latest) から `eitan.mcpb` をダウンロードする。
3. Claude デスクトップアプリを開いたまま `eitan.mcpb` をダブルクリックする(または Claude の「設定」→「拡張機能」にドラッグする)。表示される画面で「インストール」を押す。

### B. 設定ファイルに書く

1. eitan の「設定」タブ →「Claude 連携」の手順に従い、表示された設定をコピーして Claude の設定ファイルに貼り付ける。設定ファイルの場所も同じ画面に出る。
2. Claude をタスクトレイのアイコンからも終了し、起動し直す。

### 使ってみる

Claude の普通のチャットで「"ephemeral" の意味は? Elden Ring に出てきた」のように尋ねると、Claude が説明して eitan に登録する。初回はツールの使用を許可するか聞かれる。

- 使えるのは、この PC の Claude デスクトップアプリの普通のチャットだけ。Claude のプロジェクト内の会話や、ブラウザ版の claude.ai からは使えなかった。
- ツールの一覧に eitan が出ないときは、Claude を完全に終了して起動し直す。

## データ

- カードと復習の記録は `%USERPROFILE%\.eitan\eitan.db` にある。起動中は 1 日 1 回 `%USERPROFILE%\.eitan\backup\` にコピーされ、7 日分残る。
- 「設定」タブの「データ」から JSON ファイルにエクスポート・インポートできる。インポートは今のカードへの追加で、同じ英語のカードは飛ばす。
- ログは `%LOCALAPPDATA%\io.github.hatsuka20.eitan\logs` にある。
- アンインストールしても `%USERPROFILE%\.eitan` は消えない。不要なら手で消す。

## 開発環境

必要なのは WSL2 と Docker だけ。Rust、Node.js、Tauri の依存、クロスビルドの道具は `docker/Dockerfile` のイメージに入っている。
`scripts/dev.sh` に渡したコマンドがコンテナ内で動く。イメージは初回と `docker/` を変えたときに自動で作られる(数分かかり、その間は進み具合が表示される)。

```bash
scripts/dev.sh npm ci
scripts/dev.sh cargo test --workspace
scripts/dev.sh npm run test:ui  # 画面の操作テスト(Playwright)
scripts/dev.sh                # コンテナ内のシェルを開く
scripts/dev.sh npm run dev    # 画面を http://localhost:1420 で確認
```

cargo、npm、Windows SDK のキャッシュは Docker ボリューム `eitan-cache` に置く。`target/` と `node_modules/` はリポジトリ直下にできる(Git 管理外)。
環境を消すには `docker volume rm eitan-cache && docker image rm eitan-dev` を実行する。

## Windows 用ビルド

```bash
scripts/build-win.sh   # exe と NSIS インストーラをクロスビルド
scripts/run-win.sh     # %USERPROFILE%\eitan-dev にコピーして起動

# 開発用: 学習日を進める設定が付き、起動時にメインウィンドウが開く
scripts/build-win.sh --debug && scripts/run-win.sh --debug
```

### ビルド経路の検証結果(2026-12-16)

| 経路 | 結果 | 用途 |
| --- | --- | --- |
| コンテナから `cargo-xwin` でクロスビルド | 成功。約 2 分。生成した exe が Windows 11 で起動し、トレイの表示と「終了」を確認した | 以後の実機確認 |
| GitHub Actions `windows-latest` | 成功。約 4 分 | 正式なビルドと配布 |

クロスビルドが通らなくなったら、CI の artifact `eitan-windows-x64` を使う。

## リリース

CI が、main へのマージごとに開発版(タグ `build-<番号>`)を、版のタグごとにその版を GitHub Release に載せる。どちらもインストーラと `eitan.mcpb` が付く。

```bash
scripts/set-version.sh 1.0.0   # Cargo.toml・package.json・拡張機能の manifest の版をそろえる
# 変更を PR にしてマージしたあと、main で
git tag v1.0.0 && git push origin v1.0.0
```

タグと版が食い違うと、CI がリリースせずに失敗する。

どちらもコード署名をしないため、インストーラの初回実行時に SmartScreen の警告が出ることがある。
