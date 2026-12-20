use std::path::PathBuf;

use chrono::{DateTime, FixedOffset, Local, TimeDelta};
use eitan_core::{
    Connection,
    card::{self, AddOutcome, Card, CardFilter, CardKind, CardUpdate, NewCard, Origin},
    clock::Clock,
    db, settings, stats, tag,
};
use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Json, wrapper::Parameters},
    model::{Implementation, ServerCapabilities, ServerConfig},
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};

const DEFAULT_SEARCH_LIMIT: u32 = 20;
const MAX_SEARCH_LIMIT: u32 = 100;

#[derive(Clone)]
pub struct Eitan {
    db_path: PathBuf,
    tool_router: ToolRouter<Self>,
}

type ToolResult<T> = Result<Json<T>, String>;

#[tool_router]
impl Eitan {
    pub fn new(db_path: PathBuf) -> Self {
        Self {
            db_path,
            tool_router: Self::tool_router(),
        }
    }

    /// Opens the database for one call and runs `f` off the async runtime. The app may hold the
    /// database at the same time; SQLite waits for its write to finish.
    async fn with_db<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Connection, &dyn Clock) -> eitan_core::Result<T> + Send + 'static,
    ) -> Result<T, String> {
        let path = self.db_path.clone();
        let result = tokio::task::spawn_blocking(move || {
            let mut conn = db::open(&path)?;
            let clock = SystemClock::new(&conn)?;
            f(&mut conn, &clock)
        })
        .await;
        match result {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(error)) => Err(error.to_string()),
            Err(error) => {
                eprintln!("eitan-mcp: a tool panicked: {error}");
                Err("internal error".into())
            }
        }
    }

    #[tool(
        description = "英単語・英文を eitan の復習カードとして登録する。英語が既存のカードと同じ(大文字小文字と空白の違いは無視)なら追加せず、既存のカードを返す。\n\
- japanese: その文脈での意味を簡潔に(目安 30 字以内)。複数の訳語を並べすぎない。\n\
- kind: 単語・熟語は \"word\"、文は \"sentence\"。\n\
- tags: 利用者が述べた出典だけを入れる。推測で付けない。既存の表記は list_tags で確認する。\n\
- context: 利用者が示した原文があればそのまま入れる。自作の例文は入れない。\n\
- cloze_target: context(文カードでは english)の中にそのまま現れる語句。穴埋め問題の空欄になる。\n\
- distractors_ja: 正解と紛らわしいが明確に誤りである日本語訳を 5 個。正解の言い換えを含めない。\n\
- distractors_en: 綴りまたは意味が紛らわしい別の英語を 5 個。context の空欄に入れると誤りになるもの。",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true
        )
    )]
    async fn add_cards(
        &self,
        Parameters(params): Parameters<AddCardsParams>,
    ) -> ToolResult<AddCardsResult> {
        let results = self
            .with_db(move |conn, clock| {
                Ok(params
                    .cards
                    .into_iter()
                    .map(|new| {
                        let english = new.english.clone();
                        match card::add(conn, clock, &new.into()) {
                            Ok(AddOutcome::Added(card)) => AddResult::card(AddStatus::Added, card),
                            Ok(AddOutcome::Duplicate(card)) => {
                                AddResult::card(AddStatus::Duplicate, card)
                            }
                            Err(error) => AddResult {
                                status: AddStatus::Error,
                                english,
                                card: None,
                                error: Some(error.to_string()),
                            },
                        }
                    })
                    .collect())
            })
            .await?;
        Ok(Json(AddCardsResult { results }))
    }

    #[tool(
        description = "登録済みのカードを英語または日本語の部分一致で探す。登録の前に、すでにあるかを確かめるのに使う。新しい順に返す。",
        annotations(read_only_hint = true)
    )]
    async fn search_cards(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> ToolResult<CardsResult> {
        let filter = CardFilter {
            query: Some(params.query),
            tag: params.tag,
            limit: Some(
                params
                    .limit
                    .unwrap_or(DEFAULT_SEARCH_LIMIT)
                    .clamp(1, MAX_SEARCH_LIMIT),
            ),
        };
        let cards = self
            .with_db(move |conn, _| card::list(conn, &filter))
            .await?;
        Ok(Json(CardsResult {
            cards: cards.into_iter().map(CardView::from).collect(),
        }))
    }

    #[tool(
        description = "登録済みのタグ(出典)の一覧を返す。表記ゆれを防ぐため、タグを付ける前に確認する。",
        annotations(read_only_hint = true)
    )]
    async fn list_tags(&self) -> ToolResult<TagsResult> {
        let tags = self.with_db(|conn, _| tag::list(conn)).await?;
        Ok(Json(TagsResult {
            tags: tags.into_iter().map(|tag| tag.name).collect(),
        }))
    }

    #[tool(
        description = "カードを修正する。指定した項目だけが変わる。tags と distractors_ja / distractors_en は一覧を置き換え、add_ で始まる項目は今の一覧に追加する。optional な文字列に空文字を渡すと消える。カードの削除はできない。",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true
        )
    )]
    async fn update_card(
        &self,
        Parameters(params): Parameters<UpdateParams>,
    ) -> ToolResult<CardResult> {
        let id = params.id;
        let update = params.into();
        let card = self
            .with_db(move |conn, clock| card::update(conn, clock, id, &update))
            .await?;
        Ok(Json(CardResult { card: card.into() }))
    }

    #[tool(
        description = "カードの総数、今日の復習の残り、直近 7 日の回答数と正答率(0〜1)を返す。",
        annotations(read_only_hint = true)
    )]
    async fn get_stats(&self) -> ToolResult<StatsResult> {
        let stats = self.with_db(|conn, clock| stats::get(conn, clock)).await?;
        Ok(Json(StatsResult {
            total_cards: stats.total_cards,
            remaining_today: stats.remaining_today,
            reviews_last_7_days: stats.reviews_last_7_days,
            accuracy_last_7_days: stats.accuracy_last_7_days,
        }))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Eitan {
    fn get_info(&self) -> ServerConfig {
        let mut info = Implementation::from_build_env();
        "eitan".clone_into(&mut info.name);
        env!("CARGO_PKG_VERSION").clone_into(&mut info.version);
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(info)
            .with_instructions(
                "利用者の英語学習アプリ eitan のカードを登録・検索する。英単語や英文の意味を説明したら、add_cards で登録する。",
            )
    }
}

struct SystemClock {
    offset: TimeDelta,
}

impl SystemClock {
    /// Debug builds follow the app's "move the study day" setting, so that both agree.
    fn new(conn: &Connection) -> eitan_core::Result<Self> {
        let days = if cfg!(debug_assertions) {
            settings::load(conn)?.debug_day_offset
        } else {
            0
        };
        Ok(Self {
            offset: TimeDelta::days(days.into()),
        })
    }
}

impl Clock for SystemClock {
    fn now(&self) -> DateTime<FixedOffset> {
        Local::now().fixed_offset() + self.offset
    }
}

#[derive(Debug, Default, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Kind {
    /// A word or a phrase.
    #[default]
    Word,
    Sentence,
}

