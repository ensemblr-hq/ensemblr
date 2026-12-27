import { expect, test } from "@playwright/test";

test("the home page answers and renders a main landmark", async ({ page }) => {
  const response = await page.goto("/");

  expect(response?.status()).toBe(200);
  await expect(page.getByRole("main")).toBeVisible();
});
