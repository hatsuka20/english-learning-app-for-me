import type { Page } from "@playwright/test";
import { expect, test } from "./fixtures";

// The size that src-tauri/src/windows.rs gives to the quiz window.
test.use({ viewport: { width: 420, height: 440 } });

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const choice = (page: Page, name: string) => page.locator(".choice", { hasText: name });

// The mock asks, in this order: ephemeral, tarnished, reluctant, give up (self-report), and a
// sentence as a cloze. The answer is the 2nd, 3rd, 4th and 2nd choice.
test.beforeEach(async ({ page }) => {
  await page.clock.install();
  await page.goto("/#quiz");
  await expect(page.getByText("残り 5 問")).toBeVisible();
});

async function answerCorrectly(page: Page) {
  await choice(page, "はかない").click();
  await expect(page.getByRole("status")).toHaveText("正解");
}

test("a wrong answer shows the solution and waits for a click", async ({ page }) => {
  await choice(page, "色あせた").click();
  await expect(page.getByRole("status")).toHaveText("不正解");
  await expect(choice(page, "色あせた")).toHaveClass(/wrong/);
  await expect(choice(page, "はかない")).toHaveClass(/correct/);
  await expect(page.getByText("lasting の対義語として出てきた")).toBeVisible();
  await expect(button(page, "簡単")).toHaveCount(0);

  await page.clock.runFor(60_000);
  await expect(page.getByRole("status")).toHaveText("不正解");
  await button(page, "次へ").click();
  await expect(page.locator(".prompt-text")).toHaveText("tarnished");
  await expect(page.getByText("残り 5 問")).toBeVisible(); // It will be asked again.
});

test("a correct answer moves on by itself after 1.5 seconds", async ({ page }) => {
  await answerCorrectly(page);
  await page.clock.runFor(1400);
  await expect(page.getByRole("status")).toHaveText("正解");
  await page.clock.runFor(200);
  await expect(page.locator(".prompt-text")).toHaveText("tarnished");
  await expect(page.getByText("残り 4 問")).toBeVisible();
});

test("the easy button moves on at once, and the timer does not affect the next quiz", async ({
  page,
}) => {
  await answerCorrectly(page);
  await button(page, "簡単").click();
  await expect(page.locator(".prompt-text")).toHaveText("tarnished");
  await page.clock.runFor(5000);
  await expect(page.locator(".prompt-text")).toHaveText("tarnished");
  await expect(page.getByText("残り 4 問")).toBeVisible();

  // A leftover timer would also keep the next answer from being recorded.
  await choice(page, "色あせた").click();
  await button(page, "簡単").click();
  await expect(page.locator(".prompt-text")).toHaveText("reluctant");
  await expect(page.getByText("残り 3 問")).toBeVisible();
});

test("giving up counts as a wrong answer", async ({ page }) => {
  await button(page, "わからない").click();
  await expect(page.getByRole("status")).toHaveText("答えはこちら");
  await expect(choice(page, "はかない")).toHaveClass(/correct/);
  await expect(page.locator(".choice.wrong")).toHaveCount(0);
  await button(page, "次へ").click();
  await expect(page.getByText("残り 5 問")).toBeVisible();
});

test("closing right after a correct answer still records it", async ({ page }) => {
  await answerCorrectly(page);
  await button(page, "あとで").click();
  // The mock cannot close the window, so leave the quiz and come back to read the new count.
  await page.evaluate(() => (location.hash = "#add"));
  await expect(button(page, "登録")).toBeVisible();
  await page.evaluate(() => (location.hash = "#quiz"));
  await expect(page.getByText("残り 4 問")).toBeVisible();
});

test("the whole queue can be finished with the mouse only", async ({ page }) => {
  for (const answer of ["はかない", "色あせた", "気が進まない"]) {
    await choice(page, answer).click();
    await button(page, "簡単").click();
  }
  await expect(page.locator(".prompt-text")).toHaveText("give up");
  await expect(page.getByText("諦める")).toHaveCount(0);
  await button(page, "答えを見る").click();
  await expect(page.getByText("諦める")).toBeVisible();
  await button(page, "覚えていた").click();

  await expect(page.locator(".prompt-text")).toHaveText(
    "It does not do to _____ on dreams and forget to live.",
  );
  await expect(
    page.getByText("夢にふけって、生きることを忘れてしまうのはよくない。"),
  ).toBeVisible();
  await choice(page, "dwell").click();
  // Even the longest quiz fits into the window.
  await expect(button(page, "簡単")).toBeInViewport({ ratio: 1 });
  await expect(button(page, "あとで")).toBeInViewport({ ratio: 1 });
  await button(page, "簡単").click();
  await expect(page.getByText("今日の復習は終わりです。")).toBeVisible();
});

