import type { Page } from "@playwright/test";
import { expect, test } from "./fixtures";

// The size that src-tauri/src/windows.rs gives to the main window.
test.use({ viewport: { width: 900, height: 760 } });

const english = (page: Page) => page.getByRole("textbox", { name: "英語", exact: true });
const japanese = (page: Page) => page.getByRole("textbox", { name: "訳", exact: true });
const tagInput = (page: Page) => page.getByLabel("タグ(任意)");
const submit = (page: Page) => page.getByRole("button", { name: "登録", exact: true });

async function register(page: Page, en: string, ja: string) {
  await english(page).fill(en);
  await japanese(page).fill(ja);
  await submit(page).click();
}

test.describe("registration", () => {
  test.beforeEach(({ page }) => page.goto("/#add"));

  test("keeps only the tags and returns to the English field after saving", async ({ page }) => {
    await expect(english(page)).toBeFocused();
    await tagInput(page).fill("本、Elden Ring");
    await tagInput(page).press("Enter");
    await register(page, "serendipity", "思いがけない幸運");

    await expect(page.getByRole("status")).toHaveText("「serendipity」を登録しました。");
    await expect(page.getByRole("status")).toBeInViewport();
    await expect(english(page)).toHaveValue("");
    await expect(english(page)).toBeFocused();
    await expect(japanese(page)).toHaveValue("");
    const removeTag = page.getByRole("button", { name: /を外す$/ });
    await expect(removeTag).toHaveText([/^本/, /^Elden Ring/]);

    await page.reload();
    await expect(removeTag).toHaveText([/^本/, /^Elden Ring/]);
  });

  test("suggests the kind from the number of words until the user picks one", async ({ page }) => {
    const word = page.getByLabel("単語・熟語");
    const sentence = page.getByLabel("文", { exact: true });
    await english(page).fill("one two three");
    await expect(word).toBeChecked();
    await english(page).fill("one two three four");
    await expect(sentence).toBeChecked();
    await word.check();
    await english(page).fill("one two three four five");
    await expect(word).toBeChecked();
  });

  test("leads from a duplicate to editing the existing card", async ({ page }) => {
    await register(page, "Ephemeral", "別の訳");
    const alert = page.getByRole("alert");
    await expect(alert).toContainText("すでに登録されています: ephemeral はかない");
    await expect(alert).toBeInViewport();
    await alert.getByRole("link", { name: "このカードを編集する" }).click();
    await expect(page.getByRole("button", { name: "保存" })).toBeVisible();
    await expect(japanese(page)).toHaveValue("はかない、つかの間の");
  });

  test("Enter that confirms an IME conversion does not add the tag", async ({ page }) => {
    const pressEnter = (isComposing: boolean) =>
      tagInput(page).dispatchEvent("keydown", { key: "Enter", isComposing });
    const removeTag = page.getByRole("button", { name: "タグ「指輪」を外す" });
    await tagInput(page).fill("指輪");
    await pressEnter(true);
    await expect(tagInput(page)).toHaveValue("指輪");
    await expect(removeTag).toHaveCount(0);
    await pressEnter(false);
    await expect(removeTag).toBeVisible();
  });

  test("cannot be submitted without both texts", async ({ page }) => {
    await english(page).fill("word");
    await expect(submit(page)).toBeDisabled();
    await japanese(page).fill("  ");
    await expect(submit(page)).toBeDisabled();
    await japanese(page).fill("訳");
    await expect(submit(page)).toBeEnabled();
  });
});

test.describe("list", () => {
  const rows = (page: Page) => page.locator("tbody tr");
  test.beforeEach(async ({ page }) => {
    await page.goto("/#list");
    await expect(rows(page)).toHaveCount(5);
  });

  test("filters by text and by tag", async ({ page }) => {
    await page.getByLabel("英語・訳で検索").fill("諦め");
    await expect(rows(page)).toHaveCount(1);
    await page.getByLabel("英語・訳で検索").fill("");
    await page.getByLabel("タグで絞り込み").selectOption("Elden Ring");
    await expect(rows(page)).toHaveCount(2);
    await page.getByLabel("英語・訳で検索").fill("諦め");
    await expect(page.getByText("条件に合うカードはありません。")).toBeVisible();
  });

  test("a click on a row edits the card", async ({ page }) => {
    await rows(page).filter({ hasText: "give up" }).getByText("諦める").click();
    await japanese(page).fill("やめる");
    await page.getByRole("button", { name: "保存" }).click();
    await expect(rows(page).filter({ hasText: "give up" })).toContainText("やめる");
  });

  test("a card can be suspended and resumed", async ({ page }) => {
    const row = rows(page).filter({ hasText: "give up" });
    await row.click();
    await page.getByRole("button", { name: "出題を休止" }).click();
    await expect(row).toContainText("休止中");
    await row.click();
    await page.getByRole("button", { name: "出題を再開" }).click();
    await expect(row).not.toContainText("休止中");
  });

  test("deleting asks for confirmation", async ({ page }) => {
    const row = rows(page).filter({ hasText: "give up" });
    await row.click();
    await page.getByRole("button", { name: "削除", exact: true }).click();
    await page.getByRole("button", { name: "やめる" }).click();
    await page.getByRole("button", { name: "削除", exact: true }).click();
    await page.getByRole("button", { name: "復習の記録ごと削除する" }).click();
    await expect(rows(page)).toHaveCount(4);
    await expect(row).toHaveCount(0);
  });
});

