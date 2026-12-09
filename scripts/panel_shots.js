#!/usr/bin/env node
// Screenshots of the fleet panel against a server in demo mode
// (faz-18/05). Usage: node scripts/panel_shots.js <base-url> <token> <out-prefix> [scale] [theme]
// Writes <out-prefix>-{overview,devices,device,releases,enroll,config-new,
// config-edit,config,configs,rollout-new,
// rollout-halted,rollout-live,rollouts,groups,activity,users,login,
// viewer,account,alerts,device-logs,device-metrics,device-restart,device-live,device-history}.png.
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
  await page.click("#mode");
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
  // Live data (faz-21/05): the demo plugins' latest values.
  await page.waitForSelector("#d-live:not([hidden]) .live-cell");
  await page.$eval("#d-live", (e) => e.scrollIntoView({ block: "center" }));
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${out}-device-live.png` });
  // Field data history (faz-22/04): a value's last 24 hours.
  await page.click((await page.$('#d-live-b [data-lk="energy_kwh"]')) ? '#d-live-b [data-lk="energy_kwh"]' : "#d-live-b [data-lp]");
  await page.waitForSelector("#d-live-g svg");
  await page.$eval("#d-live-c", (e) => e.scrollIntoView({ block: "center" }));
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-device-history.png` });
  // Remote restart (faz-21/02): the demo device answers on its next heartbeat.
  await page.click("[data-restart]");
  await page.waitForFunction(() => /restarted/.test(document.querySelector("#d-plugins").textContent), null, { timeout: 30000 });
  await page.$eval("#d-plugins", (e) => e.closest("section").scrollIntoView());
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-device-restart.png` });
  // Metrics (faz-21/01): memory and restarts, the 24 h view.
  await page.waitForSelector("#m-mem svg");
  await page.click('#m-span button[data-span="24h"]');
  await page.waitForTimeout(400);
  await page.$eval("#d-metrics", (e) => e.scrollIntoView());
  await page.mouse.move(700, 330);
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-device-metrics.png` });
  // Live log of a plugin (faz-20/03): the demo devices answer like agents.
  await page.click("#lg-go");
  await page.waitForSelector("#lg-box .ln", { timeout: 30000 });
  const before = await page.$$eval("#lg-box .ln", (l) => l.length);
  await page.waitForFunction((n) => document.querySelectorAll("#lg-box .ln").length > n, before, { timeout: 30000 });
  await page.$eval("#d-logs", (e) => e.scrollIntoView());
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-device-logs.png` });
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
  // Configuration (faz-19/04b): a file for every device, then an edit.
  await page.goto(`${base}/#/configs/new`);
  await page.waitForSelector("#c-hints [data-kv]");
  await page.fill("#c-plugin", "mqtt-bridge");
  await page.fill("#c-file", "bridge.toml");
  await page.fill("#c-name", "MQTT uplink");
  const conf = [
    "# Where the readings go",
    'broker = "mqtts://broker.plant.example:8883"',
    "qos = 1",
    'topics = ["meter/+/energy", "line/+/status"]',
    "buffer_mb = 8",
    "keepalive = 30",
    "",
  ].join("\n");
  await page.fill("#c-content", conf);
  await page.fill("#c-note", "Uplink to the plant broker");
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-config-new.png`, fullPage: true });
  await page.click("#c-go");
  await page.waitForSelector("#cf-text");
  await page.waitForFunction(() => document.querySelectorAll(".cf-st.applied").length >= 10, null, { timeout: 60000 });
  await page.fill("#cf-text", conf.replace("qos = 1", "qos = 2").replace("buffer_mb = 8", "buffer_mb = 16"));
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-config-edit.png`, fullPage: true });
  await page.fill("#cf-note", "QoS 2, larger buffer");
  await page.click("#cf-go");
  await page.waitForFunction(() => /revision 2/.test(document.querySelector("#cf-head").textContent), null, { timeout: 10000 });
  await page.waitForFunction(() => document.querySelectorAll(".cf-st.applied").length >= 10, null, { timeout: 60000 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}-config.png`, fullPage: true });
  await page.goto(`${base}/#/configs`);
  await page.waitForSelector("#cf-rows tr.link");
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}-configs.png`, fullPage: true });
  // Rollouts (faz-19/03): the demo's bad release halts at the canary and
  // rolls back; a good one then goes out wave by wave.
  const startRollout = async (pkg, version, shot) => {
    await page.goto(`${base}/#/rollouts/new`);
    await page.waitForSelector("#n-pkg option", { state: "attached" });
    await page.selectOption("#n-pkg", pkg);
    await page.selectOption("#n-ver", version);
    await page.waitForSelector(".plan li");
    await page.waitForTimeout(400);
    if (shot) await page.screenshot({ path: `${out}-rollout-new.png`, fullPage: true });
    await page.click("#n-go");
    await page.waitForSelector(".waves");
  };
  await startRollout("modbus-reader", "1.5.0", true);
  await page.waitForSelector(".ro-reason.bad", { timeout: 120000 });
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${out}-rollout-halted.png`, fullPage: true });
  await startRollout("mqtt-bridge", "2.2.0", false);
  await page.waitForFunction(() => document.querySelectorAll(".dcell.st-healthy").length >= 3, null, { timeout: 180000 });
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${out}-rollout-live.png`, fullPage: true });
  await page.goto(`${base}/#/rollouts`);
  await page.waitForSelector("#ro-rows tr.link");
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}-rollouts.png`, fullPage: true });
  // Groups and the audit trail (faz-19/05).
  await page.goto(`${base}/#/groups`);
  await page.waitForSelector(".group");
  await page.click('#g-list [data-pick="site=izmir"]');
  await page.fill("#b-add", "line=2");
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}-groups.png`, fullPage: true });
  await page.goto(`${base}/#/activity`);
  await page.waitForSelector(".ev");
  await page.click('#a-f button[data-f="rollout."]');
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${out}-activity.png`, fullPage: true });
  const csv = await page.evaluate(async () => (await fetch(document.querySelector("#x-csv").href)).text());
  if (!csv.startsWith("time,utc,kind,device,actor,message") || !csv.includes("rollout.")) errors.push(`bad CSV export: ${csv.slice(0, 200)}`);
  // Alerts (faz-20/02): the demo's rules have opened alerts by now.
  await page.goto(`${base}/#/alerts`);
  await page.waitForSelector("#al-rules tr");
  await page.fill("#al-name", "Izmir gateways offline");
  await page.selectOption("#al-kind", "device.offline");
  await page.fill("#al-sel", "site=izmir");
  await page.fill("#al-url", "https://hooks.example.com/services/T000/B000/XXXX");
  await page.selectOption("#al-fmt", "slack:");
  await page.click("#al-form button[type=submit]");
  await page.waitForFunction(() => document.querySelector("#al-rules").textContent.includes("Izmir gateways offline"));
  await page.waitForSelector("#al-open .alert-row", { timeout: 120000 });
  if (await page.isHidden("#alert-badge")) errors.push("open alerts but no badge in the top bar");
  // A tall viewport: a full-page capture of a page longer than the
  // window misplaces the sticky sidebar.
  await page.setViewportSize({ width: 1440, height: 1700 });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}-alerts.png` });
  await page.setViewportSize({ width: 1440, height: 900 });
  // Users and roles (faz-20/01): an admin adds users; a viewer sees no
  // controls that change anything.
  await page.goto(`${base}/#/users`);
  await page.waitForSelector("#u-rows");
  for (const [n, r] of [["ayse", "admin"], ["mehmet", "operator"], ["vera", "viewer"]]) {
    await page.fill("#u-name", n);
    await page.selectOption("#u-role", r);
    await page.fill("#u-pw", "demo password 1");
    await page.click("#u-form button[type=submit]");
    await page.waitForSelector(`[data-deluser="${n}"]`);
  }
  await page.fill("#k-name", "CI pipeline");
  await page.click("#k-form button[type=submit]");
  await page.waitForSelector(".reveal");
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}-users.png`, fullPage: true });
  await page.click("#logout");
  await page.waitForSelector("#usr");
  await page.fill("#usr", "vera");
  await page.fill("#pw", "wrong password");
  await page.click("button[type=submit]");
  await page.waitForFunction(() => document.querySelector("#err").textContent.length > 0);
  await page.screenshot({ path: `${out}-login.png` });
  await page.fill("#pw", "demo password 1");
  await page.click("button[type=submit]");
  await page.waitForSelector("#tiles .tile");
  if (await page.$('#nav a[href="#/users"]')) errors.push("viewer sees Users & access");
  for (const r of ["rollouts", "configs", "enroll", "groups"]) {
    await page.goto(`${base}/#/${r}`);
    await page.waitForTimeout(700);
    const shown = await page.$$eval(".main .btn.primary, .main form", (els) => els.filter((e) => e.offsetParent !== null).length);
    if (shown) errors.push(`viewer sees ${shown} change control(s) on ${r}`);
  }
  await page.goto(`${base}/#/rollouts`);
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${out}-viewer.png`, fullPage: true });
  await page.goto(`${base}/#/account`);
  await page.waitForSelector("#p-form button[type=submit]", { state: "visible" });
  await page.screenshot({ path: `${out}-account.png`, fullPage: true });
  await browser.close();
  if (errors.length) {
    console.error("console errors:\n" + errors.join("\n"));
    process.exit(1);
  }
  console.log("ok");
})();
