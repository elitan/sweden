// Smoke tests that pass against both an empty DB (`just e2e`) and a populated DB.
import { expect, test } from "@playwright/test";

test("core routes load without console or page errors", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

  for (const path of ["/", "/regeringen", "/lagforslag", "/sa-blir-en-lag", "/om", "/status"]) {
    const res = await page.goto(path);
    expect(res?.status()).toBe(200);
    await expect(page.locator("main h1")).toBeVisible();
  }
  expect(errors).toEqual([]);
});

test("unknown URL shows Swedish not-found page", async ({ page }) => {
  await page.goto("/this/does/not/exist");
  await expect(page.getByRole("heading", { name: "Sidan hittades inte" })).toBeVisible();
});

test("api health and readiness", async ({ request }) => {
  expect((await request.get("/healthz")).ok()).toBe(true);
  expect((await request.get("/readyz")).ok()).toBe(true);
});
