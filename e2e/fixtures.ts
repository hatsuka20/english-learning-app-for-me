import { test as base, expect } from "@playwright/test";

/**
 * Fails a test if the page logs an error or throws, even when the screen looks right.
 * `allowedErrors` lists the logged errors that a test causes on purpose.
 */
export const test = base.extend<{ allowedErrors: RegExp[]; failOnPageErrors: void }>({
  allowedErrors: [[], { option: true }],
  failOnPageErrors: [
    async ({ page, allowedErrors }, use) => {
      const errors: string[] = [];
      page.on("pageerror", (error) => errors.push(String(error)));
      page.on("console", (message) => {
        if (message.type() === "error") errors.push(message.text());
      });
      await use();
      expect(
        errors.filter((error) => !allowedErrors.some((allowed) => allowed.test(error))),
      ).toEqual([]);
    },
    { auto: true },
  ],
});

export { expect };
