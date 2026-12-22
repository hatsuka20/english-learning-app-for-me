//! Runs the built server as a child process, the way the Claude desktop app does.
#![allow(clippy::unwrap_used)]

use std::{path::Path, time::Duration};

use eitan_core::{
    Connection,
    card::{self, CardFilter, Origin},
    db,
};
use rmcp::{
    RoleClient, ServiceExt,
    model::{CallToolRequestParams, CallToolResult},
    service::RunningService,
    transport::TokioChildProcess,
};
use serde_json::{Value, json};
use tokio::process::Command;

type Client = RunningService<RoleClient, ()>;

async fn start(db: &Path) -> Client {
    let mut command = Command::new(env!("CARGO_BIN_EXE_eitan-mcp"));
    command.arg("--db").arg(db);
    ().serve(TokioChildProcess::new(command).unwrap())
        .await
        .unwrap()
}

async fn call(client: &Client, tool: &'static str, arguments: Value) -> CallToolResult {
    let Value::Object(arguments) = arguments else {
        panic!("arguments must be an object");
    };
    client
        .call_tool(CallToolRequestParams::new(tool).with_arguments(arguments))
        .await
        .unwrap()
}

/// The structured result of a call that must succeed.
async fn ok(client: &Client, tool: &'static str, arguments: Value) -> Value {
    let result = call(client, tool, arguments).await;
    assert_ne!(result.is_error, Some(true), "{tool} failed: {result:?}");
    result.structured_content.unwrap()
}

fn ephemeral() -> Value {
    json!({
        "english": "ephemeral",
        "japanese": "はかない",
        "kind": "word",
        "tags": ["Elden Ring"],
        "context": "Fame is ephemeral.",
        "distractors_ja": ["永遠の", "巨大な"],
        "distractors_en": ["eternal"],
    })
}

fn cards_in(conn: &Connection) -> Vec<card::Card> {
    card::list(conn, &CardFilter::default()).unwrap()
}

#[tokio::test]
async fn lists_the_five_tools() {
    let dir = tempfile::tempdir().unwrap();
    let client = start(&dir.path().join("eitan.db")).await;
    let info = client.peer_info().unwrap();
    assert_eq!(info.server_info.as_ref().unwrap().name, "eitan");

    let mut names: Vec<String> = client
        .list_all_tools()
        .await
        .unwrap()
        .into_iter()
        .map(|tool| tool.name.into())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "add_cards",
            "get_stats",
            "list_tags",
            "search_cards",
            "update_card"
        ]
    );
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn add_cards_writes_to_the_database_and_reports_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eitan.db");
    let client = start(&path).await;

    let result = ok(
        &client,
        "add_cards",
        json!({ "cards": [ephemeral(), { "english": "give up", "japanese": "諦める" }] }),
    )
    .await;
    let results = result["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["status"], "added");
    assert_eq!(results[1]["status"], "added");
    let id = results[0]["card"]["id"].as_i64().unwrap();

    let conn = db::open(&path).unwrap();
    let stored = card::get(&conn, id).unwrap();
    assert_eq!(stored.origin, Origin::Mcp);
    assert_eq!(stored.tags, ["Elden Ring"]);
    assert_eq!(stored.distractors_ja, ["永遠の", "巨大な"]);
    assert_eq!(stored.distractors_en, ["eternal"]);
    assert_eq!(stored.cloze_target.as_deref(), Some("ephemeral"));

    let again = ok(
        &client,
        "add_cards",
        json!({ "cards": [{ "english": "Ephemeral", "japanese": "別の訳" }] }),
    )
    .await;
    assert_eq!(again["results"][0]["status"], "duplicate");
    assert_eq!(again["results"][0]["card"]["id"], id);
    assert_eq!(again["results"][0]["card"]["japanese"], "はかない");
    assert_eq!(cards_in(&conn).len(), 2);
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn an_invalid_card_does_not_stop_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eitan.db");
    let client = start(&path).await;
    let result = ok(
        &client,
        "add_cards",
        json!({ "cards": [{ "english": " ", "japanese": "空" }, ephemeral()] }),
    )
    .await;
    assert_eq!(result["results"][0]["status"], "error");
    assert!(
        result["results"][0]["error"]
            .as_str()
            .unwrap()
            .contains("english")
    );
    assert_eq!(result["results"][1]["status"], "added");
    assert_eq!(cards_in(&db::open(&path).unwrap()).len(), 1);
    client.cancel().await.unwrap();
}

