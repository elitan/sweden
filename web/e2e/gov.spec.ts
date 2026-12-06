// Full end-to-end journey against real synced Swedish government data.
// Runs automatically when the target server has synced data (e.g. `data/dev.db` after `SYNC_MODE=sample just sync`).
import { expect, test } from "@playwright/test";

test.describe("Synced government platform E2E", () => {
  test("overview visual flow, cards/table toggle, org chart, minister scorecard, case timeline, and status", async ({
    page,
    request,
  }) => {
    const overviewRes = await request.post("/rpc/gov.overview", { data: null });
    expect(overviewRes.ok()).toBe(true);
    const overview = await overviewRes.json();

    // Skip populated-data assertions when `just e2e` runs against an empty fresh database
    test.skip(
      !overview.departments || overview.departments.length === 0,
      "Requires synced database (run `SYNC_MODE=sample just sync`)",
    );

    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));

    // 1. Startsida (/) — visual legislative funnel + plain-Swedish guide + cards/table switcher
    const homeRes = await page.goto("/");
    expect(homeRes?.status()).toBe(200);
    await expect(
      page.getByRole("heading", { name: /Departement, statsråd och lagstiftnings-pipeline/i }),
    ).toBeVisible();
    await expect(
      page.getByRole("heading", { name: /Så blir en idé till lag/i }),
    ).toBeVisible();

    // Open 30-second plain-Swedish quick guide
    await page.getByRole("button", { name: /Så funkar det/i }).click();
    await expect(page.getByText(/Regeringen föreslår, riksdagen beslutar/i)).toBeVisible();
    await page.getByLabel("Stäng snabbguide").click();

    // Filter by everyday citizen search term ("polis" -> finds Justitiedepartementet!)
    const searchInput = page.getByLabel("Sök departement eller statsråd");
    await searchInput.fill("polis");
    await expect(page.getByText("Justitiedepartementet").first()).toBeVisible();
    await expect(page.getByRole("link", { name: "Finansdepartementet" })).toHaveCount(0);
    await searchInput.fill("");
    await expect(page.getByRole("link", { name: "Finansdepartementet" }).first()).toBeVisible();

    // Switch between Överblickskort and KPI-tabell
    await page.getByRole("tab", { name: /KPI-tabell/i }).click();
    await expect(page).toHaveURL(/view=table/);
    await expect(page.locator("table")).toBeVisible();
    await page.getByRole("tab", { name: /Överblickskort/i }).click();

    // 2. Interaktiv Org Chart (/org)
    const orgRes = await page.goto("/org");
    expect(orgRes?.status()).toBe(200);
    await expect(page.getByText(/förbud mot ministerstyre/i)).toBeVisible();
    await expect(page.getByText(/Statsrådsfördelning per parti/i)).toBeVisible();

    // Toggle view to Myndighetsomfattning & KPI
    await page.getByRole("tab", { name: /Myndighetsomfattning/i }).click();
    await expect(page).toHaveURL(/view=agencies/);

    // Filter by party M
    await page
      .getByRole("group", { name: "Partifilter" })
      .getByRole("button", { name: /^M\b/ })
      .click();
    await expect(page).toHaveURL(/party=M/);
    await page
      .getByRole("group", { name: "Partifilter" })
      .getByRole("button", { name: /^Alla/ })
      .click();

    // Switch back to Statsråd view and select Justitiedepartementet
    await page.getByRole("tab", { name: /^Statsråd$/i }).click();
    await page.getByRole("button", { name: /Justitiedepartementet/i }).first().click();

    // Detail panel updates to Justitiedepartementet with political staff, agencies, and Scorecard link
    const aside = page.getByLabel("Detaljpanel för valt departement");
    await expect(aside.getByRole("heading", { name: "Justitiedepartementet" })).toBeVisible();
    await expect(aside.getByText(/Fristående myndigheter/i)).toBeVisible();
    await expect(aside.getByText("Polismyndigheten")).toBeVisible();

    // 3. Navigate from Org Chart detail panel to Minister Scorecard (/minister/[slug])
    const scorecardLink = aside.locator('a[href^="/minister/"]').first();
    await scorecardLink.click();
    await expect(page).toHaveURL(/\/minister\/.+/);
    await expect(page.locator("main h1")).toBeVisible();
    await expect(page.getByText(/Departements-pipeline/i)).toBeVisible();
    await expect(page.getByText(/Automatisk Changelog/i)).toBeVisible();

    // 4. Navigate from Minister Scorecard to Case Detail (/arende/[slug])
    const caseLink = page.locator('a[href^="/arende/"]').first();
    await expect(caseLink).toBeVisible();
    await caseLink.click();
    await expect(page).toHaveURL(/\/arende\/.+/);
    await expect(page.locator("main h1")).toBeVisible();
    await expect(page.getByText(/Tidslinje för lagstiftningskedjan/i)).toBeVisible();
    await expect(
      page.getByRole("link", { name: /Öppna originaldokument/i }).first(),
    ).toBeVisible();

    // 5. Driftstatus (/status) — includes Opper.ai Batch API section
    const statusRes = await page.goto("/status");
    expect(statusRes?.status()).toBe(200);
    await expect(
      page.getByRole("heading", { name: /Driftstatus & automatisk synkronisering/i }),
    ).toBeVisible();
    await expect(page.getByText(/Opper\.ai Batch API/i)).toBeVisible();
    await expect(page.getByText("Riksdagens öppna data")).toBeVisible();
    await expect(page.getByText(/Senaste synkkörningar/i)).toBeVisible();

    expect(errors).toEqual([]);
  });

  test("unknown minister and case slugs render 404 state cleanly", async ({ page }) => {
    await page.goto("/minister/finns-inte-alls");
    await expect(page.getByRole("heading", { name: "Sidan hittades inte" })).toBeVisible();

    await page.goto("/arende/finns-inte-alls");
    await expect(page.getByRole("heading", { name: "Sidan hittades inte" })).toBeVisible();
  });
});