impl From<Kind> for CardKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Word => Self::Word,
            Kind::Sentence => Self::Sentence,
        }
    }
}

impl From<CardKind> for Kind {
    fn from(kind: CardKind) -> Self {
        match kind {
            CardKind::Word => Self::Word,
            CardKind::Sentence => Self::Sentence,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
struct AddCardsParams {
    /// One or more cards. Add every word of a conversation in one call.
    cards: Vec<NewCardParams>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct NewCardParams {
    english: String,
    japanese: String,
    #[serde(default)]
    kind: Kind,
    /// Sources the user named, such as a book or a game.
    #[serde(default)]
    tags: Vec<String>,
    context: Option<String>,
    cloze_target: Option<String>,
    note: Option<String>,
    #[serde(default)]
    distractors_ja: Vec<String>,
    #[serde(default)]
    distractors_en: Vec<String>,
}

impl From<NewCardParams> for NewCard {
    fn from(params: NewCardParams) -> Self {
        Self {
            kind: params.kind.into(),
            english: params.english,
            japanese: params.japanese,
            context: params.context,
            cloze_target: params.cloze_target,
            note: params.note,
            origin: Origin::Mcp,
            tags: params.tags,
            distractors_ja: params.distractors_ja,
            distractors_en: params.distractors_en,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SearchParams {
    /// Part of the English or the Japanese. Empty matches every card.
    query: String,
    /// Only cards with this tag.
    tag: Option<String>,
    /// At most this many cards, 20 if omitted, 100 at most.
    limit: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct UpdateParams {
    id: i64,
    kind: Option<Kind>,
    english: Option<String>,
    japanese: Option<String>,
    context: Option<String>,
    cloze_target: Option<String>,
    note: Option<String>,
    /// Replaces all tags.
    tags: Option<Vec<String>>,
    /// Replaces all Japanese distractors.
    distractors_ja: Option<Vec<String>>,
    /// Replaces all English distractors.
    distractors_en: Option<Vec<String>>,
    #[serde(default)]
    add_tags: Vec<String>,
    #[serde(default)]
    add_distractors_ja: Vec<String>,
    #[serde(default)]
    add_distractors_en: Vec<String>,
}

impl From<UpdateParams> for CardUpdate {
    fn from(params: UpdateParams) -> Self {
        Self {
            kind: params.kind.map(CardKind::from),
            english: params.english,
            japanese: params.japanese,
            context: params.context,
            cloze_target: params.cloze_target,
            note: params.note,
            suspended: None,
            tags: params.tags,
            distractors_ja: params.distractors_ja,
            distractors_en: params.distractors_en,
            add_tags: params.add_tags,
            add_distractors_ja: params.add_distractors_ja,
            add_distractors_en: params.add_distractors_en,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
struct CardView {
    id: i64,
    kind: Kind,
    english: String,
    japanese: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    context: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cloze_target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    tags: Vec<String>,
    distractors_ja: Vec<String>,
    distractors_en: Vec<String>,
    /// The study day of the next review, YYYY-MM-DD.
    due_date: String,
}

impl From<Card> for CardView {
    fn from(card: Card) -> Self {
        Self {
            id: card.id,
            kind: card.kind.into(),
            english: card.english,
            japanese: card.japanese,
            context: card.context,
            cloze_target: card.cloze_target,
            note: card.note,
            tags: card.tags,
            distractors_ja: card.distractors_ja,
            distractors_en: card.distractors_en,
            due_date: card.due_date.to_string(),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum AddStatus {
    Added,
    /// Not added: `card` is the card that already exists.
    Duplicate,
    Error,
}

#[derive(Debug, Serialize, JsonSchema)]
struct AddResult {
    status: AddStatus,
    english: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    card: Option<CardView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl AddResult {
    fn card(status: AddStatus, card: Card) -> Self {
        Self {
            status,
            english: card.english.clone(),
            card: Some(card.into()),
            error: None,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
struct AddCardsResult {
    /// In the order of the given cards.
    results: Vec<AddResult>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct CardsResult {
    cards: Vec<CardView>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct CardResult {
    card: CardView,
}

#[derive(Debug, Serialize, JsonSchema)]
struct TagsResult {
    tags: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct StatsResult {
    total_cards: u32,
    remaining_today: u32,
    reviews_last_7_days: u32,
    /// From 0 to 1, or null without any review.
    accuracy_last_7_days: Option<f64>,
}