const prompt = (page: Page) => page.locator(".prompt-text");
const status = (page: Page) => page.getByRole("status");

test("number keys answer, Enter moves on and Escape closes", async ({ page }) => {
  await page.keyboard.press("1");
  await expect(status(page)).toHaveText("不正解");
  await page.keyboard.press("Enter");
  await expect(prompt(page)).toHaveText("tarnished");

  await page.keyboard.press("3");
  await expect(status(page)).toHaveText("正解");
  await page.keyboard.press("Enter"); // No need to wait 1.5 seconds.
  await expect(prompt(page)).toHaveText("reluctant");
  await expect(page.getByText("残り 4 問")).toBeVisible();

  await page.keyboard.press("9"); // There is no 9th choice.
  await expect(status(page)).toHaveCount(0);
  const closed = closing(page);
  await page.keyboard.press("Escape");
  await closed;
});

test("a self-report quiz works with the keyboard", async ({ page }) => {
  for (const key of ["2", "3", "4"]) {
    await page.keyboard.press(key);
    await expect(status(page)).toHaveText("正解");
    await page.keyboard.press("Enter");
  }
  await expect(prompt(page)).toHaveText("give up");
  await page.keyboard.press("Enter");
  await expect(page.getByText("諦める")).toBeVisible();
  await page.keyboard.press("1"); // 覚えていた
  await expect(prompt(page)).toContainText("_____");
  await expect(page.getByText("残り 1 問")).toBeVisible();
});

test("six choices fit into the window and answer to the keys up to 6", async ({ page }) => {
  await page.evaluate(() => (location.hash = "#settings"));
  await page.getByLabel("6 択").check();
  await page.getByRole("button", { name: "保存" }).click();
  await expect(status(page)).toHaveText("保存しました。");
  await page.evaluate(() => (location.hash = "#quiz"));

  await expect(page.locator(".choice")).toHaveCount(6);
  for (const element of await page.locator(".choice").all()) {
    await expect(element).toBeInViewport({ ratio: 1 });
  }
  await expect(button(page, "わからない")).toBeInViewport({ ratio: 1 });
  await page.keyboard.press("6");
  await expect(status(page)).toHaveText("不正解");
  await expect(page.locator(".choice").nth(5)).toHaveClass(/wrong/);
});

/** Resolves when the page asks to close its window. The mock only logs the request. */
const closing = (page: Page) =>
  page.waitForEvent("console", (message) => message.text() === "closeWindow");

const minutes = (count: number) => count * 60_000;

test("closes by itself after five minutes without any input", async ({ page }) => {
  let closed = false;
  void closing(page).then(() => (closed = true));
  await page.clock.runFor(minutes(4));
  await page.mouse.move(10, 10);
  await page.clock.runFor(minutes(4));
  expect(closed).toBe(false);
  await page.clock.runFor(minutes(1));
  await expect.poll(() => closed).toBe(true);
  // The open quiz was not counted as an answer.
  await expect(page.getByText("残り 5 問")).toBeVisible();
});

test.describe("popup", () => {
  // The mock's session size is 3.
  test.beforeEach(async ({ page }) => {
    await page.evaluate(() => (location.hash = "#quiz/popup"));
  });

  test("closes after the configured number of cards", async ({ page }) => {
    await choice(page, "はかない").click();
    await button(page, "簡単").click();
    await choice(page, "気が進まない").click(); // Wrong answers count as well.
    await button(page, "次へ").click();
    const closed = closing(page);
    await choice(page, "気が進まない").click();
    await page.clock.runFor(1500);
    await closed;
    await expect(page.locator(".prompt-text")).toHaveCount(0);
  });

  test("a review opened by hand has no such limit", async ({ page }) => {
    await page.evaluate(() => (location.hash = "#quiz"));
    for (const answer of ["はかない", "色あせた", "気が進まない"]) {
      await choice(page, answer).click();
      await button(page, "簡単").click();
    }
    await expect(page.locator(".prompt-text")).toHaveText("give up");
  });
});