test("settings are saved, and shown again when the tab is reopened", async ({ page }) => {
  await page.goto("/#settings");
  await page.getByLabel("目標保持率").fill("85");
  await page.getByRole("button", { name: "保存" }).click();
  await expect(page.getByRole("status")).toHaveText("保存しました。");
  await expect(page.getByRole("status")).toBeInViewport({ ratio: 1 });
  await page.getByRole("link", { name: "一覧" }).click();
  await page.getByRole("link", { name: "設定" }).click();
  await expect(page.getByLabel("目標保持率")).toHaveValue("85");
});

test("quiet hours can be turned on, edited and turned off", async ({ page }) => {
  const enabled = page.getByLabel("静音時間帯");
  const save = async () => {
    await page.getByRole("button", { name: "保存" }).click();
    await expect(page.getByRole("status")).toHaveText("保存しました。");
    await page.getByRole("link", { name: "一覧" }).click();
    await page.getByRole("link", { name: "設定" }).click();
  };
  await page.goto("/#settings");
  await expect(enabled).not.toBeChecked();
  await enabled.check();
  await expect(page.getByLabel("開始")).toHaveValue("23:00");
  await page.getByLabel("終了").fill("06:30");
  await save();
  await expect(enabled).toBeChecked();
  await expect(page.getByLabel("開始")).toHaveValue("23:00");
  await expect(page.getByLabel("終了")).toHaveValue("06:30");
  await enabled.uncheck();
  await save();
  await expect(enabled).not.toBeChecked();
  await expect(page.getByLabel("開始")).toHaveCount(0);
});

test("autostart can be turned off", async ({ page }) => {
  await page.goto("/#settings");
  const autostart = page.getByLabel("Windows の起動時に常駐する");
  await expect(autostart).toBeChecked();
  await autostart.uncheck();
  await page.getByRole("button", { name: "保存" }).click();
  await expect(page.getByRole("status")).toHaveText("保存しました。");
  await page.getByRole("link", { name: "一覧" }).click();
  await page.getByRole("link", { name: "設定" }).click();
  await expect(autostart).not.toBeChecked();
});

test.describe("Claude connection", () => {
  test("copies the configuration for Claude", async ({ page, context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await page.goto("/#settings");
    const section = page.getByRole("region", { name: "Claude 連携" });
    const snippet = section.locator("pre");
    await expect(snippet).toContainText('"eitan"');
    await expect(snippet).toContainText("eitan-mcp.exe");

    await section.getByRole("button", { name: "コピー" }).click();
    await expect(section.getByRole("status")).toHaveText("コピーしました。");
    const copied = await page.evaluate(() => navigator.clipboard.readText());
    expect(JSON.parse(copied)).toEqual(JSON.parse((await snippet.textContent()) ?? ""));
  });

  test("lists only the configuration files that exist and opens them", async ({ page }) => {
    await page.goto("/#settings");
    const section = page.getByRole("region", { name: "Claude 連携" });
    await expect(section.getByText(/Packages\\Claude_pzs8sxrjxfjjc/)).toBeVisible();
    await expect(section.getByText(/AppData\\Roaming\\Claude/)).toHaveCount(0);

    const opened = page.waitForEvent("console", (m) => m.text().startsWith("revealClaudeConfig"));
    await section.getByRole("button", { name: "エクスプローラーで開く" }).click();
    expect((await opened).text()).toBe("revealClaudeConfig 1");
  });

  test("explains how to create the configuration file when there is none", async ({ page }) => {
    await page.goto("/?no-claude-config#settings");
    const section = page.getByRole("region", { name: "Claude 連携" });
    await expect(section.getByText(/設定ファイルが見つかりません/)).toBeVisible();
    await expect(section.getByRole("button", { name: "エクスプローラーで開く" })).toHaveCount(0);
  });
});
