// Full end-to-end journey against real synced Swedish government data.
// Runs automatically when the target server has synced data (e.g. `data/dev.db` after `just sync`).
import { expect, test } from "@playwright/test";

test.describe("Synced government platform E2E", () => {
  test("news feed, proposals, process guide, government, minister, case and status", async ({ page, request }) => {
    const overviewRes = await request.post("/rpc/gov.overview", { data: null });
    expect(overviewRes.ok()).toBe(true);
    const overview = await overviewRes.json();
    test.skip(
      !overview.departments || overview.departments.length === 0,
      "Requires synced database (run `just sync`)",
    );

    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

    // 1. Start page: the week in numbers, topics, news, link to the process guide
    await page.goto("/");
    await expect(page.getByRole("heading", { name: "Vad gör regeringen just nu?" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Senaste nytt" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Vad vill du veta mer om?" })).toBeVisible();
    await expect(page.getByRole("link", { name: /Lär dig hur det fungerar/i })).toBeVisible();

    // 2. Lagförslag: search and step filter live in the URL
    await page.goto("/lagforslag");
    await expect(page.getByRole("heading", { name: "Lagförslag", level: 1 })).toBeVisible();
    await page.getByLabel("Filtrera på steg").selectOption("bet");
    await expect(page).toHaveURL(/steg=bet/);
    await page.getByLabel("Sök lagförslag").fill("zzzz-finns-inte");
    await expect(page.getByText(/Inga förslag matchar/)).toBeVisible();
    await page.getByRole("button", { name: "Rensa" }).click();
    await expect(page).toHaveURL(/\/lagforslag$/);

    // 3. Så blir en lag: seven steps
    await page.goto("/sa-blir-en-lag");
    await expect(page.getByRole("heading", { name: "Så blir en idé en lag" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Lagrådet" })).toBeVisible();

    // 4. Regeringen → minister
    await page.goto("/regeringen");
    await expect(page.getByRole("heading", { name: "Regeringen", level: 1 })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Justitiedepartementet" })).toBeVisible();
    await page.locator('#justitiedepartementet a[href^="/minister/"]').first().click();
    await expect(page).toHaveURL(/\/minister\/.+/);
    await expect(page.getByRole("heading", { name: "Förslag på gång" })).toBeVisible();

    // 5. Minister → case, tracked through the seven steps
    await page.locator('main a[href^="/arende/"]').first().click();
    await expect(page).toHaveURL(/\/arende\/.+/);
    await expect(page.getByRole("heading", { name: "Steg för steg" })).toBeVisible();

    // 6. Old /org URL redirects
    await page.goto("/org");
    await expect(page).toHaveURL(/\/regeringen$/);

    // 7. Om + Driftstatus
    await page.goto("/om");
    await expect(page.getByRole("heading", { name: "Om sammanfattningarna" })).toBeVisible();
    await page.goto("/status");
    await expect(page.getByRole("heading", { name: "Driftstatus" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Källor" })).toBeVisible();

    expect(errors).toEqual([]);
  });

  test("unknown minister and case slugs render 404 state cleanly", async ({ page }) => {
    await page.goto("/minister/finns-inte-alls");
    await expect(page.getByRole("heading", { name: "Sidan hittades inte" })).toBeVisible();
    await page.goto("/arende/finns-inte-alls");
    await expect(page.getByRole("heading", { name: "Sidan hittades inte" })).toBeVisible();
  });
});