#[tokio::test]
async fn search_list_update_and_stats() {
    let dir = tempfile::tempdir().unwrap();
    let client = start(&dir.path().join("eitan.db")).await;
    ok(
        &client,
        "add_cards",
        json!({ "cards": [ephemeral(), { "english": "give up", "japanese": "諦める", "tags": ["本"] }] }),
    )
    .await;

    let found = ok(&client, "search_cards", json!({ "query": "はかな" })).await;
    let cards = found["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0]["english"], "ephemeral");
    let id = cards[0]["id"].clone();
    let by_tag = ok(&client, "search_cards", json!({ "query": "", "tag": "本" })).await;
    assert_eq!(by_tag["cards"][0]["english"], "give up");
    let limited = ok(&client, "search_cards", json!({ "query": "", "limit": 1 })).await;
    assert_eq!(limited["cards"].as_array().unwrap().len(), 1);

    let tags = ok(&client, "list_tags", json!({})).await;
    assert_eq!(tags["tags"], json!(["Elden Ring", "本"]));

    let updated = ok(
        &client,
        "update_card",
        json!({ "id": id, "japanese": "つかの間の", "add_tags": ["ゲーム"], "add_distractors_ja": ["重い"] }),
    )
    .await;
    assert_eq!(updated["card"]["japanese"], "つかの間の");
    assert_eq!(updated["card"]["tags"], json!(["Elden Ring", "ゲーム"]));
    assert_eq!(
        updated["card"]["distractors_ja"],
        json!(["永遠の", "巨大な", "重い"])
    );

    let missing = call(
        &client,
        "update_card",
        json!({ "id": 999, "japanese": "x" }),
    )
    .await;
    assert_eq!(missing.is_error, Some(true));

    let stats = ok(&client, "get_stats", json!({})).await;
    assert_eq!(stats["total_cards"], 2);
    assert_eq!(stats["remaining_today"], 0);
    assert_eq!(stats["accuracy_last_7_days"], Value::Null);
    client.cancel().await.unwrap();
}

/// The app keeps its connection open the whole time, and may be writing when Claude adds a card.
#[tokio::test]
async fn writes_while_the_app_holds_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eitan.db");
    let app = db::open(&path).unwrap();
    let client = start(&path).await;

    // The app is in the middle of a write transaction for a while.
    app.execute_batch("BEGIN IMMEDIATE; UPDATE settings SET value = value;")
        .unwrap();
    let pending = tokio::spawn(async move {
        let result = call(&client, "add_cards", json!({ "cards": [ephemeral()] })).await;
        client.cancel().await.unwrap();
        result
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    app.execute_batch("COMMIT").unwrap();

    let result = pending.await.unwrap();
    assert_ne!(result.is_error, Some(true), "{result:?}");
    assert_eq!(
        result.structured_content.unwrap()["results"][0]["status"],
        "added"
    );
    let cards = cards_in(&app);
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].english, "ephemeral");
}

#[tokio::test]
async fn tool_descriptions_carry_the_instructions_for_claude() {
    let dir = tempfile::tempdir().unwrap();
    let client = start(&dir.path().join("eitan.db")).await;
    let tools = client.list_all_tools().await.unwrap();
    let add = tools.iter().find(|tool| tool.name == "add_cards").unwrap();
    let description = add.description.as_deref().unwrap();
    for phrase in ["distractors_ja", "5 個", "list_tags", "推測で付けない"] {
        assert!(description.contains(phrase), "missing {phrase}");
    }
    let schema = serde_json::to_string(&add.input_schema).unwrap();
    assert!(schema.contains("cloze_target"), "{schema}");
    client.cancel().await.unwrap();
}

/// The desktop extension (`mcpb/manifest.json`) lists the tools for Claude's install screen.
#[tokio::test]
async fn the_extension_manifest_matches_the_server() {
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/mcpb/manifest.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["name"], "eitan");
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    // scripts/set-version.sh keeps every copy of the version the same.
    let package: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../package.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(package["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(manifest["server"]["type"], "binary");
    assert_eq!(manifest["server"]["entry_point"], "server/eitan-mcp.exe");

    let dir = tempfile::tempdir().unwrap();
    let client = start(&dir.path().join("eitan.db")).await;
    let mut served: Vec<String> = client
        .list_all_tools()
        .await
        .unwrap()
        .into_iter()
        .map(|tool| tool.name.into())
        .collect();
    served.sort();
    let mut declared: Vec<String> = manifest["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect();
    declared.sort();
    assert_eq!(declared, served);
    client.cancel().await.unwrap();
}
