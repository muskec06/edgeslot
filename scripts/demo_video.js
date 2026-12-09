#!/usr/bin/env node
// Records the investor story (faz-20/05) in the fleet panel against
// `edgeslot-fleet serve --demo 48 --story` started just before this.
// Usage: node scripts/demo_video.js <base-url> <token> <out-dir> [theme]
// Writes <out-dir>/story.webm (real time, about six minutes) and
// <out-dir>/story-<n>.png, one still per chapter, and story-overview.png; prints console errors
// and exits 1 if there were any.
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");

const [base, token, out, theme = "dark"] = process.argv.slice(2);
const auth = { Authorization: `Bearer ${token}` };
const get = async (p) => (await fetch(`${base}/api/v1${p}`, { headers: auth })).json();

(async () => {
  fs.mkdirSync(out, { recursive: true });
  const browser = await chromium.launch();
  const size = { width: 1440, height: 900 };
  const context = await browser.newContext({ viewport: size, recordVideo: { dir: out, size } });
  const page = await context.newPage();
  const errors = [];
  // The page asks for /api/v1/info before signing in: that 401 is expected.
  page.on("console", (m) => m.type() === "error" && !m.text().includes("401") && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(base);
  await page.evaluate((t) => localStorage.setItem("esf-theme", t), theme);
  await page.goto(base);
  await page.click("#mode");
  await page.fill("#tok", token);
  await page.click("button[type=submit]");
  await page.waitForSelector("#tiles .tile");

  const chapter = async () => ((await get("/info")).story || {}).chapter || 0;
  const until = async (n) => {
    while ((await chapter()) < n) await page.waitForTimeout(500);
  };
  const go = async (hash, wait) => {
    await page.goto(`${base}/${hash}`);
    if (wait) await page.waitForSelector(wait, { timeout: 15000 });
  };
  const still = async (n) => {
    await page.waitForTimeout(800);
    await page.screenshot({ path: path.join(out, `story-${n}.png`) });
  };
  const rollout = async (pkg) => (await get("/rollouts")).rollouts.find((r) => r.package === pkg).id;

  // 1. A quiet fleet.
  await until(1);
  await page.waitForTimeout(4000);
  await still(1);
  // 2. A routine update in waves.
  await until(2);
  await go(`#/rollouts/${await rollout("mqtt-bridge")}`, ".card");
  await page.waitForTimeout(45000);
  await still(2);
  // 3. A bad release stops at the canaries.
  await until(3);
  await go(`#/rollouts/${await rollout("modbus-reader")}`, ".card");
  await page.waitForTimeout(8000);
  // 4. A site loses its network: the overview shows it.
  await until(4);
  await page.waitForTimeout(20000);
  await still(3);
  await go("#/", "#tiles .tile");
  await page.waitForTimeout(15000);
  await still(4);
  // 5. A wrong setting is refused.
  await until(5);
  const cfg = (await get("/configs")).configs[0].id;
  await go(`#/configs/${cfg}`, ".card");
  await page.waitForTimeout(15000);
  await still(5);
  // 6. One click back.
  await until(6);
  await page.waitForTimeout(12000);
  await still(6);
  // 7. The site is back; the alerts page tells the story so far.
  await until(7);
  await go("#/alerts", ".card");
  await page.waitForTimeout(10000);
  await still(7);
  await go("#/", "#tiles .tile");
  // 8. Green again; the operator silences the halted rollout.
  await until(8);
  await page.waitForTimeout(3000);
  await still(8);
  await go("#/alerts", ".card");
  await page.waitForTimeout(2000);
  const ack = await page.evaluateHandle(() =>
    Array.from(document.querySelectorAll("[data-ack]")).find((b) => b.closest("div").parentElement.textContent.includes("halted")),
  );
  if (ack.asElement()) {
    await ack.asElement().click();
    await page.waitForTimeout(3000);
  }
  await still(9);
  await go("#/", "#tiles .tile");
  await page.waitForTimeout(5000);
  await page.screenshot({ path: path.join(out, "story-overview.png"), fullPage: true });

  const video = page.video();
  await context.close();
  await browser.close();
  fs.renameSync(await video.path(), path.join(out, "story.webm"));
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exit(1);
  }
  console.log("demo_video: ok");
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
