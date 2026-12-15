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
