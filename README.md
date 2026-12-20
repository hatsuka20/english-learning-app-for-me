# eitan

Windows 11 のタスクトレイに常駐し、登録した英単語・英文を忘却曲線に基づく間隔で出題する個人用アプリ。
仕様と計画は [docs/PLAN.md](docs/PLAN.md) を参照。現在はフェーズ 5 まで。カードの登録・一覧・編集ができ、期日のカードがあると画面右下にクイズ(英→日・日→英・穴埋め)が出る。Claude デスクトップアプリとの会話からも登録できる。

## 使い始める

1. `scripts/build-win.sh` で作ったインストーラ(`target/x86_64-pc-windows-msvc/release/bundle/nsis/`)か、[GitHub の Releases](https://github.com/hatsuka20/english-learning-app-for-me/releases/latest) にあるインストーラ(`eitan_<版>_x64-setup.exe`)を実行する。Release は main にマージするたびに CI が作る。署名していないため SmartScreen の警告が出ることがある。
2. 起動するとメインウィンドウが開き、タスクトレイに常駐する。次回からは Windows の起動時に自動で立ち上がり、そのときはトレイにだけ常駐する(設定でオフにできる)。
3. トレイアイコンを右クリックし、「単語を登録」から追加する。英文をコピーして Ctrl+Alt+E を押すと、その英文を入れた登録画面が開く(キーは設定で変えられる)。登録した翌日から出題される。
   クイズは 1〜6 のキーで答え、Enter で次へ進み、Esc で閉じる。

4. Claude デスクトップアプリから登録するには、「設定」タブの「Claude 連携」の手順に従う。登録した eitan は、この PC の Claude デスクトップアプリの普通のチャットで使える。プロジェクト内の会話やブラウザ版の claude.ai からは使えなかった。

データは `%USERPROFILE%\.eitan\eitan.db`、ログは `%LOCALAPPDATA%\io.github.hatsuka20.eitan\logs` にある。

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

どちらもコード署名をしないため、インストーラの初回実行時に SmartScreen の警告が出ることがある。
