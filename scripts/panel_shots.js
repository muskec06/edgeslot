#!/usr/bin/env node
// Screenshots of the fleet panel against a server in demo mode
// (faz-18/05). Usage: node scripts/panel_shots.js <base-url> <token> <out-prefix> [scale] [theme]
// Writes <out-prefix>-{overview,devices,device,enroll,activity}.png.
const { chromium } = require("playwright");

(async () => {
  const [base, token, out, scale = "2", theme = "dark"] = process.argv.slice(2);
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: Number(scale) });
  const errors = [];
  // The page asks for /api/v1/info before signing in: that 401 is expected.
  page.on("console", (m) => m.type() === "error" && !m.text().includes("401") && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(base);
  await page.evaluate((t) => localStorage.setItem("esf-theme", t), theme);
  await page.goto(base);
  await page.fill("#tok", token);
  await page.click("button[type=submit]");
  await page.waitForSelector("#tiles .tile");
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${out}-overview.png`, fullPage: true });
  await page.goto(`${base}/#/devices`);
  await page.waitForSelector("#rows tr.link");
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-devices.png`, fullPage: true });
  // The first degraded device, else the first one.
  const href = await page.evaluate(() => {
    const rows = Array.from(document.querySelectorAll("#rows tr.link"));
    const bad = rows.find((r) => r.querySelector(".status.problem")) || rows[0];
    return bad.dataset.id;
  });
  await page.goto(`${base}/#/devices/${href}`);
  await page.waitForSelector("#d-plugins tr");
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-device.png`, fullPage: true });
  await page.goto(`${base}/#/releases`);
  await page.waitForSelector(".pkg-ic");
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-releases.png`, fullPage: true });
  await page.goto(`${base}/#/enroll`);
  await page.fill("#e-name", "Izmir plant, line 2");
  await page.fill("#e-labels", "site=izmir, line=2");
  await page.click("#e-form button[type=submit]");
  await page.waitForSelector(".reveal");
  await page.screenshot({ path: `${out}-enroll.png`, fullPage: true });
  await page.goto(`${base}/#/activity`);
  await page.waitForSelector(".ev");
  await page.screenshot({ path: `${out}-activity.png`, fullPage: true });
  await browser.close();
  if (errors.length) {
    console.error("console errors:\n" + errors.join("\n"));
    process.exit(1);
  }
  console.log("ok");
})();
