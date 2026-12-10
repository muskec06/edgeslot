#!/usr/bin/env node
// Visits every panel page as an admin and reports whether text that
// devices and operators control became markup (faz-22/07).
// Usage: node scripts/panel_xss_check.js <base-url> <token> <device-id>
// Prints one JSON object: {pages: {route: {probes, shown}}, errors}.
const { chromium } = require("playwright");

(async () => {
  const [base, token, dev] = process.argv.slice(2);
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("dialog", (d) => {
    errors.push(`dialog: ${d.message()}`);
    d.dismiss();
  });
  await page.goto(base);
  await page.click("#mode");
  await page.fill("#tok", token);
  await page.click("button[type=submit]");
  await page.waitForSelector("#tiles .tile");
  const routes = ["", "devices", `devices/${dev}`, "groups", "activity", "alerts", "enroll",
    "configs", "rollouts", "releases", "users", "account"];
  const pages = {};
  for (const r of routes) {
    await page.goto(`${base}/#/${r}`);
    await page.waitForTimeout(900);
    pages[r || "overview"] = await page.evaluate(() => ({
      // Elements the probe text would have made if it were markup.
      probes: document.querySelectorAll(".xss-probe").length,
      // The probe shown as text: the hostile data did reach the page.
      shown: document.body.innerText.includes('<b class="xss-probe">'),
    }));
  }
  // The device's live value chart and history (data from the device).
  await page.goto(`${base}/#/devices/${dev}`);
  await page.waitForTimeout(900);
  const cell = await page.$("#d-live-b [data-lp]");
  if (cell) {
    await cell.click();
    await page.waitForTimeout(600);
  }
  pages["device-live"] = await page.evaluate(() => ({
    probes: document.querySelectorAll(".xss-probe").length,
    shown: document.body.innerText.includes('<b class="xss-probe">'),
  }));
  console.log(JSON.stringify({ pages, errors }));
  await browser.close();
})();
