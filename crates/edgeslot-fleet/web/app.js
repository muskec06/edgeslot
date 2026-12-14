// Edgeslot Fleet panel: one page, hash routes, data from /api/v1.
// No framework and no build step (D-138); the page's policy forbids inline
// script and style, so styling goes through classes and CSSOM only.
"use strict";

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
const h = (s) =>
  String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

// ---------- icons (24px stroke) ----------
const ICON = {
  chev: '<path d="M9 6l6 6-6 6"/>',
  pin: '<path d="M12 21s-7-6.2-7-11.5a7 7 0 0114 0C19 14.8 12 21 12 21z"/><circle cx="12" cy="9.5" r="2.5"/>',
  grid: '<path d="M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z"/>',
  chip: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>',
  key: '<circle cx="8" cy="15" r="4"/><path d="M11 12l9-9M17 6l3 3M15 8l2 2"/>',
  print: '<path d="M6 9V3h12v6M6 18H4v-7h16v7h-2"/><path d="M8 14h8v7H8z"/>',
  pulse: '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M21 13A9 9 0 1111 3a7 7 0 0010 10z"/>',
  out: '<path d="M15 4h4a1 1 0 011 1v14a1 1 0 01-1 1h-4M10 17l5-5-5-5M15 12H3"/>',
  up: '<path d="M12 19V5M5 12l7-7 7 7"/>',
  down: '<path d="M12 5v14M19 12l-7 7-7-7"/>',
  alert: '<path d="M12 3l10 18H2z"/><path d="M12 10v5M12 18h.01"/>',
  shield: '<path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/><path d="M9 12l2 2 4-4"/>',
  bell: '<path d="M6 8a6 6 0 1 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>',
  check: '<path d="M5 12l5 5 9-10"/>',
  x: '<path d="M6 6l12 12M18 6L6 18"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a1 1 0 011-1h10"/>',
  user: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0116 0"/>',
  tag: '<path d="M3 12V3h9l9 9-9 9z"/><circle cx="7.5" cy="7.5" r="1.5"/>',
  box: '<path d="M21 8l-9-5-9 5 9 5 9-5zM3 8v8l9 5 9-5V8M12 13v8"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  memory: '<rect x="3" y="7" width="18" height="10" rx="2"/><path d="M7 7v10M11 7v10M15 7v10"/>',
  ban: '<circle cx="12" cy="12" r="9"/><path d="M5.6 5.6l12.8 12.8"/>',
  trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>',
  back: '<path d="M15 18l-6-6 6-6"/>',
  rocket: '<path d="M5 15c-1.5 1.5-2 5-2 5s3.5-.5 5-2M9 15l-3-3c1-4 4.5-8.5 13-9-.5 8.5-5 12-9 13z"/><circle cx="14.5" cy="9.5" r="1.5"/>',
  pause: '<path d="M8 5v14M16 5v14"/>',
  sliders: '<path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="18" r="2"/>',
  server: '<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>',
  undo: '<path d="M9 14L4 9l5-5"/><path d="M4 9h10a6 6 0 010 12h-3"/>',
  restart: '<path d="M20 12a8 8 0 11-2.34-5.66"/><path d="M20 4v5h-5"/>',
};
const icon = (n) =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICON[n] || ""}</svg>`;
const LOGO =
  '<svg class="brand-logo" viewBox="0 0 32 32" aria-hidden="true"><rect width="32" height="32" rx="8" fill="#1b64be"/><path d="M9 10h14M9 16h9M9 22h14" stroke="#fff" stroke-width="3" stroke-linecap="round"/><circle cx="23" cy="16" r="2.6" fill="#6ee7a8"/></svg>';

// ---------- formatting ----------
let serverSkew = 0; // server time - local time, seconds
const nowS = () => Math.floor(Date.now() / 1000) + serverSkew;
function ago(t) {
  if (!t) return "never";
  const d = Math.max(0, nowS() - t);
  if (d < 5) return "just now";
  if (d < 60) return `${d}s ago`;
  if (d < 3600) return `${Math.floor(d / 60)}m ago`;
  if (d < 86400) return `${Math.floor(d / 3600)}h ago`;
  return `${Math.floor(d / 86400)}d ago`;
}
function dur(s) {
  if (s == null) return "—";
  if (s < 60) return `${s}s`;
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m`;
  return `${Math.floor(s / 86400)}d ${Math.floor((s % 86400) / 3600)}h`;
}
const mb = (kb) => (kb == null ? "—" : kb >= 1048576 ? `${(kb / 1048576).toFixed(1)} GB` : `${(kb / 1024).toFixed(kb < 10240 ? 1 : 0)} MB`);
const clock = (t) => new Date(t * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
const stamp = (t) => new Date(t * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", second: "2-digit" });
const pct = (a, b) => (b ? Math.round((a / b) * 100) : 0);

function devState(d) {
  if (d.revoked) return "revoked";
  if (!d.online) return "offline";
  if (d.problems && d.problems.length) return "problem";
  return "online";
}
const STATE_LABEL = { online: "Online", problem: "Degraded", offline: "Offline", revoked: "Revoked" };
const statusHtml = (s) => `<span class="status ${s}"><i></i>${STATE_LABEL[s]}</span>`;

// ---------- API ----------
class AuthError extends Error {}
async function api(method, path, body) {
  const opt = { method, credentials: "same-origin", headers: { "X-Edgeslot-Panel": "1" } };
  if (body !== undefined) {
    opt.headers["Content-Type"] = "application/json";
    opt.body = JSON.stringify(body);
  }
  const r = await fetch(`/api/v1${path}`, opt);
  if (r.status === 401) throw new AuthError("unauthorized");
  const text = await r.text();
  const data = text ? JSON.parse(text) : null;
  if (!r.ok) {
    const err = new Error((data && data.error && data.error.message) || `HTTP ${r.status}`);
    err.code = data && data.error && data.error.code;
    throw err;
  }
  return data;
}

function toast(msg) {
  const t = $("#toast");
  t.textContent = msg;
  t.classList.add("on");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => t.classList.remove("on"), 2600);
}

async function copy(text) {
  try {
    await navigator.clipboard.writeText(text);
    toast("Copied to clipboard");
  } catch {
    toast("Copy failed: select the text instead");
  }
}

// Bars get their widths after the markup is in place (no inline styles).
function applyWidths(root) {
  $$("[data-w]", root).forEach((e) => (e.style.width = `${e.dataset.w}%`));
}

// ---------- theme ----------
function setTheme(t) {
  document.documentElement.dataset.theme = t;
  localStorage.setItem("esf-theme", t);
}
setTheme(localStorage.getItem("esf-theme") || "dark");

// ---------- state ----------
// Preview key suffixes and the units they stand for (longest first).
const LIVE_UNITS = [
  ["_kwh", "kWh"], ["_wh", "Wh"], ["_kw", "kW"], ["_w", "W"], ["_kva", "kVA"], ["_kvar", "kvar"], ["_v", "V"], ["_a", "A"],
  ["_hz", "Hz"], ["_pct", "%"], ["_c", "°C"], ["_bar", "bar"], ["_m3", "m³"], ["_rpm", "rpm"], ["_pf", "PF"],
];
// energy_kwh → "Energy" (the unit comes from liveUnit).
function liveLabel(k) {
  const u = liveUnit(k);
  const label = (u ? k.slice(0, -u[0].length) : k).replace(/[_.-]+/g, " ").trim();
  return label.charAt(0).toUpperCase() + label.slice(1);
}
function liveUnit(k) {
  return LIVE_UNITS.filter(([x]) => k.endsWith(x) && k.length > x.length).sort((a, b) => b[0].length - a[0].length)[0];
}

// The device list draws at most this many rows.
// The device page asks the server for one page at a time (faz-22/03).
const PAGE = 100;
const S = { info: null, summary: null, names: {}, refreshed: 0, timer: null, filter: { q: "", state: "all", page: 0 } };
// The panel's state buttons as the server names them.
const STATE_Q = { all: "active", online: "healthy", problem: "degraded", offline: "offline", revoked: "revoked" };
const selStr = (sel) => Object.entries(sel).map(([k, v]) => `${k}=${v}`).join(",");

// ---------- login ----------
function renderLogin(msg, mode) {
  clearInterval(S.timer);
  delete document.documentElement.dataset.role;
  const tok = mode === "token";
  $("#app").className = "";
  $("#app").innerHTML = `
    <div class="login">
      <form class="card login-card" id="login">
        <div class="brand">${LOGO}<div><div class="brand-name">Edgeslot Fleet</div><div class="brand-sub">Device management</div></div></div>
        <h1>Sign in</h1>
        ${
          tok
            ? `<p>Use an API token. Make one on the server with<br><span class="mono">edgeslot-fleet admin token</span>.</p>
        <div class="field"><label for="tok">API token</label>
          <input class="input mono" id="tok" type="password" autocomplete="current-password" placeholder="esf_…" required></div>`
            : `<p>Your account was made by an administrator, or on the server with <span class="mono">edgeslot-fleet admin user</span>.</p>
        <div class="field"><label for="usr">User name</label>
          <input class="input" id="usr" autocomplete="username" autocapitalize="none" spellcheck="false" required></div>
        <div class="field"><label for="pw">Password</label>
          <input class="input" id="pw" type="password" autocomplete="current-password" required></div>
        <div class="field" id="code-f" hidden><label for="code">Code from your authenticator app</label>
          <input class="input mono" id="code" inputmode="numeric" autocomplete="one-time-code" placeholder="123456 or a recovery code">
          <span class="hint">Lost the phone? Use one of your recovery codes.</span></div>`
        }
        <button class="btn primary" type="submit">Sign in</button>
        <div id="sso" hidden><div class="or"><span>or</span></div><a class="btn" id="sso-go" href="/api/v1/oidc/start"></a></div>
        <div class="err" id="err">${h(msg || "")}</div>
        <button class="linkish" type="button" id="mode">${tok ? "Sign in with a user name instead" : "Use an API token instead"}</button>
      </form>
    </div>`;
  (tok ? $("#tok") : $("#usr")).focus();
  $("#mode").addEventListener("click", () => renderLogin("", tok ? "user" : "token"));
  ssoButton();
  $("#login").addEventListener("submit", async (e) => {
    e.preventDefault();
    try {
      const code = !tok && !$("#code-f").hidden ? $("#code").value.trim() : "";
      await api("POST", "/session", tok ? { token: $("#tok").value } : { user: $("#usr").value, password: $("#pw").value, ...(code ? { code } : {}) });
      start();
    } catch (err) {
      if (err.code === "totp_required") {
        $("#code-f").hidden = false;
        $("#code").focus();
        $("#err").textContent = "";
        return;
      }
      const codeShown = !tok && !$("#code-f").hidden;
      $("#err").textContent = err instanceof AuthError ? (tok ? "That token is not valid." : codeShown ? "Wrong password or code." : "Wrong user name or password.") : err.message;
    }
  });
}

// Single sign-on (faz-30/04): a button when the server has a provider.
async function ssoButton() {
  if (S.sso === undefined) {
    try {
      S.sso = await (await fetch("/api/v1/sso", { credentials: "same-origin" })).json();
    } catch (_) {
      S.sso = null;
    }
  }
  if (!S.sso || !S.sso.enabled || !$("#sso")) return;
  $("#sso-go").innerHTML = `${icon("key")} Sign in with ${h(S.sso.label)}`;
  $("#sso").hidden = false;
}

// ---------- shell ----------
const NAV = [
  ["#/", "Overview", "grid"],
  ["#/devices", "Devices", "chip"],
  ["#/sites", "Sites", "pin"],
  ["#/groups", "Groups", "tag"],
  ["#/releases", "Releases", "box"],
  ["#/rollouts", "Rollouts", "rocket"],
  ["#/configs", "Configuration", "sliders"],
  ["#/actions", "Actions", "restart"],
  ["#/enroll", "Enrollment", "key"],
  ["#/alerts", "Alerts", "bell"],
  ["#/activity", "Activity", "pulse"],
  ["#/users", "Users & access", "user", "admin"],
];
const ROLE_LABEL = { viewer: "Viewer", operator: "Operator", admin: "Admin" };
const role = () => (S.info && S.info.role) || "viewer";
// Label scopes (faz-29/03): `site=izmir,ring=a` <-> {site: "izmir", ring: "a"}.
const scopeText = (sc) => Object.entries(sc || {}).map(([k, v]) => `${k}=${v}`).join(",");
const scoped = () => !!(S.info && S.info.scope && Object.keys(S.info.scope).length);
// A scoped account sees its own history when the server counts by the one
// label its scope names (serve --history-by, faz-30/01).
const ownHistory = () => scoped() && !!S.info.history_by && Object.keys(S.info.scope).length === 1 && Object.keys(S.info.scope)[0] === S.info.history_by;
function parseScope(t) {
  const out = {};
  for (const kv of (t || "").split(",").map((x) => x.trim()).filter(Boolean)) {
    const [k, v] = kv.split("=").map((x) => (x || "").trim());
    if (!k || !v) throw new Error(`Scope "${kv}": label=value`);
    out[k] = v;
  }
  return out;
}
// Pages that need the whole fleet: not shown to a scoped account.
const WHOLE_FLEET = new Set(["#/enroll"]);

function renderShell() {
  const name = (S.info && S.info.operator) || "operator";
  document.documentElement.dataset.role = role();
  $("#app").className = "";
  $("#app").innerHTML = `
    <div class="shell">
      <aside class="side">
        <div class="brand">${LOGO}<div><div class="brand-name">Edgeslot Fleet</div><div class="brand-sub">v${h(S.info ? S.info.version : "")}</div></div></div>
        <nav class="nav" id="nav">
          <div class="nav-label">Fleet</div>
          ${NAV.filter((n) => (!n[3] || n[3] === role()) && !(scoped() && WHOLE_FLEET.has(n[0])) && !(n[0] === "#/sites" && scoped() && !ownHistory())).map(([href, label, ic]) => `<a href="${href}" data-route="${href}">${icon(ic)}<span>${label}</span><span class="count" data-count="${href}"></span></a>`).join("")}
        </nav>
        <div class="side-foot">
          <a class="who" href="#/account" title="Your account"><div class="avatar">${h(name.slice(0, 2).toUpperCase())}</div>
            <div><div class="who-name">${h(name)}</div><div class="faint">${ROLE_LABEL[role()]}${S.info && S.info.user === false ? " · API token" : ""}</div>${scoped() ? `<div class="scope-chip" title="You see and change only devices with these labels">${icon("tag")}${h(scopeText(S.info.scope))}</div>` : ""}</div></a>
          <div class="side-actions">
            <button class="btn ghost" id="theme" title="Switch theme">${icon(document.documentElement.dataset.theme === "dark" ? "sun" : "moon")}<span>Theme</span></button>
            <button class="btn ghost" id="logout" title="Sign out">${icon("out")}<span>Sign out</span></button>
          </div>
        </div>
      </aside>
      <div class="main">
        <header class="top">
          <div class="crumbs" id="crumbs"></div>
          <a class="alert-badge appr" id="appr-badge" href="#/approvals" hidden>${icon("shield")}<span id="appr-n"></span></a>
          <a class="alert-badge" id="alert-badge" href="#/alerts" hidden>${icon("bell")}<span id="alert-n"></span></a>
          <div class="live" id="live"><span class="live-dot"></span><span id="live-text">Live</span></div>
        </header>
        ${S.info && S.info.demo ? `<div class="demo-banner">${icon("alert")}<span id="demo-text">${demoText()}</span></div>` : ""}
        <main class="content" id="view"></main>
      </div>
    </div>`;
  $("#theme").addEventListener("click", () => {
    setTheme(document.documentElement.dataset.theme === "dark" ? "light" : "dark");
    renderShell();
    route();
  });
  $("#logout").addEventListener("click", async () => {
    await api("DELETE", "/session").catch(() => {});
    localStorage.removeItem("es_sso");
    renderLogin();
  });
}

function setNav(active, crumbs) {
  $$("#nav a").forEach((a) => a.classList.toggle("on", a.dataset.route === active));
  $("#crumbs").innerHTML = crumbs;
  if (S.summary) {
    const c = $('[data-count="#/devices"]');
    if (c) c.textContent = S.summary.devices;
  }
}

function setLive() {
  const el = $("#live");
  if (!el) return;
  const age = Math.floor((Date.now() - S.refreshed) / 1000);
  el.classList.toggle("stale", age > 15);
  $("#live-text").textContent = age > 15 ? `Updated ${age}s ago` : "Live";
}

function showAlertCount(n) {
  const b = $("#alert-badge");
  if (!b) return;
  b.hidden = !n;
  $("#alert-n").textContent = `${n} open alert${n === 1 ? "" : "s"}`;
  const c = $('[data-count="#/alerts"]');
  if (c) {
    c.textContent = n || "";
    c.classList.toggle("hot", n > 0);
  }
}

// Proposals waiting for an admin (faz-28/03).
function showApprovalCount(n) {
  const b = $("#appr-badge");
  if (!b) return;
  b.hidden = !n;
  $("#appr-n").textContent = `${n} awaiting approval`;
}

// ---------- router ----------
let current = null;
function route() {
  const hash = location.hash || "#/";
  const parts = hash.slice(2).split("/");
  let view;
  if (parts[0] === "devices" && parts[1]) view = deviceView(decodeURIComponent(parts[1]));
  else if (parts[0] === "devices") view = devicesView();
  else if (parts[0] === "enroll") view = enrollView();
  else if (parts[0] === "sites" && parts[1] === "report") view = siteReportView(parts[2] ? decodeURIComponent(parts[2]) : "");
  else if (parts[0] === "sites") view = sitesView();
  else if (parts[0] === "groups") view = groupsView();
  else if (parts[0] === "releases") view = releasesView();
  else if (parts[0] === "rollouts" && parts[1] === "new") view = newRolloutView();
  else if (parts[0] === "rollouts" && parts[1]) view = rolloutView(decodeURIComponent(parts[1]));
  else if (parts[0] === "rollouts") view = rolloutsView();
  else if (parts[0] === "configs" && parts[1] === "new") view = newConfigView();
  else if (parts[0] === "configs" && parts[1]) view = configView(decodeURIComponent(parts[1]));
  else if (parts[0] === "configs") view = configsView();
  else if (parts[0] === "actions" && parts[1]) view = bulkView(decodeURIComponent(parts[1]));
  else if (parts[0] === "actions") view = bulksView();
  else if (parts[0] === "approvals") view = approvalsView();
  else if (parts[0] === "activity") view = activityView();
  else if (parts[0] === "alerts") view = alertsView();
  else if (parts[0] === "users" && role() === "admin") view = usersView();
  else if (parts[0] === "account") view = accountView();
  else view = overviewView();
  // `serve --require-2fa`: a user without a second factor sets one up first.
  if (gated()) view = accountView();
  current = view;
  view.mount($("#view"));
  refresh();
}

// A user who must set up two-factor sign-in before anything else.
const gated = () => !!(S.info && S.info.require_2fa && S.info.user && !S.info.totp);

async function refresh() {
  try {
    if (gated()) {
      S.info = await api("GET", "/info");
      if (current && current.update) await current.update();
      return;
    }
    const [info, summary] = await Promise.all([api("GET", "/info"), api("GET", "/summary")]);
    S.info = info;
    S.summary = summary;
    serverSkew = info.time - Math.floor(Date.now() / 1000);
    if (current && current.update) await current.update();
    S.refreshed = Date.now();
    setLive();
    const c = $('[data-count="#/devices"]');
    if (c) c.textContent = summary.devices;
    showAlertCount(summary.alerts_open || 0);
    showApprovalCount(summary.approvals_pending || 0);
    const dt = $("#demo-text");
    if (dt) dt.innerHTML = demoText();
  } catch (e) {
    // A request still running when the user signed out must not reset the form.
    if (e instanceof AuthError) {
      if ($("#view") && !ssoAgain()) renderLogin("Your session ended. Sign in again.");
    } else setLive();
  }
}

// The demo banner: what the story is showing, or what demo mode means.
function demoText() {
  const st = S.info && S.info.story;
  if (!st) return "Demo mode: the devices, their history and their events are simulated by this server.";
  const next = st.next ? `<span class="story-next">Next in ${st.next_in} s: ${h(st.next)}</span>` : "";
  return `<b>Story ${st.chapter}/${st.chapters}</b><span>${h(st.title)}</span>${next}`;
}

// ---------- charts ----------
// One measure over time (a device's metrics): a line with a light area, or
// bars per interval; gaps where the device sent nothing; crosshair and
// tooltip on hover.
function seriesChart(el, pts, o) {
  if (!pts.length) {
    el.innerHTML = `<div class="empty">${h(o.empty || "No heartbeats in this period.")}</div>`;
    return;
  }
  const W = Math.max(280, el.clientWidth || 520);
  const H = 200,
    L = 56,
    R = 12,
    T = 10,
    B = 24;
  const t1 = Math.max(nowS(), pts[pts.length - 1].time + o.step),
    t0 = t1 - o.span;
  const vals = pts.map((p) => p[o.key]);
  const nice = (v) => {
    const e = Math.pow(10, Math.floor(Math.log10(v)));
    const f = v / e;
    return (f <= 1 ? 1 : f <= 2 ? 2 : f <= 5 ? 5 : 10) * e;
  };
  // From zero, or (o.fit: a meter's kWh, a temperature) around the data.
  let bottom = 0,
    top,
    stepY;
  if (o.fit) {
    const lo = Math.min(...vals),
      hi = Math.max(...vals);
    stepY = nice((hi - lo || Math.abs(hi) / 100 || 1) / 4);
    bottom = Math.floor(lo / stepY) * stepY;
    top = Math.max(Math.ceil(hi / stepY) * stepY, bottom + stepY);
  } else {
    const max = Math.max(...vals, o.ints ? 4 : 1);
    stepY = o.ints ? Math.max(1, Math.ceil(nice(max / 4))) : nice(max / 4);
    top = Math.ceil(max / stepY) * stepY;
  }
  const x = (t) => L + ((t - t0) / (t1 - t0)) * (W - L - R);
  const y = (v) => T + (1 - (v - bottom) / (top - bottom)) * (H - T - B);
  let grid = "";
  for (let k = 0; bottom + k * stepY <= top + stepY * 1e-6; k++) {
    const v = bottom + k * stepY;
    grid += `<line class="${k ? "gridline" : "baseline"}" x1="${L}" x2="${W - R}" y1="${y(v)}" y2="${y(v)}"/>`;
    grid += `<text class="tick" x="${L - 8}" y="${y(v) + 4}" text-anchor="end">${v || o.fit ? (o.tick || o.fmt)(v) : "0"}</text>`;
  }
  for (let i = 0; i <= 4; i++) {
    const t = t0 + ((t1 - t0) * i) / 4;
    grid += `<text class="tick" x="${x(t)}" y="${H - 6}" text-anchor="${i === 0 ? "start" : i === 4 ? "end" : "middle"}">${clock(t)}</text>`;
  }
  let marks = "";
  if (o.kind === "line") {
    // Runs of consecutive points: a missing interval breaks the line.
    const runs = [];
    pts.forEach((p, i) => {
      if (!i || p.time - pts[i - 1].time > (o.gap || o.step * 1.5)) runs.push([]);
      runs[runs.length - 1].push(p);
    });
    for (const r of runs) {
      const xs = r.map((p) => x(p.time + o.step / 2));
      const line = r.map((p, i) => `${i ? "L" : "M"}${xs[i].toFixed(1)},${y(p[o.key]).toFixed(1)}`).join("");
      marks += `<path class="area1" d="${line}L${xs[xs.length - 1].toFixed(1)},${y(bottom)}L${xs[0].toFixed(1)},${y(bottom)}Z"/>`;
      marks += r.length > 1 ? `<path class="line l1" d="${line}"/>` : `<circle class="dot d1" r="3" cx="${xs[0]}" cy="${y(r[0][o.key])}"/>`;
    }
  } else {
    const bw = Math.max(1, ((W - L - R) * o.step) / o.span - 2);
    for (const p of pts) {
      const v = p[o.key];
      if (!v) continue;
      const bx = x(p.time) + 1,
        by = y(v),
        rr = Math.min(4, bw / 2, y(0) - by);
      // Rounded at the data end, square on the baseline.
      marks += `<path class="mbar" d="M${bx},${y(0)}V${by + rr}Q${bx},${by} ${bx + rr},${by}H${bx + bw - rr}Q${bx + bw},${by} ${bx + bw},${by + rr}V${y(0)}Z"/>`;
    }
  }
  el.innerHTML = `
    <svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${h(o.label)} over time">
      ${grid}${marks}
      <g class="hover" visibility="hidden"><line class="cross" y1="${T}" y2="${H - B}"/><circle class="dot d1" r="4.5"/></g>
      <rect x="${L}" y="${T}" width="${W - L - R}" height="${H - T - B}" fill="transparent" class="hit"/>
    </svg>`;
  const svg = $("svg", el),
    g = $(".hover", el),
    tip = $("#tip");
  $(".hit", el).addEventListener("mousemove", (ev) => {
    const r = svg.getBoundingClientRect();
    const t = t0 + ((((ev.clientX - r.left) / r.width) * W - L) / (W - L - R)) * (t1 - t0);
    let best = pts[0];
    for (const p of pts) if (Math.abs(p.time + o.step / 2 - t) < Math.abs(best.time + o.step / 2 - t)) best = p;
    const cx = x(best.time + o.step / 2);
    g.setAttribute("visibility", "visible");
    $("line", g).setAttribute("x1", cx);
    $("line", g).setAttribute("x2", cx);
    $("circle", g).setAttribute("cx", cx);
    $("circle", g).setAttribute("cy", y(best[o.key]));
    tip.innerHTML = `<div class="t-h">${stamp(best.time)}</div>
      <div class="t-r"><i class="c1"></i>${h(o.label)}<b>${o.fmt(best[o.key])}</b></div>${
        best.running === undefined ? "" : `<div class="t-r"><i></i>Plugins running<b>${best.running}${best.problems ? ` · ${best.problems} failing` : ""}</b></div>`
      }`;
    tip.classList.add("on");
    tip.style.left = `${Math.min(ev.clientX + 14, window.innerWidth - 220)}px`;
    tip.style.top = `${ev.clientY + 14}px`;
  });
  $(".hit", el).addEventListener("mouseleave", () => {
    g.setAttribute("visibility", "hidden");
    tip.classList.remove("on");
  });
}

// The device list's memory trend: the last hour as a small line.
function spark(vals) {
  if (!vals || vals.length < 2) return "";
  const W = 64,
    H = 18;
  const lo = Math.min(...vals),
    hi = Math.max(...vals);
  const span = hi - lo || 1;
  const pts = vals.map((v, i) => `${((i / (vals.length - 1)) * W).toFixed(1)},${(H - 2 - ((v - lo) / span) * (H - 4)).toFixed(1)}`).join(" ");
  return `<svg class="spark" viewBox="0 0 ${W} ${H}" aria-hidden="true"><polyline points="${pts}"/></svg>`;
}
function healthBar(s) {
  const healthy = Math.max(0, s.online - s.problem_devices_online);
  const parts = [
    ["good", healthy, "Healthy"],
    ["warn", s.problem_devices_online, "Degraded"],
    ["bad", s.offline, "Offline"],
  ];
  const total = s.devices || 1;
  return `
    <div class="seg" role="img" aria-label="${parts.map((p) => `${p[2]} ${p[1]}`).join(", ")}">
      ${parts.map(([k, v]) => (v ? `<span class="s-${k}" data-w="${(v / total) * 100}"></span>` : "")).join("")}
    </div>
    <div class="legend">
      ${parts.map(([k, v, l]) => `<div><span class="k"><i class="i-${k}"></i>${l}</span><span class="v num">${v}</span><span class="faint">${pct(v, s.devices)}%</span></div>`).join("")}
    </div>`;
}

function meterList(map, total, empty) {
  const rows = Object.entries(map || {}).sort((a, b) => b[1] - a[1]);
  if (!rows.length) return `<div class="empty">${empty}</div>`;
  const top = rows.slice(0, 6);
  const rest = rows.slice(6).reduce((a, r) => a + r[1], 0);
  if (rest) top.push(["Other", rest]);
  return `<div class="meters">${top
    .map(
      ([k, v]) => `<div class="meter-row"><span class="meter-name mono" title="${h(k)}">${h(k || "unknown")}</span>
      <div class="meter-track"><div class="meter-fill" data-w="${(v / (total || 1)) * 100}"></div></div>
      <span class="meter-val num"><b>${v}</b> · ${pct(v, total)}%</span></div>`,
    )
    .join("")}</div>`;
}

// Line chart of online and degraded device counts; one axis (devices).
function lineChart(el, samples) {
  if (!samples.length) {
    el.innerHTML = `<div class="empty">History appears after the first minute.</div>`;
    return;
  }
  const W = Math.max(320, el.clientWidth || 640);
  const H = 320,
    L = 36,
    R = 72,
    T = 10,
    B = 26;
  const t0 = samples[0].time,
    t1 = Math.max(samples[samples.length - 1].time, t0 + 60);
  const maxY = Math.max(4, ...samples.map((s) => s.devices));
  const step = maxY <= 5 ? 1 : Math.ceil(maxY / 4 / 5) * 5 || 1;
  const top = Math.ceil(maxY / step) * step;
  const x = (t) => L + ((t - t0) / (t1 - t0)) * (W - L - R);
  const y = (v) => T + (1 - v / top) * (H - T - B);
  const path = (k) => samples.map((s, i) => `${i ? "L" : "M"}${x(s.time).toFixed(1)},${y(s[k]).toFixed(1)}`).join("");
  const area =
    `M${x(samples[0].time)},${y(0)}` + samples.map((s) => `L${x(s.time).toFixed(1)},${y(s.online).toFixed(1)}`).join("") + `L${x(samples[samples.length - 1].time)},${y(0)}Z`;
  let grid = "";
  for (let v = 0; v <= top; v += step) {
    grid += `<line class="${v ? "gridline" : "baseline"}" x1="${L}" x2="${W - R}" y1="${y(v)}" y2="${y(v)}"/>`;
    grid += `<text class="tick" x="${L - 8}" y="${y(v) + 4}" text-anchor="end">${v}</text>`;
  }
  const ticks = 5;
  for (let i = 0; i <= ticks; i++) {
    const t = t0 + ((t1 - t0) * i) / ticks;
    grid += `<text class="tick" x="${x(t)}" y="${H - 6}" text-anchor="${i === 0 ? "start" : i === ticks ? "end" : "middle"}">${clock(t)}</text>`;
  }
  const last = samples[samples.length - 1];
  let ly1 = y(last.online),
    ly2 = y(last.problems);
  if (Math.abs(ly1 - ly2) < 14) {
    if (ly1 <= ly2) ly2 = ly1 + 14;
    else ly1 = ly2 + 14;
  }
  el.innerHTML = `
    <svg viewBox="0 0 ${W} ${H}" role="img" aria-label="Online and degraded devices over time">
      ${grid}
      <path class="area1" d="${area}"/>
      <path class="line l1" d="${path("online")}"/>
      <path class="line l2" d="${path("problems")}"/>
      <text class="end-label" x="${W - R + 8}" y="${ly1 + 4}">${last.online} online</text>
      <text class="end-label" x="${W - R + 8}" y="${ly2 + 4}">${last.problems} degraded</text>
      <g class="hover" visibility="hidden">
        <line class="cross" y1="${T}" y2="${H - B}"/>
        <circle class="dot d1" r="4.5"/><circle class="dot d2" r="4.5"/>
      </g>
      <rect x="${L}" y="${T}" width="${W - L - R}" height="${H - T - B}" fill="transparent" class="hit"/>
    </svg>`;
  const svg = $("svg", el),
    g = $(".hover", el),
    tip = $("#tip");
  $(".hit", el).addEventListener("mousemove", (ev) => {
    const r = svg.getBoundingClientRect();
    const px = ((ev.clientX - r.left) / r.width) * W;
    const t = t0 + ((px - L) / (W - L - R)) * (t1 - t0);
    let best = samples[0];
    for (const s of samples) if (Math.abs(s.time - t) < Math.abs(best.time - t)) best = s;
    g.setAttribute("visibility", "visible");
    $("line", g).setAttribute("x1", x(best.time));
    $("line", g).setAttribute("x2", x(best.time));
    $(".d1", g).setAttribute("cx", x(best.time));
    $(".d1", g).setAttribute("cy", y(best.online));
    $(".d2", g).setAttribute("cx", x(best.time));
    $(".d2", g).setAttribute("cy", y(best.problems));
    tip.innerHTML = `<div class="t-h">${stamp(best.time)}</div>
      <div class="t-r"><i class="c1"></i>Online<b>${best.online} / ${best.devices}</b></div>
      <div class="t-r"><i class="c2"></i>Degraded<b>${best.problems}</b></div>`;
    tip.classList.add("on");
    const tx = Math.min(ev.clientX + 14, window.innerWidth - 200);
    tip.style.left = `${tx}px`;
    tip.style.top = `${ev.clientY + 14}px`;
  });
  $(".hit", el).addEventListener("mouseleave", () => {
    g.setAttribute("visibility", "hidden");
    tip.classList.remove("on");
  });
}

// ---------- events ----------
function evClass(kind) {
  if (kind === "alert.open" || kind === "alert.failed" || kind === "access.denied" || kind === "session.failed") return "bad";
  if (kind === "alert.resolved") return "good";
  if (kind.startsWith("alert.")) return "accent";
  if (/rollout\.(halted|device_failed|rollback)/.test(kind)) return "bad";
  if (kind === "rollout.done") return "good";
  if (kind === "config.halted") return "bad";
  if (kind === "config.paused") return "warn";
  if (kind === "config.rollback" || kind === "config.delete") return "warn";
  if (kind.startsWith("config.")) return "accent";
  if (kind.startsWith("rollout.")) return "accent";
  if (kind === "action.failed") return "bad";
  if (kind === "action.done") return "good";
  if (kind.startsWith("action.")) return "accent";
  if (/offline|problem|revoke|delete/.test(kind)) return kind === "device.offline" || kind === "device.revoke" ? "bad" : "warn";
  if (/online|recovered/.test(kind)) return "good";
  if (/enroll|version/.test(kind)) return "accent";
  return "";
}
function evIcon(kind) {
  if (kind === "alert.resolved") return "check";
  if (kind.startsWith("alert.")) return "bell";
  if (kind === "device.offline") return "down";
  if (kind === "device.online") return "up";
  if (kind.startsWith("plugin.problem")) return "alert";
  if (kind === "plugin.recovered") return "check";
  if (kind.startsWith("enroll") || kind === "device.enroll") return "key";
  if (kind === "device.revoke") return "ban";
  if (kind.startsWith("token") || kind.startsWith("session")) return "user";
  if (kind === "device.version") return "box";
  if (kind === "server.start") return "server";
  if (kind === "rollout.halted" || kind === "rollout.rollback") return "back";
  if (kind === "rollout.device_failed") return "alert";
  if (kind === "rollout.done") return "check";
  if (kind.startsWith("rollout.")) return "rocket";
  if (kind === "config.rollback") return "back";
  if (kind.startsWith("config.")) return "sliders";
  if (kind.startsWith("action.")) return "restart";
  return "pulse";
}
function timeline(events, devName) {
  if (!events.length) return `<div class="empty">No activity yet.</div>`;
  return `<div class="timeline">${events
    .map((e) => {
      const dev = e.device
        ? `<a class="mono" href="#/devices/${h(e.device)}">${h(e.device_name || devName(e.device))}</a> · `
        : e.device_count
          ? `${e.device_count} device${e.device_count === 1 ? "" : "s"} · `
          : "";
      const who = e.actor ? ` · by ${h(e.actor)}` : "";
      const per = e.change_count ? ` · ${e.change_count} change${e.change_count === 1 ? "" : "s"} recorded` : "";
      // An import's row for this device (faz-32/03): key: before → after.
      const change = e.change
        ? `<div class="ev-change">${Object.entries(e.change)
            .map(([k, [a, b]]) => `<span class="mono"><b>${h(k)}</b>: ${a == null ? '<i class="faint">unset</i>' : h(a)} → ${b == null ? '<i class="faint">removed</i>' : h(b)}</span>`)
            .join("")}</div>`
        : "";
      return `<div class="ev"><div class="ev-ic ${evClass(e.kind)}">${icon(evIcon(e.kind))}</div>
        <div class="ev-msg"><div>${h(e.message)}</div>${change}<div class="k">${dev}${h(e.kind)}${per}${who}</div></div>
        <div class="ev-time" title="${stamp(e.time)}">${ago(e.time)}</div></div>`;
    })
    .join("")}</div>`;
}
// Names the panel has seen (device pages, rollouts, the activity picker);
// event and alert lists carry their own.
const nameOf = (id) => S.names[id] || id;

// ---------- overview ----------
// What changed in the last 24 hours: rollouts, automatic rollbacks,
// configuration changes and alerts.
function dayStats(d) {
  const n = (v) => v || 0;
  const rows = [
    ["rocket", "Rollouts", n(d.rollouts), `${n(d.completed)} completed`],
    ["undo", "Rolled back automatically", n(d.rolled_back), "halted by failures"],
    ["sliders", "Configuration changes", n(d.config_changes), `${n(d.config_rollbacks)} rolled back`],
    ["bell", "Alerts", n(d.alerts), "opened"],
  ];
  return `<div class="day">${rows
    .map(([ic, label, v, foot]) => `<div class="day-row">${icon(ic)}<span class="day-label">${label}<small>${foot}</small></span><b class="num">${v}</b></div>`)
    .join("")}</div>`;
}

function overviewView() {
  return {
    mount(el) {
      setNav("#/", "<b>Overview</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Fleet overview</h1><p id="ov-sub">Loading…</p></div>
          <a class="btn primary" href="#/enroll">${icon("plus")}Add devices</a></div>
        <div class="grid g-4" id="tiles"></div>
        <div class="grid g-3 mt">
          <section class="card"><div class="card-h"><h2>Devices online</h2><span class="sub" id="hist-span"></span>
            <div class="right chart-legend"><span><i class="c1"></i>Online</span><span><i class="c2"></i>Degraded</span></div></div>
            <div class="card-b chart" id="hist"></div></section>
          <div class="grid stack">
            <section class="card"><div class="card-h"><h2>Fleet health</h2></div><div class="card-b" id="health"></div></section>
            <section class="card"><div class="card-h"><h2>Needs attention</h2><a class="right btn ghost" href="#/devices">All devices</a></div>
              <div class="card-b" id="attention"></div></section>
          </div>
        </div>
        <div class="grid g-3 mt start">
          <section class="card"><div class="card-h"><h2>Recent activity</h2><a class="right btn ghost" href="#/activity">View all</a></div>
            <div class="card-b" id="ov-events"></div></section>
          <div class="grid start">
            <section class="card"><div class="card-h"><h2>Last 24 hours</h2><a class="right btn ghost" href="#/rollouts">Rollouts</a></div><div class="card-b" id="day"></div></section>
            <section class="card"><div class="card-h"><h2>Runtime versions</h2></div><div class="card-b" id="versions"></div></section>
            <section class="card"><div class="card-h"><h2>Agent versions</h2></div><div class="card-b" id="agents"></div></section>
            <section class="card"><div class="card-h"><h2>Architectures</h2></div><div class="card-b" id="arches"></div></section>
          </div>
        </div>`;
    },
    async update() {
      // Only what needs attention, not the device list: a few KB with
      // 10 000 devices.
      const [attn, hist, ev] = await Promise.all([api("GET", "/devices?state=attention&sort=status&limit=5"), scoped() && !ownHistory() ? { samples: [] } : api("GET", "/history"), api("GET", "/events?limit=8")]);
      const s = S.summary;
      s.problem_devices_online = s.degraded || 0;
      const onlinePct = pct(s.online, s.devices);
      const plugins = s.plugins_online || 0;
      $("#ov-sub").textContent = s.devices
        ? `${s.devices} devices · ${Object.keys(s.versions).length} runtime version${Object.keys(s.versions).length === 1 ? "" : "s"} · ${Object.keys(s.arches).length} architecture${Object.keys(s.arches).length === 1 ? "" : "s"}`
        : "No devices yet: create an enrollment token to add the first one.";
      $("#tiles").innerHTML = [
        ["chip", "Devices", s.devices, "", s.revoked ? `${s.revoked} revoked not counted` : "enrolled and active", ""],
        ["pulse", "Online", onlinePct, "%", `${s.online} of ${s.devices} reporting`, s.devices && s.online === s.devices ? "good" : s.offline ? "bad" : ""],
        ["alert", "Needs attention", s.problem_devices_online + s.offline, "", `${s.problem_devices_online} degraded · ${s.offline} offline`, s.problem_devices_online + s.offline ? "bad" : "good"],
        ["box", "Plugins running", plugins, "", `on ${s.online} online devices`, ""],
      ]
        .map(
          ([ic, label, v, unit, foot, cls]) => `<section class="card tile">
          <div class="tile-label">${icon(ic)}${label}</div>
          <div class="tile-value num">${v}<small>${unit}</small></div>
          <div class="tile-foot ${cls}">${foot}</div></section>`,
        )
        .join("");
      $("#health").innerHTML = s.devices ? healthBar(s) : `<div class="empty">No devices yet.</div>`;
      const att = attn.devices;
      $("#attention").innerHTML = attn.total
        ? `<div class="att">${att
            .map((d) => {
              const st = devState(d);
              const why = st === "offline" ? `no heartbeat since ${ago(d.last_seen)}` : `${d.problems.join(", ")} not running`;
              return `<a class="att-row" href="#/devices/${h(d.id)}">${statusHtml(st)}<span class="dname">${h(d.name)}</span><span class="muted att-why">${h(why)}</span></a>`;
            })
            .join("")}${attn.total > att.length ? `<div class="faint">and ${attn.total - att.length} more</div>` : ""}</div>`
        : `<div class="att-ok">${icon("check")}Every device is online and healthy.</div>`;
      if (hist.samples.length > 1) {
        const span = hist.samples[hist.samples.length - 1].time - hist.samples[0].time;
        $("#hist-span").textContent = span >= 3600 ? `last ${Math.round(span / 3600)} h` : `last ${Math.max(1, Math.round(span / 60))} min`;
      }
      $("#day").innerHTML = dayStats(s.last_24h || {});
      $("#versions").innerHTML = meterList(s.versions, s.devices, "No devices yet.");
      $("#agents").innerHTML = meterList(s.agents, s.devices, "No devices yet.");
      $("#arches").innerHTML = meterList(s.arches, s.devices, "No devices yet.");
      $("#ov-events").innerHTML = timeline(ev.events, nameOf);
      applyWidths($("#view"));
      if (scoped() && !ownHistory()) $("#hist").innerHTML = `<div class="empty">The fleet-wide history is not shown to an account limited to ${h(scopeText(S.info.scope))}.</div>`;
      else if (scoped() && !hist.samples.length) $("#hist").innerHTML = `<div class="empty">No history of ${h(scopeText(S.info.scope))} yet: it is sampled every ${hist.every || 30} s.</div>`;
      else lineChart($("#hist"), hist.samples);
    },
  };
}

// ---------- devices ----------
function devicesView() {
  return {
    mount(el) {
      setNav("#/devices", "<b>Devices</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Devices</h1><p>Every board running the Edgeslot agent and reporting to this server.</p></div>
          <div class="hero-acts"><button class="btn" id="bulk-go" type="button" title="Restart a plugin on every device the label filter picks">${icon("restart")}Bulk action</button>
          <a class="btn primary" href="#/enroll">${icon("plus")}Add devices</a></div></div>
        <div class="toolbar">
          <label class="search">${icon("search")}<input id="q" placeholder="Name, id or label (site=izmir)" value="${h(S.filter.q)}"></label>
          <div class="seg-ctl" id="states"></div>
        </div>
        <section class="card table-wrap"><table>
          <thead><tr><th>Status</th><th>Device</th><th>Runtime</th><th>Channel</th><th>Plugins</th><th class="right">Memory</th><th class="right">Uptime</th><th>Labels</th><th class="right">Last seen</th></tr></thead>
          <tbody id="rows"></tbody></table></section>`;
      // Bulk action (faz-28/02): the label part of the search is the selector.
      $("#bulk-go").hidden = role() === "viewer";
      $("#bulk-go").addEventListener("click", () => bulkStart(parseLabels(S.filter.q)));
      let timer;
      $("#q").addEventListener("input", (e) => {
        S.filter.q = e.target.value;
        S.filter.page = 0;
        clearTimeout(timer);
        timer = setTimeout(() => this.update(), 250);
      });
    },
    async update() {
      // Filtered, sorted and paged on the server: one page of rows.
      const f = S.filter;
      const seq = (this.seq = (this.seq || 0) + 1);
      const r = await api("GET", `/devices?${new URLSearchParams({ q: f.q.trim(), state: STATE_Q[f.state] || "active", sort: "status", counts: "1", offset: f.page * PAGE, limit: PAGE })}`);
      if (seq !== this.seq) return; // a newer search is on its way
      if (r.total && f.page * PAGE >= r.total) {
        f.page = Math.floor((r.total - 1) / PAGE);
        return this.update();
      }
      this.list = r;
      this.draw();
    },
    draw() {
      const r = this.list;
      if (!r) return;
      const c = r.counts;
      const counts = { all: c.active, online: c.healthy, problem: c.degraded, offline: c.offline, revoked: c.revoked };
      $("#states").innerHTML = [
        ["all", "All"],
        ["online", "Online"],
        ["problem", "Degraded"],
        ["offline", "Offline"],
        ["revoked", "Revoked"],
      ]
        .map(([k, l]) => `<button data-s="${k}" class="${S.filter.state === k ? "on" : ""}">${l}<span class="n">${counts[k]}</span></button>`)
        .join("");
      $$("#states button").forEach((b) =>
        b.addEventListener("click", () => {
          S.filter.state = b.dataset.s;
          S.filter.page = 0;
          this.update();
        }),
      );
      const rows = r.devices;
      const first = S.filter.page * PAGE;
      const pager =
        r.total > PAGE
          ? `<tr><td colspan="9"><div class="pager"><span class="muted">${first + 1}–${first + rows.length} of ${r.total}</span>
              <button class="btn ghost sm" data-page="-1"${first ? "" : " disabled"}>Previous</button>
              <button class="btn ghost sm" data-page="1"${first + rows.length < r.total ? "" : " disabled"}>Next</button></div></td></tr>`
          : "";
      $("#rows").innerHTML = rows.length
        ? rows
            .map((d) => {
              const st = devState(d);
              const labels = Object.entries(d.labels || {})
                .map(([k, v]) => `<span class="chip">${h(k)}=${h(v)}</span>`)
                .join("");
              const plug = d.problems.length ? `<span class="pill warn">${icon("alert")}${d.problems.length} of ${d.plugins}</span>` : `<span class="num">${d.plugins}</span>`;
              return `<tr class="link" data-id="${h(d.id)}">
                <td>${statusHtml(st)}</td>
                <td><div class="dname">${h(d.name)}</div><div class="did">${h(d.id)}</div></td>
                <td class="mono">${h(d.version)} <span class="faint">${h(d.arch)}</span></td>
                <td><span class="pill ${d.channel === "stable" ? "" : "accent"}">${h(d.channel)}</span></td>
                <td>${plug}</td>
                <td class="right num"><span class="mem-cell">${spark(d.mem_trend)}${mb(d.mem_kb)}</span></td>
                <td class="right num">${dur(d.uptime)}</td>
                <td>${labels || '<span class="faint">—</span>'}</td>
                <td class="right muted" title="${d.last_seen ? stamp(d.last_seen) : ""}">${ago(d.last_seen)}</td></tr>`;
            })
            .join("") + pager
        : `<tr><td colspan="9"><div class="empty">${S.summary && S.summary.devices + S.summary.revoked ? "No device matches." : "No devices yet. Create an enrollment token to add one."}</div></td></tr>`;
      $$("#rows tr.link").forEach((tr) => tr.addEventListener("click", () => (location.hash = `#/devices/${tr.dataset.id}`)));
      $$("#rows [data-page]").forEach((b) =>
        b.addEventListener("click", () => {
          S.filter.page = Math.max(0, S.filter.page + Number(b.dataset.page));
          this.update();
        }),
      );
    },
  };
}

// ---------- device detail ----------
// The device tile's note on its maintenance windows (faz-25/04).
function winFoot(d) {
  const ws = d.windows || [];
  if (!ws.length) return "";
  if (d.window_open) return " · maintenance window open";
  const next = Math.min(...ws.map((w) => (w.opens_in == null ? Infinity : w.opens_in)));
  return ` · updates held: window ${ws.map((w) => w.name).join(", ")} ${next === Infinity ? "closed" : `opens in ${dur(next)}`}`;
}

function deviceView(id) {
  let d = null;
  return {
    mount(el) {
      setNav("#/devices", `<a href="#/devices">Devices</a><span class="faint">/</span><b id="dn">${h(id)}</b>`);
      el.innerHTML = `<div class="empty">Loading…</div>`;
      this.el = el;
      this.drawn = false;
    },
    async update() {
      const [dev, ev, acts] = await Promise.all([
        api("GET", `/devices/${encodeURIComponent(id)}`),
        api("GET", `/devices/${encodeURIComponent(id)}/events`),
        api("GET", `/devices/${encodeURIComponent(id)}/actions`),
      ]);
      d = dev;
      S.names[d.id] = d.name;
      this.actions = acts.actions;
      if (!this.drawn) this.layout();
      this.fill(ev.events);
      await this.metrics();
    },
    // Memory and restarts from the heartbeats (server memory only).
    async metrics() {
      const m = await api("GET", `/devices/${encodeURIComponent(id)}/metrics?span=${this.span}`);
      if (!$("#m-mem")) return;
      const pts = m.points;
      const per = m.step >= 300 ? "5 min" : "minute";
      $("#m-sub").textContent = pts.length ? `one point per ${per} · kept in server memory` : "";
      $("#m-step").textContent = `per ${per}`;
      seriesChart($("#m-mem"), pts, { key: "mem_kb", fmt: mb, kind: "line", step: m.step, span: m.span, label: "Memory used" });
      seriesChart($("#m-rst"), pts, { key: "restarts", fmt: (v) => String(v), kind: "bar", step: m.step, span: m.span, label: "Plugin restarts", ints: true });
    },
    // Live log: asks every 2 s while this page is open; the device sends
    // what is new (docs/FLEET.md, "Live logs").
    logs() {
      const box = $("#lg-box");
      const view = this;
      const sel = $("#lg-plugin");
      const names = ((d.status && d.status.plugins) || []).map((p) => p.name).sort();
      sel.innerHTML = names.map((n) => `<option>${h(n)}</option>`).join("") || "<option value=''>no plugins</option>";
      const bad = names.find((n) => (d.problems || []).includes(n));
      if (bad) sel.value = bad;
      const hint = role() === "viewer" ? "Watching logs needs the operator role." : `Pick a plugin and press Watch: the device starts sending within one heartbeat (${dur(d.every || 60)}).`;
      box.innerHTML = `<span class="lg-hint">${h(hint)}</span>`;
      const STATE = { waiting: ["Waiting for the device…", "warn"], live: ["Live", "good"], stale: ["No data for a while", "warn"], offline: ["Device offline: it sends when it is back", "bad"], error: ["Error", "bad"] };
      let lg = null;
      const lineHtml = ([n, t]) => {
        const cls = /\b(ERROR|FATAL|panic)\b/.test(t) ? "e" : /\bWARN/.test(t) ? "w" : /\bDEBUG\b/.test(t) ? "d" : "";
        return `<span class="ln ${cls}" data-n="${n}">${h(t)}</span>\n`;
      };
      const poll = async () => {
        if (current !== view || !lg || !$("#lg-box")) return;
        try {
          const r = await api("POST", `/devices/${encodeURIComponent(id)}/logs`, lg.next == null ? { plugin: lg.plugin } : { plugin: lg.plugin, after: lg.next });
          if (!lg || r.plugin !== lg.plugin) return;
          if (r.lines.length) {
            if (lg.next == null) box.innerHTML = "";
            box.insertAdjacentHTML("beforeend", r.lines.map(lineHtml).join(""));
            lg.next = r.next;
            while (box.childElementCount > 2000) box.firstElementChild.remove();
            if ($("#lg-follow").checked) box.scrollTop = box.scrollHeight;
          }
          const [txt, cls] = STATE[r.state] || [r.state, ""];
          $("#lg-state").innerHTML = `<span class="pill ${cls}">${h(txt)}</span>${r.error ? ` <span class="muted">${h(r.error)}</span>` : ""}${lg.next != null ? ` <span class="faint">${box.childElementCount} lines</span>` : ""}`;
        } catch (e) {
          if (e instanceof AuthError) return;
          $("#lg-state").innerHTML = `<span class="pill bad">${h(e.message)}</span>`;
        }
        clearTimeout(view.lgTimer);
        view.lgTimer = setTimeout(poll, 2000);
      };
      const go = () => {
        if (!sel.value) return;
        lg = { plugin: sel.value, next: null };
        box.innerHTML = `<span class="lg-hint">Asking ${h(d.name)} for the ${h(sel.value)} log…</span>`;
        $("#lg-go").innerHTML = `${icon("pulse")}Watching`;
        poll();
      };
      $("#lg-go").addEventListener("click", go);
      sel.addEventListener("change", () => lg && go());
    },
    layout() {
      this.drawn = true;
      this.el.innerHTML = `
        <div class="dev-head"><div class="dev-icon">${icon("chip")}</div>
          <div><h1 id="d-name"></h1><div class="meta" id="d-meta"></div></div>
          <div class="actions">
            <button class="btn danger" id="revoke">${icon("ban")}Revoke</button>
            <button class="btn ghost" id="forget" title="Remove from the list">${icon("trash")}</button>
          </div></div>
        <div class="grid g-4" id="d-tiles"></div>
        <section class="card mt" id="d-live" hidden><div class="card-h"><h2>Live data</h2><span class="sub">latest values the plugins report · read only</span></div>
          <div class="card-b" id="d-live-b"></div>
          <div class="card-b live-chart" id="d-live-c" hidden><div class="live-ch"><b id="d-live-t"></b><span class="sub">every 5 minutes, kept 24 h on the server</span>
            <div class="seg-ctl right" id="d-live-span"><button data-span="1h">1 h</button><button data-span="6h">6 h</button><button data-span="24h" class="on">24 h</button></div>
            <a class="btn ghost sm" id="d-live-csv" download title="The last 24 hours as CSV">${icon("down")}CSV</a>
            <button class="btn ghost sm icon-only" id="d-live-x" title="Close the chart" aria-label="Close the chart">${icon("x")}</button></div>
            <div class="chart m-chart" id="d-live-g"></div></div></section>
        <section class="card mt" id="d-metrics"><div class="card-h"><h2>Metrics</h2><span class="sub" id="m-sub"></span>
            <div class="right seg-ctl" id="m-span">${["1h", "6h", "24h"].map((x) => `<button data-span="${x}" class="${x === "6h" ? "on" : ""}">${x}</button>`).join("")}</div></div>
          <div class="card-b grid g-2 metrics">
            <div><div class="m-title">Memory used</div><div class="chart m-chart" id="m-mem"></div></div>
            <div><div class="m-title">Plugin restarts <span class="faint" id="m-step"></span></div><div class="chart m-chart" id="m-rst"></div></div>
          </div></section>
        <div class="grid g-3 mt">
          <section class="card"><div class="card-h"><h2>Plugins</h2><span class="sub" id="d-psub"></span></div>
            <div class="table-wrap"><table><thead><tr><th>Plugin</th><th>Version</th><th>State</th><th class="right">Restarts</th><th class="right">Memory</th><th>Last exit</th><th>Last update</th><th></th></tr></thead>
            <tbody id="d-plugins"></tbody></table></div></section>
          <section class="card"><div class="card-h"><h2>Desired state</h2><span class="sub">applied on the next heartbeat</span></div>
            <form class="card-b" id="d-form">
              <div class="field"><label for="f-name">Name</label><input class="input" id="f-name"></div>
              <div class="field mt"><label for="f-channel">Channel</label><input class="input mono" id="f-channel" list="channels">
                <datalist id="channels"><option value="stable"><option value="canary"></datalist></div>
              <div class="field mt"><label for="f-labels">Labels</label><input class="input mono" id="f-labels" placeholder="site=izmir, line=2"></div>
              <div class="field mt"><label for="f-pins">Pinned versions</label><input class="input mono" id="f-pins" placeholder="meter=1.0.0"><span class="hint">A pinned plugin version is installed even when older.</span></div>
              <div class="mt"><button class="btn primary" type="submit">Save changes</button></div>
            </form></section>
        </div>
        <section class="card mt" id="d-logs"><div class="card-h"><h2>Logs</h2><span class="sub" id="lg-state"></span>
            <div class="right lg-ctl"><select class="input" id="lg-plugin" aria-label="Plugin"></select>
              <button class="btn primary" id="lg-go" type="button">${icon("pulse")}Watch</button>
              <label class="lg-follow"><input type="checkbox" id="lg-follow" checked>Follow</label></div></div>
          <pre class="logbox" id="lg-box"></pre></section>
        <div class="grid g-2 mt">
          <section class="card"><div class="card-h"><h2>Activity</h2></div><div class="card-b" id="d-events"></div></section>
          <section class="card"><div class="card-h"><h2>Identity</h2></div><div class="card-b"><dl class="kv" id="d-kv"></dl></div></section>
        </div>`;
      const kv = (m) =>
        Object.entries(m)
          .map(([k, v]) => `${k}=${v}`)
          .join(", ");
      this.logs();
      // Restart a plugin: sent with the device's next heartbeat.
      $("#d-plugins").addEventListener("click", async (ev) => {
        const b = ev.target.closest("[data-restart]");
        if (!b) return;
        b.disabled = true;
        try {
          await api("POST", `/devices/${encodeURIComponent(id)}/actions`, { action: "restart-plugin", plugin: b.dataset.restart });
          toast(`Restart of ${b.dataset.restart} requested: a connected device gets it in seconds, otherwise with its next heartbeat.`);
          refresh();
        } catch (e) {
          b.disabled = false;
          toast(e.message);
        }
      });
      this.span = "6h";
      $$("#m-span button").forEach((b) =>
        b.addEventListener("click", () => {
          this.span = b.dataset.span;
          $$("#m-span button").forEach((x) => x.classList.toggle("on", x === b));
          this.metrics();
        }),
      );
      $("#f-name").value = d.name;
      $("#f-channel").value = d.channel;
      $("#f-labels").value = kv(d.labels);
      $("#f-pins").value = kv(d.pins);
      const parse = (s) =>
        Object.fromEntries(
          s
            .split(",")
            .map((p) => p.trim())
            .filter(Boolean)
            .map((p) => {
              const i = p.indexOf("=");
              return i < 0 ? [p, ""] : [p.slice(0, i).trim(), p.slice(i + 1).trim()];
            }),
        );
      $("#d-form").addEventListener("submit", async (e) => {
        e.preventDefault();
        try {
          d = await api("PATCH", `/devices/${encodeURIComponent(id)}`, {
            name: $("#f-name").value,
            channel: $("#f-channel").value.trim(),
            labels: parse($("#f-labels").value),
            pins: parse($("#f-pins").value),
          });
          toast("Saved: the device picks it up on its next heartbeat");
          refresh();
        } catch (err) {
          toast(err.message);
        }
      });
      $("#revoke").addEventListener("click", async () => {
        if (!confirm(`Revoke ${d.name}? Its requests will be refused until it is removed and enrolled again.`)) return;
        await api("POST", `/devices/${encodeURIComponent(id)}/revoke`).catch((e) => toast(e.message));
        toast("Device revoked");
        refresh();
      });
      $("#forget").addEventListener("click", async () => {
        if (!confirm(`Remove ${d.name} from the fleet list? It can enroll again with a valid token.`)) return;
        await api("DELETE", `/devices/${encodeURIComponent(id)}`).catch((e) => toast(e.message));
        location.hash = "#/devices";
      });
    },
    // Values from plugins that declare [fleet] preview; a key's suffix
    // names its unit (energy_kwh → "Energy", kWh).
    live() {
      const pv = d.preview || {};
      const names = Object.keys(pv).filter((n) => Object.keys(pv[n].values || {}).length);
      $("#d-live").hidden = !names.length;
      if (!names.length) return;
      const stale = 3 * (d.every || 60);
      const hist = new Set((d.preview_history || []).map(([p, k]) => `${p}\u0000${k}`));
      const sel = this.liveSel;
      $("#d-live-b").innerHTML = names
        .map((n) => {
          const p = pv[n];
          const old = !p.time || nowS() - p.time > stale;
          const cells = Object.entries(p.values)
            .map(([k, v]) => {
              const u = liveUnit(k);
              const val = typeof v === "number" ? v.toLocaleString("en-US", { maximumFractionDigits: 2 }) : String(v);
              const inner = `<div class="live-k">${h(liveLabel(k))}</div>
                <div class="live-v num">${h(val)}<small>${u ? h(u[1]) : ""}</small></div>`;
              // A number the server keeps a history of: its chart on click.
              if (!hist.has(`${n}\u0000${k}`)) return `<div class="live-cell">${inner}</div>`;
              const on = sel && sel.plugin === n && sel.key === k;
              return `<button type="button" class="live-cell has-hist${on ? " on" : ""}" data-lp="${h(n)}" data-lk="${h(k)}" aria-pressed="${on}" title="Last 24 hours">${inner}${icon("pulse")}</button>`;
            })
            .join("");
          return `<div class="live-p"><div class="live-h"><b>${h(n)}</b><span class="${old ? "pill warn" : "faint"}">${p.time ? (old ? "stale · " : "") + "updated " + ago(p.time) : "no time"}</span></div>
            <div class="live-grid${old ? " is-old" : ""}">${cells}</div></div>`;
        })
        .join("");
      $$("#d-live-b [data-lp]").forEach((b) =>
        b.addEventListener("click", () => {
          const same = sel && sel.plugin === b.dataset.lp && sel.key === b.dataset.lk;
          this.liveSel = same ? null : { plugin: b.dataset.lp, key: b.dataset.lk };
          this.live();
        }),
      );
      this.liveChart();
    },
    // The selected value's history (faz-22/04).
    async liveChart() {
      const sel = this.liveSel;
      $("#d-live-c").hidden = !sel;
      if (!sel) return;
      if (!this.liveWired) {
        this.liveWired = true;
        $("#d-live-x").addEventListener("click", () => {
          this.liveSel = null;
          this.live();
        });
        $$("#d-live-span button").forEach((b) =>
          b.addEventListener("click", () => {
            this.liveSpan = b.dataset.span;
            $$("#d-live-span button").forEach((x) => x.classList.toggle("on", x === b));
            this.liveChart();
          }),
        );
      }
      const span = this.liveSpan || "24h";
      const u = liveUnit(sel.key);
      $("#d-live-t").textContent = `${sel.plugin} · ${liveLabel(sel.key)}${u ? ` (${u[1]})` : ""}`;
      $("#d-live-csv").href = `/api/v1/devices/${encodeURIComponent(id)}/preview?${new URLSearchParams({ plugin: sel.plugin, key: sel.key, format: "csv" })}`;
      const r = await api("GET", `/devices/${encodeURIComponent(id)}/preview?${new URLSearchParams({ plugin: sel.plugin, key: sel.key, span })}`);
      if (this.liveSel !== sel) return;
      const fmt = (v) => `${v.toLocaleString("en-US", { maximumFractionDigits: 2 })}${u ? ` ${u[1]}` : ""}`;
      seriesChart($("#d-live-g"), r.points, {
        key: "value",
        fmt,
        // The unit is in the title; a missing value breaks the line only
        // after 15 minutes (a plugin may write less often than every 5).
        tick: (v) => v.toLocaleString("en-US", { maximumFractionDigits: 2 }),
        gap: r.step * 3.5,
        kind: "line",
        step: r.step,
        span: r.span,
        label: liveLabel(sel.key),
        fit: true,
        empty: "No values in this period yet.",
      });
    },
    fill(events) {
      const st = devState(d);
      const s = d.status || {};
      $("#dn").textContent = d.name;
      $("#d-name").innerHTML = `${h(d.name)} ${statusHtml(st)}`;
      $("#d-meta").innerHTML = `<span class="mono">${h(d.id)}</span><span>${icon("clock")} last seen ${ago(d.last_seen)}</span>${Object.entries(d.labels)
        .map(([k, v]) => `<span class="chip">${h(k)}=${h(v)}</span>`)
        .join("")}`;
      $("#revoke").disabled = d.revoked;
      const memTotal = s.mem_total_kb;
      // The runtime's and the agent's own last update, when it did not go through.
      const notKept = Object.entries(s.runtime || {})
        .filter(([, x]) => x.update && x.update !== "ok")
        .map(([n, x]) => `${n} ${x.tried || ""} ${x.update.replace("_", " ")}`);
      $("#d-tiles").innerHTML = [
        ["server", "Runtime", d.version || "—", [`agent ${d.agent || "—"}`, d.arch, `channel ${d.channel}`, ...notKept].filter(Boolean).join(" · ")],
        ["clock", "Uptime", dur(s.uptime), `heartbeat every ${d.every || "—"} s${winFoot(d)}`],
        ["memory", "Memory used", mb(s.mem_kb), memTotal ? `of ${mb(memTotal)} (${pct(s.mem_kb, memTotal)}%)` : ""],
        ["box", "Plugins", `${(s.plugins || []).length}`, d.problems.length ? `${d.problems.length} need attention` : "all healthy"],
      ]
        .map(
          ([ic, l, v, f]) => `<section class="card tile"><div class="tile-label">${icon(ic)}${l}</div>
          <div class="tile-value num">${h(v)}</div><div class="tile-foot">${h(f)}</div></section>`,
        )
        .join("");
      this.live();
      const plugins = s.plugins || [];
      $("#d-psub").textContent = plugins.length ? `${plugins.length} installed` : "";
      const stPill = (x) =>
        x === "running" ? `<span class="pill good">running</span>` : x === "failed" || x === "backoff" ? `<span class="pill bad">${h(x)}</span>` : `<span class="pill">${h(x)}</span>`;
      // The latest restart of each plugin in the last 10 minutes.
      const recent = {};
      for (const a of this.actions || []) if (!recent[a.plugin] && nowS() - a.created < 600) recent[a.plugin] = a;
      const busy = (n) => recent[n] && ["queued", "sent"].includes(recent[n].state);
      const actionPill = (n) => {
        const a = recent[n];
        if (!a) return "";
        const [cls, text] = {
          queued: ["accent", "restart queued"],
          sent: ["accent", "restarting…"],
          done: ["good", `restarted ${ago(a.finished)}`],
          failed: ["bad", "restart failed"],
          expired: ["warn", "restart not delivered"],
        }[a.state] || ["", a.state];
        return `<div class="act-note ${cls}" title="${h(a.result || `asked by ${a.created_by}`)}">${icon("restart")}${h(text)}</div>`;
      };
      $("#d-plugins").innerHTML = plugins.length
        ? plugins
            .map(
              (p) => `<tr><td class="dname nowrap">${h(p.name)}${actionPill(p.name)}</td><td class="mono">${h(p.version)}${d.pins[p.name] ? ' <span class="pill accent">pinned</span>' : ""}</td>
              <td>${stPill(p.state)}</td><td class="right num">${h(p.restarts ?? "—")}</td><td class="right num">${mb(p.rss_kb)}</td>
              <td class="mono">${h(p.last_exit ?? "—")}</td><td class="muted">${h((p.update || "").replace(/_/g, " ") || "—")}</td>
              <td class="right nowrap"><button class="btn ghost sm icon-only" data-restart="${h(p.name)}" title="Restart ${h(p.name)} on the device" aria-label="Restart ${h(p.name)}"${busy(p.name) ? " disabled" : ""}>${icon("restart")}</button></td></tr>`,
            )
            .join("")
        : `<tr><td colspan="8"><div class="empty">No plugins reported yet.</div></td></tr>`;
      $("#d-events").innerHTML = timeline(events.slice(0, 12), nameOf);
      $("#d-kv").innerHTML = [
        ["Device id", `<span class="mono">${h(d.id)}</span>`],
        ["Public key", `<span class="mono">${h(d.public_key)}</span>`],
        ["Enrolled", stamp(d.enrolled)],
        ["With token", `<span class="mono">${h(d.enroll_token)}</span>`],
        ["Rolled back", (s.failed || []).map((f) => `<span class="chip">${h(f[0])} ${h(f[1])}</span>`).join("") || "none"],
      ]
        .map(([k, v]) => `<dt>${k}</dt><dd>${v}</dd>`)
        .join("");
    },
  };
}

// ---------- releases ----------
const kb = (b) => (b >= 1048576 ? `${(b / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);
function releasesView() {
  return {
    mount(el) {
      setNav("#/releases", "<b>Releases</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Releases</h1><p id="r-sub">The signed package repository your devices update from.</p></div>
          <button class="btn" id="r-refresh">${icon("pulse")}Check now</button></div>
        <div id="r-list"></div>`;
      $("#r-refresh").addEventListener("click", async () => {
        try {
          this.draw(await api("POST", "/releases/refresh"));
          toast("Repository index checked");
        } catch (e) {
          toast(e.message);
        }
      });
    },
    async update() {
      this.draw(await api("GET", "/releases"));
    },
    draw(r) {
      if (!r.repo) {
        $("#r-list").innerHTML = `<section class="card"><div class="card-b empty">No repository connected. Start the server with
          <span class="mono">--repo &lt;url|folder|oci://registry/ns&gt; --trust &lt;dir&gt;</span>.</div></section>`;
        return;
      }
      const devices = (S.summary && S.summary.devices) || 0;
      $("#r-sub").innerHTML = `<span class="mono">${h(r.repo)}</span> · index #${h(r.serial ?? "—")} · checked ${ago(r.checked)}${
        r.error ? ` · <span class="pill bad">${icon("alert")}${h(r.error)}</span>` : ` · <span class="pill good">${icon("check")}signature verified</span>`
      }`;
      $("#r-list").innerHTML = r.packages.length
        ? `<div class="grid g-2">${r.packages
            .map((p) => {
              const latest = p.versions[0];
              const total = p.versions.reduce((a, v) => a + v.running, 0);
              return `<section class="card"><div class="card-h"><div class="pkg-ic">${icon("box")}</div>
                <div><h2>${h(p.name)}</h2><div class="sub">${p.versions.length} version${p.versions.length === 1 ? "" : "s"} · latest <span class="mono">${h(latest.version)}</span></div></div>
                <div class="right sub">on ${total} device${total === 1 ? "" : "s"}</div></div>
                <div class="table-wrap mt"><table><thead><tr><th>Version</th><th>Channels</th><th>Arch</th><th class="right">Size</th><th>Running on</th></tr></thead><tbody>
                ${p.versions
                  .map(
                    (v) => `<tr><td class="mono">${h(v.version)}</td>
                    <td>${v.channels.map((c) => `<span class="pill ${c === "stable" ? "" : "accent"}">${h(c)}</span>`).join(" ")}</td>
                    <td class="muted">${h(v.arches.join(", "))}</td><td class="right num">${kb(v.size)}</td>
                    <td><div class="run-cell"><div class="meter-track"><div class="meter-fill" data-w="${devices ? (v.running / devices) * 100 : 0}"></div></div>
                      <span class="num">${v.running}</span>${v.rolled_back ? `<span class="pill bad" title="rolled back on ${v.rolled_back} device(s)">${icon("back")}${v.rolled_back}</span>` : ""}</div></td></tr>`,
                  )
                  .join("")}</tbody></table></div></section>`;
            })
            .join("")}</div>`
        : `<section class="card"><div class="card-b empty">The repository has no packages yet.</div></section>`;
      applyWidths($("#r-list"));
    },
  };
}

// ---------- rollouts ----------
const RO_STATE = {
  proposed: ["warn", "Awaiting approval"],
  running: ["accent", "Running"],
  paused: ["warn", "Paused"],
  done: ["good", "Completed"],
  rolled_back: ["bad", "Rolled back"],
  aborted: ["", "Aborted"],
};
const roPill = (s) => {
  const [c, l] = RO_STATE[s] || ["", s];
  return `<span class="pill ${c}">${s === "running" ? '<span class="live-dot"></span>' : ""}${h(l)}</span>`;
};
// Device states in a rollout, in the order bars and legends show them.
const TG = [
  ["healthy", "Healthy", "s-good"],
  ["updating", "Updating", "s-acc"],
  ["failed", "Failed", "s-bad"],
  ["timed_out", "Timed out", "s-bad"],
  ["rolled_back", "Rolled back", "s-warn"],
  ["skipped", "Skipped", "s-none"],
  ["waiting_window", "Waiting for window", "s-wait"],
  ["pending", "Pending", "s-pend"],
];
// A pending target's detail while its maintenance window is closed.
const WAITING = "waiting for its maintenance window";
function roBar(r) {
  const total = r.total || 1;
  return `<div class="seg ro-seg">${TG.filter(([k]) => r.counts[k])
    .map(([k, l, c]) => `<span class="${c}" data-w="${(r.counts[k] / total) * 100}" title="${l}: ${r.counts[k]}"></span>`)
    .join("")}</div>`;
}
function roRate(r) {
  const ok = r.counts.healthy || 0;
  const bad = (r.counts.failed || 0) + (r.counts.timed_out || 0) + (r.counts.rolled_back || 0);
  return ok + bad ? Math.round((ok / (ok + bad)) * 100) : null;
}
const roTitle = (r) => `<span class="mono">${h(r.package)}</span> <span class="ro-arrow">→</span> <span class="mono ro-ver">${h(r.version)}</span>`;
const selText = (sel) =>
  Object.entries(sel || {})
    .map(([k, v]) => `<span class="chip">${h(k)}=${h(v)}</span>`)
    .join("") || '<span class="muted">all devices</span>';
const parseLabels = (s) =>
  Object.fromEntries(
    s
      .split(",")
      .map((p) => p.trim())
      .filter((p) => p.includes("="))
      .map((p) => p.split("=").map((x) => x.trim())),
  );

const WDAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
function rolloutsView() {
  return {
    mount(el) {
      setNav("#/rollouts", "<b>Rollouts</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Rollouts</h1><p>Staged updates: a canary first, then waves, each device health-checked before the next wave. A bad release halts and rolls back on its own.</p></div>
          <a class="btn primary" href="#/rollouts/new">${icon("plus")}New rollout</a></div>
        <div class="grid g-4" id="ro-tiles"></div>
        <section class="card mt table-wrap"><table class="ro-table"><thead><tr><th>Release</th><th>State</th><th>Progress</th><th class="right">Success</th><th>Targets</th><th>Started</th></tr></thead>
          <tbody id="ro-rows"></tbody></table></section>
        <section class="card mt"><div class="card-h"><h2>Maintenance windows</h2><span class="muted">a device a window selects takes rollouts and new configuration only inside it</span></div>
          <div class="card-b" id="win-list"></div>
          ${role() === "admin" ? `<form class="card-b win-form" id="win-form">
            <div class="form-row">
              <div class="field"><label for="win-name">Name</label><input class="input" id="win-name" required placeholder="Night shift"></div>
              <div class="field"><label for="win-sel">Label selector <span class="faint">(empty: every device)</span></label><input class="input mono" id="win-sel" placeholder="site=izmir"></div>
              <div class="field"><label for="win-off">UTC offset</label><input class="input mono" id="win-off" value="+03:00"></div>
            </div>
            <div class="form-row">
              <div class="field"><label>Days</label><div class="win-days">${WDAYS.map((d) => `<label class="check"><input type="checkbox" value="${d}" ${["sat", "sun"].includes(d) ? "" : "checked"}> ${d}</label>`).join("")}</div></div>
              <div class="field"><label for="win-start">From</label><input class="input mono" id="win-start" type="time" value="22:00"></div>
              <div class="field"><label for="win-end">To <span class="faint">(earlier: next day)</span></label><input class="input mono" id="win-end" type="time" value="04:00"></div>
            </div>
            <div class="mt"><button class="btn" type="submit">${icon("plus")}Add window</button></div></form>` : ""}</section>`;
      const f = $("#win-form");
      if (f)
        f.addEventListener("submit", async (e) => {
          e.preventDefault();
          try {
            await api("POST", "/windows", {
              name: $("#win-name").value,
              selector: parseLabels($("#win-sel").value),
              offset: $("#win-off").value.trim(),
              slots: [{ days: $$("#win-form .win-days input:checked").map((x) => x.value), start: $("#win-start").value, end: $("#win-end").value }],
            });
            toast("Window added");
            $("#win-name").value = "";
            this.update();
          } catch (err) {
            toast(err.message);
          }
        });
    },
    async update() {
      const list = (await api("GET", "/rollouts")).rollouts.sort((a, b) => b.created - a.created);
      const wins = (await api("GET", "/windows")).windows;
      $("#win-list").innerHTML = wins.length
        ? `<div class="table-wrap"><table><thead><tr><th>Window</th><th>When</th><th>Devices</th><th>Now</th><th></th></tr></thead><tbody>${wins
            .map(
              (w) => `<tr><td><div class="dname">${h(w.name)}</div><div class="did">${h(w.id)}</div></td>
              <td class="mono">${w.slots.map((x) => `${h(x.days.join(","))} ${h(x.start)}–${h(x.end)}`).join("<br>")} <span class="faint">UTC${h(w.offset)}</span></td>
              <td>${selText(w.selector)} <span class="num">${w.devices}</span></td>
              <td>${w.open ? '<span class="pill good">Open</span>' : `<span class="pill">Closed</span>${w.opens_in != null ? ` <span class="muted">opens in ${dur(w.opens_in)}</span>` : ""}`}</td>
              <td class="right">${role() === "admin" ? `<button class="btn ghost" data-win-del="${h(w.id)}">Delete</button>` : ""}</td></tr>`,
            )
            .join("")}</tbody></table></div>`
        : `<div class="empty">No maintenance windows: every device takes updates at any time.</div>`;
      $$("[data-win-del]").forEach((b) =>
        b.addEventListener("click", async () => {
          if (!confirm("Delete this window? Its devices then take updates at any time.")) return;
          try {
            await api("DELETE", `/windows/${b.dataset.winDel}`);
            this.update();
          } catch (err) {
            toast(err.message);
          }
        }),
      );
      const active = list.filter((r) => r.state === "running" || r.state === "paused").length;
      const proposed = list.filter((r) => r.state === "proposed").length;
      const done = list.filter((r) => r.state === "done").length;
      const back = list.filter((r) => r.state === "rolled_back").length;
      const upd = list.reduce((a, r) => a + (r.counts.healthy || 0), 0);
      $("#ro-tiles").innerHTML = [
        ["rocket", "Active", active, proposed ? `running or paused · ${proposed} awaiting approval` : "running or paused"],
        ["check", "Completed", done, "every wave healthy"],
        ["back", "Rolled back", back, "halted by health checks or by hand"],
        ["chip", "Devices updated", upd, "healthy after a rollout"],
      ]
        .map(([ic, l, v, f]) => `<section class="card tile"><div class="tile-label">${icon(ic)}${l}</div><div class="tile-value num">${v}</div><div class="tile-foot">${f}</div></section>`)
        .join("");
      $("#ro-rows").innerHTML = list.length
        ? list
            .map((r) => {
              const rate = roRate(r);
              const settled = r.total - (r.counts.pending || 0) - (r.counts.waiting_window || 0) - (r.counts.updating || 0);
              return `<tr class="link" data-href="#/rollouts/${h(r.id)}"><td><a href="#/rollouts/${h(r.id)}" class="ro-name">${roTitle(r)}</a><div class="did">${h(r.id)}</div></td>
                <td>${roPill(r.state)}</td>
                <td class="ro-prog">${roBar(r)}<div class="k">wave ${Math.min(r.wave + 1, r.waves)} of ${r.waves} · ${settled}/${r.total} settled</div></td>
                <td class="right num">${rate == null ? '<span class="faint">—</span>' : `${rate}%`}</td>
                <td>${selText(r.selector)}</td>
                <td class="muted">${ago(r.created)} · ${h(r.created_by)}</td></tr>`;
            })
            .join("")
        : `<tr><td colspan="6"><div class="empty">No rollouts yet. <a href="#/rollouts/new">Start one</a> to update devices in stages.</div></td></tr>`;
      $$("#ro-rows tr.link").forEach((tr) => tr.addEventListener("click", (e) => {
        if (!e.target.closest("a")) location.hash = tr.dataset.href;
      }));
      applyWidths($("#ro-rows"));
    },
  };
}

const PLANS = [
  ["25,50,100", "25% → 50% → 100%"],
  ["10,50,100", "10% → 50% → 100%"],
  ["50,100", "50% → 100%"],
  ["100", "All at once after the canary"],
];
function newRolloutView() {
  let releases = null;
  let timer = null;
  const form = () => ({
    package: $("#n-pkg").value,
    version: $("#n-ver").value,
    selector: parseLabels($("#n-sel").value),
    canary: Number($("#n-canary").value) || 1,
    steps: $("#n-steps").value.split(",").map(Number),
    soak: Number($("#n-soak").value),
    max_failures: Number($("#n-fail").value),
    timeout: Number($("#n-timeout").value),
    window_wait: Math.round(Number($("#n-wwait").value || 0) * 3600),
    ignore_windows: !!($("#n-urgent") && $("#n-urgent").checked),
  });
  return {
    mount(el) {
      setNav("#/rollouts", `<a href="#/rollouts">Rollouts</a><span class="faint">/</span><b>New</b>`);
      const demo = S.info && S.info.demo;
      el.innerHTML = `
        <div class="hero"><div><h1>New rollout</h1><p>Pick a signed release, the devices it goes to and how carefully it spreads.</p></div></div>
        <div class="grid g-3">
          <form class="card" id="n-form"><div class="card-b">
            <div class="step-h"><span class="step-n">1</span>Release</div>
            <div class="form-row">
              <div class="field"><label for="n-pkg">Package</label><select class="input" id="n-pkg"></select></div>
              <div class="field"><label for="n-ver">Version</label><select class="input mono" id="n-ver"></select></div>
            </div>
            <div class="step-h"><span class="step-n">2</span>Devices</div>
            <div class="field"><label for="n-sel">Label selector <span class="faint">(empty: every device)</span></label>
              <input class="input mono" id="n-sel" placeholder="site=izmir, env=prod"></div>
            <div class="sel-hints" id="n-hints"></div>
            <div class="step-h"><span class="step-n">3</span>Waves and health checks</div>
            <div class="form-row">
              <div class="field"><label for="n-canary">Canary devices</label><input class="input num" id="n-canary" type="number" min="1" value="${demo ? 2 : 1}"></div>
              <div class="field"><label for="n-steps">Then</label><select class="input" id="n-steps">${PLANS.map(([v, l]) => `<option value="${v}">${l}</option>`).join("")}</select></div>
            </div>
            <div class="form-row">
              <div class="field"><label for="n-soak">Healthy for (s)</label><input class="input num" id="n-soak" type="number" min="0" value="${demo ? 30 : 120}"></div>
              <div class="field"><label for="n-fail">Halt after failures</label><input class="input num" id="n-fail" type="number" min="1" value="1"></div>
              <div class="field"><label for="n-timeout">Give up on a device after (s)</label><input class="input num" id="n-timeout" type="number" min="10" value="${demo ? 90 : 900}"></div>
            </div>
            <div class="hint">A device counts as healthy once it runs the new version without crashing for the soak time. A device still not healthy after the install timeout, three soak times and ten more minutes counts as timed out, a failure. When failures reach the limit the rollout halts and every updated device is pinned back to the version it ran before.</div>
            <div class="form-row">
              <div class="field"><label for="n-wwait">Skip a device whose maintenance window has not opened after (h) <span class="faint">(0: wait)</span></label><input class="input num" id="n-wwait" type="number" min="0" step="0.5" value="0"></div>
            </div>
            ${role() === "admin" ? `<label class="check mt"><input type="checkbox" id="n-urgent"> Urgent: ignore maintenance windows</label>` : ""}
            <div class="mt"><button class="btn primary" type="submit" id="n-go">${icon("rocket")}${S.info && S.info.require_approval ? "Propose rollout" : "Start rollout"}</button>
              <a class="btn ghost" href="#/rollouts">Cancel</a></div>
          </div></form>
          <section class="card"><div class="card-h"><h2>Preview</h2></div><div class="card-b" id="n-prev"><div class="empty">Loading…</div></div></section>
        </div>`;
      const fillVersions = () => {
        const p = (releases.packages || []).find((x) => x.name === $("#n-pkg").value);
        $("#n-ver").innerHTML = p
          ? p.versions.map((v) => `<option value="${h(v.version)}">${h(v.version)}${v.channels.length ? ` (${h(v.channels.join(", "))})` : ""}</option>`).join("")
          : "";
      };
      const later = () => {
        clearTimeout(timer);
        timer = setTimeout(() => this.preview(), 250);
      };
      $("#n-pkg").addEventListener("change", () => {
        fillVersions();
        this.preview();
      });
      ["#n-ver", "#n-steps", "#n-canary"].forEach((s) => $(s).addEventListener("change", () => this.preview()));
      $("#n-sel").addEventListener("input", later);
      $("#n-canary").addEventListener("input", later);
      $("#n-form").addEventListener("submit", async (e) => {
        e.preventDefault();
        $("#n-go").disabled = true;
        try {
          const r = await api("POST", "/rollouts", form());
          toast(r.state === "proposed" ? `Rollout ${r.id} proposed: another admin approves it` : `Rollout ${r.id} started`);
          location.hash = `#/rollouts/${r.id}`;
        } catch (err) {
          toast(err.message);
          $("#n-go").disabled = false;
        }
      });
      this.fillVersions = fillVersions;
    },
    async update() {
      if (releases) return;
      releases = await api("GET", "/releases");
      const pk = releases.packages || [];
      if (!pk.length) {
        $("#n-prev").innerHTML = `<div class="empty">No signed releases to roll out: connect a repository on the server (<span class="mono">--repo</span>).</div>`;
        $("#n-go").disabled = true;
        return;
      }
      $("#n-pkg").innerHTML = pk.map((p) => `<option>${h(p.name)}</option>`).join("");
      this.fillVersions();
      // The most used labels come with the summary.
      $("#n-hints").innerHTML = ((S.summary && S.summary.top_labels) || []).map((l) => [`${l.key}=${l.value}`, l.devices])
        .map(([kv, n]) => `<button type="button" class="chip-btn" data-kv="${h(kv)}">${h(kv)} <span class="faint">${n}</span></button>`)
        .join("");
      $$("#n-hints [data-kv]").forEach((b) =>
        b.addEventListener("click", () => {
          const cur = parseLabels($("#n-sel").value);
          const [k, v] = b.dataset.kv.split("=");
          if (cur[k] === v) delete cur[k];
          else cur[k] = v;
          $("#n-sel").value = Object.entries(cur).map(([a, c]) => `${a}=${c}`).join(", ");
          this.preview();
        }),
      );
      this.preview();
    },
    async preview() {
      const f = form();
      if (!f.package) return;
      let p;
      try {
        p = await api("POST", "/rollouts/preview", f);
      } catch (e) {
        $("#n-prev").innerHTML = `<div class="err">${h(e.message)}</div>`;
        return;
      }
      $$("#n-hints [data-kv]").forEach((b) => {
        const [k, v] = b.dataset.kv.split("=");
        b.classList.toggle("on", f.selector[k] === v);
      });
      $("#n-go").disabled = !p.devices;
      const vers = Object.entries(p.versions).sort((a, b) => b[1] - a[1]);
      let cum = 0;
      $("#n-prev").innerHTML = `
        <div class="prev-big"><span class="num">${p.devices}</span> device${p.devices === 1 ? "" : "s"} match</div>
        <div class="k">${selText(f.selector)}</div>
        <div class="sub-h">Running now</div>
        <div class="meters">${
          vers
            .map(
              ([v, n]) => `<div class="meter-row"><div class="meter-name mono">${h(v)}${v === f.version ? ' <span class="pill accent">target</span>' : ""}</div>
            <div class="meter-track"><div class="meter-fill" data-w="${pct(n, p.devices)}"></div></div><div class="meter-val"><b>${n}</b></div></div>`,
            )
            .join("") || '<div class="faint">No devices.</div>'
        }</div>
        <div class="sub-h">Wave plan</div>
        <ol class="plan">${p.waves
          .map((n, i) => {
            cum += n;
            return `<li><span class="plan-n">${i === 0 ? "Canary" : `Wave ${i + 1}`}</span><span class="plan-bar"><span data-w="${pct(cum, p.devices)}"></span></span>
              <span class="num">+${n}</span><span class="faint num">${pct(cum, p.devices)}%</span></li>`;
          })
          .join("")}</ol>`;
      applyWidths($("#n-prev"));
    },
  };
}

function rolloutView(id) {
  return {
    mount(el) {
      setNav("#/rollouts", `<a href="#/rollouts">Rollouts</a><span class="faint">/</span><b class="mono">${h(id)}</b>`);
      el.innerHTML = `<div id="ro-head"></div><div id="ro-body"><div class="empty">Loading…</div></div>`;
    },
    async update() {
      let r;
      try {
        r = await api("GET", `/rollouts/${encodeURIComponent(id)}`);
      } catch (e) {
        $("#ro-body").innerHTML = `<section class="card"><div class="card-b empty">${h(e.message)}</div></section>`;
        return;
      }
      const ev = await api("GET", "/events?limit=300");
      const live = r.state === "running" || r.state === "paused";
      const acts = [];
      // Four eyes (faz-26/03): another admin approves; any admin or the
      // proposer rejects.
      const me = S.info && S.info.operator;
      if (r.state === "proposed") {
        if (role() === "admin" && me !== r.created_by) acts.push(["approve", "Approve", "primary"]);
        if (role() === "admin" || me === r.created_by) acts.push(["reject", me === r.created_by ? "Withdraw" : "Reject", ""]);
      }
      if (r.state === "running") acts.push(["pause", "Pause", ""]);
      if (r.state === "paused") acts.push(["resume", "Resume", "primary"]);
      if (live) acts.push(["abort", "Abort", ""]);
      if (r.state !== "rolled_back" && r.state !== "proposed") acts.push(["rollback", "Roll back", "danger"]);
      $("#ro-head").innerHTML = `
        <div class="hero"><div><h1>${roTitle(r)}</h1>
          <p>${roPill(r.state)} · ${selText(r.selector)} · ${r.state === "proposed" ? "proposed" : "started"} ${ago(r.created)} by ${h(r.created_by)}${r.approved_by ? ` · approved by ${h(r.approved_by)}` : ""}</p></div>
          <div class="ro-acts">${acts.map(([a, l, c]) => `<button class="btn ${c}" data-act="${a}">${icon(a === "rollback" ? "back" : a === "resume" || a === "approve" ? "rocket" : a === "pause" ? "pause" : "x")}${l}</button>`).join("")}</div></div>
        ${r.state === "proposed" ? `<div class="ro-reason">${icon("shield")}<div><b>Awaiting approval</b><div>Nothing is pinned until an admin other than ${h(r.created_by)} approves it.</div></div></div>` : ""}
        ${r.reason ? `<div class="ro-reason ${r.state === "rolled_back" ? "bad" : ""}">${icon(r.state === "rolled_back" ? "alert" : "check")}<div><b>${r.state === "rolled_back" ? "Halted and rolled back" : "Note"}</b><div>${h(r.reason)}</div></div></div>` : ""}`;
      $$("#ro-head [data-act]").forEach((b) =>
        b.addEventListener("click", async () => {
          const a = b.dataset.act;
          if (a === "rollback" && !confirm("Pin every updated device back to the version it ran before?")) return;
          if (a === "abort" && !confirm("Stop this rollout? Devices already updated keep the new version.")) return;
          let body;
          if (a === "approve" || a === "reject") {
            const note = prompt(a === "approve" ? "Approve: a note for the record (optional)" : "Reject: why? (optional)", "");
            if (note === null) return;
            body = { note };
          }
          try {
            await api("POST", `/rollouts/${encodeURIComponent(id)}/${a}`, body);
            toast(`Rollout ${{ pause: "paused", resume: "resumed", abort: "aborted", rollback: "rolled back", approve: "approved", reject: "rejected" }[a]}`);
          } catch (e) {
            toast(e.message);
          }
          refresh();
        }),
      );
      const targets = Object.entries(r.targets).map(([did, t]) => ({ id: did, ...t, state: t.state === "pending" && t.detail === WAITING ? "waiting_window" : t.state }));
      targets.forEach((t) => t.name && (S.names[t.id] = t.name));
      const rate = roRate(r);
      const settled = r.total - (r.counts.pending || 0) - (r.counts.waiting_window || 0) - (r.counts.updating || 0);
      // Waves: size and state of each.
      const waves = Array.from({ length: r.waves }, (_, w) => {
        const ts = targets.filter((t) => t.wave === w);
        const c = (s) => ts.filter((t) => t.state === s).length;
        let st = "pending";
        if (w < r.wave || (r.state === "done" && w <= r.wave)) st = "done";
        else if (w === r.wave) st = r.state === "rolled_back" ? "halted" : r.state === "running" ? "active" : r.state === "paused" ? "paused" : r.state === "done" ? "done" : r.state === "proposed" ? "pending" : "stopped";
        if (r.state === "rolled_back" && w < r.wave && ts.some((t) => t.state === "rolled_back")) st = "reverted";
        return { w, n: ts.length, ok: c("healthy"), bad: c("failed") + c("timed_out") + c("rolled_back"), st };
      });
      const WST = { done: "Done", active: "In progress", paused: "Paused", halted: "Halted", stopped: "Stopped", pending: "Waiting", reverted: "Reverted" };
      const order = { failed: 0, timed_out: 0, rolled_back: 1, updating: 2, healthy: 3, skipped: 4, waiting_window: 5, pending: 6 };
      targets.sort((a, b) => a.wave - b.wave || order[a.state] - order[b.state] || (a.name || "").localeCompare(b.name || ""));
      const lbl = Object.fromEntries(TG.map(([k, l]) => [k, l]));
      $("#ro-body").innerHTML = `
        <div class="grid g-4">
          <section class="card tile"><div class="tile-label">${icon("pulse")}Progress</div><div class="tile-value num">${pct(settled, r.total)}<small>%</small></div><div class="tile-foot">${settled} of ${r.total} devices settled</div></section>
          <section class="card tile"><div class="tile-label">${icon("check")}Healthy</div><div class="tile-value num">${r.counts.healthy || 0}</div><div class="tile-foot ${rate === 100 ? "good" : ""}">${rate == null ? "no result yet" : `${rate}% success`}</div></section>
          <section class="card tile"><div class="tile-label">${icon("alert")}Failed</div><div class="tile-value num">${(r.counts.failed || 0) + (r.counts.timed_out || 0) + (r.counts.rolled_back || 0)}</div><div class="tile-foot ${r.counts.failed || r.counts.timed_out || r.counts.rolled_back ? "bad" : ""}">halts at ${r.max_failures}${r.counts.timed_out ? ` · ${r.counts.timed_out} timed out` : ""}</div></section>
          <section class="card tile"><div class="tile-label">${icon("clock")}Health check</div><div class="tile-value num">${dur(r.soak)}</div><div class="tile-foot">≤ ${r.max_restarts} restarts · timeout ${dur(r.timeout)} · deadline ${dur(r.deadline || r.timeout + 3 * r.soak + 600)}</div></section>
        </div>
        <section class="card mt"><div class="card-h"><h2>Waves</h2><div class="right">${roBar(r)}</div></div>
          <div class="card-b"><ol class="waves">${waves
            .map(
              (w) => `<li class="wave ${w.st}"><div class="wave-dot">${icon(w.st === "done" ? "check" : w.st === "halted" || w.st === "reverted" ? "x" : w.st === "active" ? "rocket" : "clock")}</div>
              <div class="wave-t">${w.w === 0 ? "Canary" : `Wave ${w.w + 1}`}</div>
              <div class="k">${w.n} device${w.n === 1 ? "" : "s"} · ${WST[w.st]}</div>
              <div class="k">${w.ok ? `<span class="good-ink">${w.ok} healthy</span>` : ""}${w.ok && w.bad ? " · " : ""}${w.bad ? `<span class="bad-ink">${w.bad} failed</span>` : ""}</div></li>`,
            )
            .join("")}</ol></div></section>
        <div class="grid g-3 mt">
          <section class="card"><div class="card-h"><h2>Devices</h2><div class="right dlegend">${TG.filter(([k]) => r.counts[k])
            .map(([k, l, c]) => `<span><i class="${c}"></i>${l} <b class="num">${r.counts[k]}</b></span>`)
            .join("")}</div></div>
            <div class="card-b"><div class="dgrid">${targets
              .map(
                (t) => `<a class="dcell st-${t.state}" href="#/devices/${h(t.id)}" title="${h(`${t.name || t.id}: ${lbl[t.state]}${t.detail ? ` (${t.detail})` : ""}`)}">
                <div class="dcell-h"><span class="dcell-dot"></span><span class="dcell-n">${h(t.name || t.id)}</span></div>
                <div class="dcell-v mono">${t.state === "rolled_back" ? `${h(r.version)} ↩ ${h(t.previous || "—")}` : `${h(t.previous || "—")} → ${h(r.version)}`}</div>
                <div class="dcell-s">${h(lbl[t.state])}${t.wave === 0 ? " · canary" : ` · wave ${t.wave + 1}`}</div></a>`,
              )
              .join("")}</div></div></section>
          <section class="card"><div class="card-h"><h2>Log</h2></div><div class="card-b">${timeline(
            ev.events.filter((e) => (e.message || "").startsWith(`${r.id} `)),
            nameOf,
          )}</div></section>
        </div>`;
      applyWidths($("#ro-body"));
      applyWidths($("#ro-head"));
    },
  };
}

// ---------- configuration ----------
const CF = [
  ["applied", "Applied", "s-good"],
  ["pending", "Pending", "s-pend"],
  ["waiting_window", "Waiting for window", "s-wait"],
  ["waiting_wave", "Waiting for its wave", "s-none"],
  ["failed", "Failed", "s-bad"],
  ["missing_label", "Missing label", "s-warn"],
  ["overridden", "Overridden", "s-none"],
];
function cfBar(c) {
  const total = CF.reduce((a, [k]) => a + (c.counts[k] || 0), 0) || 1;
  return `<div class="seg ro-seg">${CF.filter(([k]) => c.counts[k])
    .map(([k, l, cl]) => `<span class="${cl}" data-w="${(c.counts[k] / total) * 100}" title="${l}: ${c.counts[k]}"></span>`)
    .join("")}</div>`;
}
const cfTitle = (c) => `<span class="mono">${h(c.plugin)}</span><span class="ro-arrow">/</span><span class="mono ro-ver">${h(c.file)}</span>`;

// Line diff (longest common subsequence) of two texts: [kind, line] with
// kind " ", "-" or "+". Null when too large to compare here.
function lineDiff(a, b) {
  // A final newline ends the last line, as on the server (faz-33/01).
  const split = (t) => {
    t = t.replace(/\n$/, "");
    return t ? t.split("\n") : [];
  };
  const x = split(a);
  const y = split(b);
  if (x.length * y.length > 4e6) return null;
  const n = x.length;
  const m = y.length;
  const L = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
  for (let i = n - 1; i >= 0; i--)
    for (let j = m - 1; j >= 0; j--) L[i][j] = x[i] === y[j] ? L[i + 1][j + 1] + 1 : Math.max(L[i + 1][j], L[i][j + 1]);
  const out = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (x[i] === y[j]) {
      out.push([" ", x[i]]);
      i++;
      j++;
    } else if (L[i + 1][j] >= L[i][j + 1]) out.push(["-", x[i++]]);
    else out.push(["+", y[j++]]);
  }
  while (i < n) out.push(["-", x[i++]]);
  while (j < m) out.push(["+", y[j++]]);
  return out;
}
// The server's hunks (GET configs/<id>/diff): unchanged lines between them fold.
function hunksHtml(hs) {
  if (!hs.length) return `<div class="empty">No difference for this device.</div>`;
  const fold = `<div class="dl fold">⋯</div>`;
  return `<div class="diff">${hs
    .map((x, i) => (i || x.old_start > 1 || x.new_start > 1 ? fold : "") + x.lines.map(([k, l]) => `<div class="dl ${k === "+" ? "add" : k === "-" ? "del" : ""}"><span class="dk">${k}</span>${h(l) || " "}</div>`).join(""))
    .join("")}</div>`;
}
function diffHtml(d) {
  if (!d) return `<div class="empty">Too large to compare here.</div>`;
  const changed = d.filter(([k]) => k !== " ").length;
  if (!changed) return `<div class="empty">No difference.</div>`;
  // Unchanged lines far from a change fold away.
  const near = d.map((_, i) => d.slice(Math.max(0, i - 2), i + 3).some(([k]) => k !== " "));
  let html = "";
  let folded = 0;
  d.forEach(([k, l], i) => {
    if (!near[i]) {
      folded++;
      return;
    }
    if (folded) html += `<div class="dl fold">⋯ ${folded} unchanged line${folded === 1 ? "" : "s"}</div>`;
    folded = 0;
    html += `<div class="dl ${k === "+" ? "add" : k === "-" ? "del" : ""}"><span class="dk">${k}</span>${h(l) || " "}</div>`;
  });
  if (folded) html += `<div class="dl fold">⋯ ${folded} unchanged line${folded === 1 ? "" : "s"}</div>`;
  return `<div class="diff">${html}</div>`;
}

// The audit trail's anchoring (faz-28/04): is it on, when was the last
// signed head taken, did one fail to leave.
function auditBox(a) {
  const el = $("#a-audit");
  if (!el || !a) return;
  const admin = role() === "admin";
  const state = !a.every
    ? `<span class="pill">off</span> <span class="muted">start the server with <span class="mono">--audit-anchor-every &lt;s&gt; --audit-anchor-url &lt;webhook&gt;</span> to keep signed heads outside it</span>`
    : `<span class="pill good">every ${dur(a.every)}</span> ${a.last_time ? `last ${ago(a.last_time)}` : "none taken yet"}${admin && a.last_head ? ` · ${a.last_count} events · head <span class="mono">${h(a.last_head.slice(0, 12))}</span> · ${a.targets} webhook${a.targets === 1 ? "" : "s"} · ${a.sent} sent` : ""}`;
  el.innerHTML = `<section class="card audit-box"><div class="card-b">${icon("shield")}<div><b>Audit trail</b><div class="k">The log is hash-chained; signed heads sent outside the server catch a rewrite (<span class="mono">edgeslot verify-events --anchor</span>). ${state}</div>
    ${a.failed ? `<div class="bad-ink">${a.failed} anchor${a.failed === 1 ? "" : "s"} could not be sent since the start: see Alerts.</div>` : ""}</div></div></section>`;
}

// ---------- approvals (faz-28/03) ----------
const APPR_KIND = { rollout: ["Rollout", "rocket"], config: ["Configuration", "sliders"], bulk: ["Bulk action", "restart"] };
function approvalsView() {
  return {
    mount(el) {
      setNav("#/approvals", "<b>Awaiting approval</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Awaiting approval</h1><p>Proposals that take effect only once an admin other than their proposer approves them (<span class="mono">serve --require-approval</span>). An alert rule "Waiting for approval" pages when one waits too long.</p></div></div>
        <section class="card table-wrap"><table><thead><tr><th>What</th><th>Kind</th><th>Targets</th><th>Proposed by</th><th>Waiting</th></tr></thead>
          <tbody id="ap-rows"></tbody></table></section>`;
    },
    async update() {
      const list = (await api("GET", "/approvals")).approvals;
      const me = S.info && S.info.operator;
      $("#ap-rows").innerHTML = list.length
        ? list
            .map((p) => {
              const [k, ic] = APPR_KIND[p.kind] || [p.kind, "shield"];
              const yours = p.by === me ? ' <span class="pill">yours: another admin decides</span>' : "";
              return `<tr class="link" data-href="${h(p.page)}"><td><a class="ro-name" href="${h(p.page)}">${h(p.subject)}</a>${yours}<div class="did">${h(p.id)}</div></td>
                <td><div class="dname">${icon(ic)} ${h(k)}</div></td><td>${selText(p.selector)}</td><td>${h(p.by)}</td><td class="muted">${ago(p.since)}</td></tr>`;
            })
            .join("")
        : `<tr><td colspan="5"><div class="empty">Nothing waits for approval.</div></td></tr>`;
      $$("#ap-rows tr.link").forEach((tr) =>
        tr.addEventListener("click", (e) => {
          if (!e.target.closest("a")) location.hash = tr.dataset.href;
        }),
      );
    },
  };
}

// ---------- bulk actions (faz-28/02) ----------
async function bulkStart(selector) {
  const sel = Object.entries(selector).map(([k, v]) => `${k}=${v}`).join(",") || "all devices";
  const plugin = prompt(`Restart which plugin on ${sel}? (filter the list by label, e.g. site=izmir, to narrow it)`, "");
  if (!plugin) return;
  const note = prompt("A note for the record (optional)", "");
  if (note === null) return;
  try {
    const b = await api("POST", "/actions", { action: "restart-plugin", plugin: plugin.trim(), selector, note });
    toast(b.state === "proposed" ? `Bulk action proposed for ${b.targets} devices: another admin approves it` : `Restart of ${plugin} sent to ${b.targets} devices`);
    location.hash = `#/actions/${b.id}`;
  } catch (e) {
    toast(e.message);
  }
}

const BK = [
  ["done", "Done", "good"],
  ["queued", "Queued", "neutral"],
  ["sent", "Sent", "neutral"],
  ["failed", "Failed", "bad"],
  ["expired", "Expired", "warn"],
];
function bkBar(b) {
  const total = BK.reduce((a, [k]) => a + (b.counts[k] || 0), 0) || 1;
  return `<div class="seg ro-seg">${BK.filter(([k]) => b.counts[k])
    .map(([k, l, cl]) => `<span class="${cl}" data-w="${(b.counts[k] / total) * 100}" title="${l}: ${b.counts[k]}"></span>`)
    .join("")}</div>`;
}
const bkState = (b) =>
  b.state === "proposed" ? '<span class="pill warn">proposed</span>' : b.state === "rejected" ? '<span class="pill">rejected</span>' : '<span class="pill good">sent</span>';

function bulksView() {
  return {
    mount(el) {
      setNav("#/actions", "<b>Actions</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Bulk actions</h1><p>One plugin restart for every device a label selector picks. Start one from Devices: filter by label, then "Bulk action".</p></div>
          <a class="btn" href="#/devices">${icon("chip")}Devices</a></div>
        <section class="card table-wrap"><table><thead><tr><th>Action</th><th>Devices</th><th>State</th><th>Targets</th><th>By</th><th>Made</th></tr></thead>
          <tbody id="bk-rows"></tbody></table></section>`;
    },
    async update() {
      const list = (await api("GET", "/actions")).bulk;
      $("#bk-rows").innerHTML = list.length
        ? list
            .map(
              (b) => `<tr class="link" data-href="#/actions/${h(b.id)}"><td><a class="ro-name" href="#/actions/${h(b.id)}">${h(b.action)} <span class="mono">${h(b.plugin)}</span></a><div class="did">${h(b.id)}</div></td>
                <td class="ro-prog">${bkBar(b)}<div class="k">${b.counts.done || 0} done of ${b.targets}${b.skipped ? ` · ${b.skipped} skipped` : ""}${b.counts.failed ? ` · <span class="bad-ink">${b.counts.failed} failed</span>` : ""}</div></td>
                <td>${bkState(b)}</td><td>${selText(b.selector)}</td><td>${h(b.created_by)}</td><td class="muted">${ago(b.created)}</td></tr>`,
            )
            .join("")
        : `<tr><td colspan="6"><div class="empty">No bulk action yet.</div></td></tr>`;
      $$("#bk-rows tr.link").forEach((tr) =>
        tr.addEventListener("click", (e) => {
          if (!e.target.closest("a")) location.hash = tr.dataset.href;
        }),
      );
      applyWidths($("#bk-rows"));
    },
  };
}

function bulkView(id) {
  return {
    mount(el) {
      setNav("#/actions", `<a href="#/actions">Actions</a><span class="faint">/</span><b class="mono">${h(id)}</b>`);
      el.innerHTML = `<div id="bk-head"></div><section class="card mt table-wrap"><table><thead><tr><th>Device</th><th>State</th><th>Result</th><th>Finished</th></tr></thead><tbody id="bk-devs"></tbody></table></section>`;
    },
    async update() {
      let b;
      try {
        b = await api("GET", `/actions/${encodeURIComponent(id)}`);
      } catch (e) {
        $("#bk-head").innerHTML = `<section class="card"><div class="card-b empty">${h(e.message)}</div></section>`;
        return;
      }
      const me = S.info && S.info.operator;
      const acts = [];
      // Four eyes: another admin approves; any admin or the proposer rejects.
      if (b.state === "proposed") {
        if (role() === "admin" && me !== b.created_by) acts.push(["approve", "Approve", "primary"]);
        if (role() === "admin" || me === b.created_by) acts.push(["reject", me === b.created_by ? "Withdraw" : "Reject", "danger"]);
      }
      $("#bk-head").innerHTML = `
        <div class="hero"><div><h1>${h(b.action)} <span class="mono">${h(b.plugin)}</span></h1>
          <p>${bkState(b)} · ${selText(b.selector)} · ${b.targets} devices · by ${h(b.created_by)} ${ago(b.created)}${b.note ? ` · ${h(b.note)}` : ""}${b.decided_by ? ` · ${b.state === "rejected" ? "rejected" : "approved"} by ${h(b.decided_by)}` : ""}</p></div>
          <div class="ro-acts">${acts.map(([a, l, c]) => `<button class="btn ${c}" data-act="${a}">${icon(a === "approve" ? "check" : "x")}${l}</button>`).join("")}</div></div>
        ${b.state === "proposed" ? `<div class="ro-reason">${icon("shield")}<div><b>Awaiting approval</b><div>No device is asked until an admin other than ${h(b.created_by)} approves it.</div></div></div>` : ""}
        ${b.skipped ? `<div class="hint">${b.skipped} of ${b.targets} skipped: gone, revoked, plugin removed or a restart already on its way.</div>` : ""}`;
      $$("#bk-head [data-act]").forEach((btn) =>
        btn.addEventListener("click", async () => {
          const a = btn.dataset.act;
          const note = prompt(a === "approve" ? "Approve: a note for the record (optional)" : "Reject: why? (optional)", "");
          if (note === null) return;
          try {
            await api("POST", `/actions/${encodeURIComponent(id)}/${a}`, { note });
            toast(a === "approve" ? "Bulk action approved: devices get it with their next heartbeat" : "Bulk action rejected");
            this.update();
          } catch (e) {
            toast(e.message);
          }
        }),
      );
      const rows = b.rows || [];
      $("#bk-devs").innerHTML = rows.length
        ? rows
            .map(
              (r) => `<tr class="link" data-href="#/devices/${h(r.device)}"><td><span class="mono">${h(r.name || r.device)}</span></td>
          <td><span class="pill ${r.state === "done" ? "good" : r.state === "failed" ? "bad" : r.state === "expired" ? "warn" : ""}">${h(r.state)}</span></td>
          <td class="muted">${h(r.result)}</td><td class="muted">${r.finished ? ago(r.finished) : "—"}</td></tr>`,
            )
            .join("")
        : `<tr><td colspan="4"><div class="empty">${b.state === "proposed" ? "Devices are asked once it is approved." : "No device action."}</div></td></tr>`;
      $$("#bk-devs tr.link").forEach((tr) => tr.addEventListener("click", () => (location.hash = tr.dataset.href)));
    },
  };
}

function configsView() {
  return {
    mount(el) {
      setNav("#/configs", "<b>Configuration</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Configuration</h1><p>Plugin configuration files, sent to the devices a label selector picks. Every change is a signed revision you can roll back.</p></div>
          <a class="btn primary" href="#/configs/new">${icon("plus")}New config</a></div>
        <section class="card table-wrap"><table><thead><tr><th>Config</th><th>Devices</th><th class="right">Revision</th><th>Targets</th><th>Updated</th></tr></thead>
          <tbody id="cf-rows"></tbody></table></section>`;
    },
    async update() {
      const list = (await api("GET", "/configs")).configs;
      $("#cf-rows").innerHTML = list.length
        ? list
            .map((c) => {
              const n = c.counts;
              return `<tr class="link" data-href="#/configs/${h(c.id)}"><td><a class="ro-name" href="#/configs/${h(c.id)}">${h(c.name)}</a><div class="did">${cfTitle(c)}</div></td>
                <td class="ro-prog">${cfBar(c)}<div class="k">${n.applied || 0} applied${n.pending ? ` · ${n.pending} pending` : ""}${n.failed ? ` · <span class="bad-ink">${n.failed} failed</span>` : ""}</div></td>
                <td class="right num">${c.rev ?? "—"}${c.pending ? ` <span class="pill warn" title="Revision ${c.pending.rev} waits for approval">proposed</span>` : ""}</td><td>${selText(c.selector)}</td><td class="muted">${ago(c.updated)}</td></tr>`;
            })
            .join("")
        : `<tr><td colspan="5"><div class="empty">No configuration yet. <a href="#/configs/new">Add a file</a> for a plugin on some devices.</div></td></tr>`;
      $$("#cf-rows tr.link").forEach((tr) =>
        tr.addEventListener("click", (e) => {
          if (!e.target.closest("a")) location.hash = tr.dataset.href;
        }),
      );
      applyWidths($("#cf-rows"));
    },
  };
}

function newConfigView() {
  let loaded = false;
  return {
    mount(el) {
      setNav("#/configs", `<a href="#/configs">Configuration</a><span class="faint">/</span><b>New</b>`);
      el.innerHTML = `
        <div class="hero"><div><h1>New config</h1><p>One file for one plugin. Devices verify the server's signature before they write it, then the plugin restarts with it.</p></div></div>
        <div class="grid g-3">
          <form class="card" id="c-form"><div class="card-b">
            <div class="form-row">
              <div class="field"><label for="c-plugin">Plugin</label><input class="input mono" id="c-plugin" list="c-plugins" placeholder="mqtt-bridge" required></div>
              <div class="field"><label for="c-file">File</label><input class="input mono" id="c-file" placeholder="bridge.toml" required></div>
              <div class="field"><label for="c-name">Name <span class="faint">(optional)</span></label><input class="input" id="c-name" placeholder="Broker for Izmir"></div>
            </div>
            <datalist id="c-plugins"></datalist>
            <div class="field mt"><label for="c-sel">Label selector <span class="faint">(empty: every device)</span></label><input class="input mono" id="c-sel" placeholder="site=izmir"></div>
            <div class="sel-hints" id="c-hints"></div>
            <div class="field mt"><label for="c-content">Content</label><textarea class="input mono editor" id="c-content" rows="14" spellcheck="false" placeholder="broker = &quot;mqtt://10.0.0.5:1883&quot;"></textarea></div>
            <div class="field mt"><label for="c-note">Note</label><input class="input" id="c-note" placeholder="What and why"></div>
            <div class="mt"><button class="btn primary" type="submit" id="c-go">${icon("check")}Create and send</button>
              <a class="btn ghost" href="#/configs">Cancel</a></div>
          </div></form>
          <section class="card"><div class="card-h"><h2>Goes to</h2></div><div class="card-b" id="c-prev"></div></section>
        </div>`;
      $("#c-form").addEventListener("submit", async (e) => {
        e.preventDefault();
        $("#c-go").disabled = true;
        try {
          const c = await api("POST", "/configs", {
            plugin: $("#c-plugin").value.trim(),
            file: $("#c-file").value.trim(),
            name: $("#c-name").value,
            selector: parseLabels($("#c-sel").value),
            content: $("#c-content").value,
            note: $("#c-note").value,
          });
          toast(c.pending ? `Config ${c.id} proposed: another admin approves revision 1` : `Config ${c.id} created: revision 1`);
          location.hash = `#/configs/${c.id}`;
        } catch (err) {
          toast(err.message);
          $("#c-go").disabled = false;
        }
      });
      let timer;
      $("#c-sel").addEventListener("input", () => {
        clearTimeout(timer);
        timer = setTimeout(() => this.preview(), 250);
      });
    },
    async update() {
      if (loaded) return;
      loaded = true;
      const rel = await api("GET", "/releases");
      $("#c-plugins").innerHTML = (rel.packages || []).map((p) => `<option value="${h(p.name)}">`).join("");
      $("#c-hints").innerHTML = ((S.summary && S.summary.top_labels) || []).map((l) => [`${l.key}=${l.value}`, l.devices])
        .map(([kv, n]) => `<button type="button" class="chip-btn" data-kv="${h(kv)}">${h(kv)} <span class="faint">${n}</span></button>`)
        .join("");
      $$("#c-hints [data-kv]").forEach((b) =>
        b.addEventListener("click", () => {
          const cur = parseLabels($("#c-sel").value);
          const [k, v] = b.dataset.kv.split("=");
          if (cur[k] === v) delete cur[k];
          else cur[k] = v;
          $("#c-sel").value = Object.entries(cur).map(([a, c]) => `${a}=${c}`).join(", ");
          this.preview();
        }),
      );
      this.preview();
    },
    async preview() {
      const sel = parseLabels($("#c-sel").value);
      $$("#c-hints [data-kv]").forEach((b) => {
        const [k, v] = b.dataset.kv.split("=");
        b.classList.toggle("on", sel[k] === v);
      });
      // The server matches the selector: a count and the first names.
      const seq = (this.seq = (this.seq || 0) + 1);
      const r = await api("GET", `/devices?${new URLSearchParams({ selector: selStr(sel), state: "active", sort: "name", limit: 12 })}`);
      if (seq !== this.seq) return;
      const match = r.devices;
      const total = r.total;
      $("#c-prev").innerHTML = `<div class="prev-big"><span class="num">${total}</span> device${total === 1 ? "" : "s"}</div>
        <div class="k">${selText(sel)}</div>
        <div class="sub-h">Devices</div>
        <div class="dev-list">${match
          .slice(0, 12)
          .map((d) => `<div>${statusHtml(devState(d))}<span class="mono">${h(d.name)}</span></div>`)
          .join("")}${total > match.length ? `<div class="faint">and ${total - match.length} more</div>` : ""}</div>
        <div class="hint mt">When several configs name the same plugin and file for a device, the one with the most specific selector is in effect.</div>`;
    },
  };
}

// A staged rollout of the current revision (faz-32/01): one step per wave.
function cfStaged(c) {
  const r = c.rollout;
  if (!r) return "";
  const n = (w) => Math.min(r.total, Math.max(1, Math.ceil((w * r.total) / 100)));
  const st = (i) => {
    if (r.state === "done" || i < r.wave) return "done";
    if (i > r.wave) return "waiting";
    return { running: "active", paused: "paused", halted: "halted" }[r.state];
  };
  const label = { done: "applied", waiting: "waiting", active: "rolling out", paused: "paused", halted: "halted" };
  const left = r.state === "running" && r.ok_since ? Math.max(0, r.ok_since + r.soak - Math.floor(Date.now() / 1000)) : null;
  const acts = [];
  if (r.state === "running") acts.push(["pause", "Pause", "", "pause"]);
  if (r.state === "paused" || r.state === "halted") acts.push(["resume", "Resume", "primary", "rocket"]);
  if (r.state !== "done" && r.prev) acts.push(["back", `Roll back to revision ${r.prev}`, "danger", "back"]);
  return `<section class="card mb" id="cf-stage"><div class="card-h"><h2>Revision ${r.rev} in waves</h2>
      <div class="right sub">${r.state === "done" ? "every wave applied" : `${r.reach} of ${r.total} device${r.total === 1 ? "" : "s"} reached`} · soak ${dur(r.soak)}${r.max_restarts ? ` · ≤ ${r.max_restarts} restarts` : ""}</div></div>
    <div class="card-b">
      ${r.state === "halted" ? `<div class="ro-reason bad">${icon("alert")}<div><b>Halted in wave ${r.wave + 1}</b><div>${h(r.reason)}. Devices not reached keep revision ${r.prev ?? "—"}.</div></div></div>` : ""}
      <ol class="waves">${r.waves
        .map(
          (w, i) => `<li class="wave ${st(i)}"><div class="wave-dot">${icon(st(i) === "done" ? "check" : st(i) === "halted" ? "x" : st(i) === "active" ? "rocket" : st(i) === "paused" ? "pause" : "clock")}</div>
          <div class="wave-t">Wave ${i + 1} · ${w}%</div>
          <div class="k">${n(w)} device${n(w) === 1 ? "" : "s"} · ${label[st(i)]}</div>
          <div class="k">${r.waves_at[i] ? `started ${ago(r.waves_at[i])}` : ""}${i === r.wave && left != null ? ` · next in ${dur(left)}` : ""}</div></li>`,
        )
        .join("")}</ol>
      ${acts.length ? `<div class="ro-acts mt">${acts.map(([a, l, k, ic]) => `<button class="btn ${k}" data-wact="${a}">${icon(ic)}${l}</button>`).join("")}</div>` : ""}
    </div></section>`;
}

function configView(id) {
  let cfg = null;
  let cmp = null; // revision compared with the current one
  return {
    mount(el) {
      setNav("#/configs", `<a href="#/configs">Configuration</a><span class="faint">/</span><b class="mono">${h(id)}</b>`);
      el.innerHTML = `<div id="cf-head"></div><div id="cf-body"><div class="empty">Loading…</div></div>`;
    },
    async update() {
      let c;
      try {
        c = await api("GET", `/configs/${encodeURIComponent(id)}`);
      } catch (e) {
        $("#cf-body").innerHTML = `<section class="card"><div class="card-b empty">${h(e.message)}</div></section>`;
        return;
      }
      const first = !cfg;
      const newRev = cfg && cfg.rev !== c.rev;
      cfg = c;
      // A first revision awaiting approval (faz-27/03) is the only one.
      const cur = c.revisions[0] || { rev: 0, content: c.pending ? c.pending.content : "", note: "", created_by: c.created_by };
      const next = Math.max(c.rev || 0, c.pending ? c.pending.rev : 0) + 1;
      const p = c.pending;
      const me = S.info && S.info.operator;
      const pacts = [];
      if (p) {
        if (role() === "admin" && me !== p.created_by) pacts.push(["approve", "Approve", "primary"]);
        if (role() === "admin" || me === p.created_by) pacts.push(["reject", me === p.created_by ? "Withdraw" : "Reject", "danger"]);
      }
      $("#cf-head").innerHTML = `
        <div class="hero"><div><h1>${h(c.name)}</h1>
          <p>${cfTitle(c)} · ${selText(c.selector)} · ${c.rev ? `revision ${c.rev}` : "no revision in effect"} · updated ${ago(c.updated)}</p></div>
          <button class="btn danger" id="cf-del">${icon("trash")}Delete</button></div>
        ${p ? `<div class="ro-reason">${icon("shield")}<div><b>Revision ${p.rev} awaits approval</b><div>Proposed by ${h(p.created_by)} ${ago(p.created)}${p.note ? ` · ${h(p.note)}` : ""}. No device gets it until an admin other than ${h(p.created_by)} approves it.</div>
          <div class="ro-acts mt">${pacts.map(([a, l, k]) => `<button class="btn ${k}" data-pact="${a}">${icon(a === "approve" ? "check" : "x")}${l}</button>`).join("")}</div></div></div>` : ""}
        ${cfStaged(c)}`;
      $$("#cf-head [data-wact]").forEach((b) =>
        b.addEventListener("click", async () => {
          const a = b.dataset.wact;
          try {
            if (a === "back") {
              const rev = c.rollout.prev;
              if (!confirm(`Send revision ${rev}'s content to every device at once (as revision ${next})?`)) return;
              await api("POST", `/configs/${encodeURIComponent(id)}/rollback`, { rev, note: `rollout of revision ${c.rev} undone` });
              toast(`Rolled back to revision ${rev}'s content`);
            } else {
              await api("POST", `/configs/${encodeURIComponent(id)}/rollout`, { action: a });
              toast(a === "pause" ? "Rollout paused: no further wave starts" : "Rollout resumed");
            }
            cmp = null;
            cfg = null;
            this.update();
          } catch (err) {
            toast(err.message);
          }
        }),
      );
      $$("#cf-head [data-pact]").forEach((b) =>
        b.addEventListener("click", async () => {
          const a = b.dataset.pact;
          const note = prompt(a === "approve" ? "Approve: a note for the record (optional)" : "Reject: why? (optional)", "");
          if (note === null) return;
          try {
            const r = await api("POST", `/configs/${encodeURIComponent(id)}/${a}`, { note });
            if (r.deleted) {
              toast("Proposal withdrawn: the config is gone");
              location.hash = "#/configs";
              return;
            }
            toast(a === "approve" ? `Revision ${r.rev} approved: devices get it with their next heartbeat` : "Proposal rejected");
            cmp = null;
            cfg = null;
            this.update();
          } catch (err) {
            toast(err.message);
          }
        }),
      );
      $("#cf-del").addEventListener("click", async () => {
        if (!confirm("Delete this config? Devices keep the file they have.")) return;
        try {
          await api("DELETE", `/configs/${encodeURIComponent(id)}`);
          toast("Config deleted");
          location.hash = "#/configs";
        } catch (e) {
          toast(e.message);
        }
      });
      const n = c.counts;
      const total = c.devices.filter((d) => d.state !== "overridden").length;
      const tiles = `
        <section class="card tile"><div class="tile-label">${icon("sliders")}Revision</div><div class="tile-value num">${c.rev ?? "—"}</div><div class="tile-foot">${h(cur.note || "no note")} · ${h(cur.created_by)}</div></section>
        <section class="card tile"><div class="tile-label">${icon("check")}Applied</div><div class="tile-value num">${n.applied || 0}<small>/ ${total}</small></div><div class="tile-foot ${n.applied === total && total ? "good" : ""}">${pct(n.applied || 0, total)}% on revision ${c.rev}</div></section>
        <section class="card tile"><div class="tile-label">${icon("clock")}Pending</div><div class="tile-value num">${(n.pending || 0) + (n.waiting_window || 0) + (n.missing_label || 0) + (n.waiting_wave || 0)}</div><div class="tile-foot">${n.missing_label ? `<span class="warn-ink">${n.missing_label} missing a label the file uses</span> · ` : ""}${n.waiting_window ? `${n.waiting_window} waiting for a maintenance window · ` : ""}${n.waiting_wave ? `${n.waiting_wave} waiting for their wave · ` : ""}offline, or plugin not installed</div></section>
        <section class="card tile"><div class="tile-label">${icon("alert")}Failed</div><div class="tile-value num">${n.failed || 0}</div><div class="tile-foot ${n.failed ? "bad" : ""}">refused or not written</div></section>`;
      const devRows = c.devices
        .sort((a, b) => ["failed", "missing_label", "pending", "waiting_window", "waiting_wave", "applied", "overridden"].indexOf(a.state) - ["failed", "missing_label", "pending", "waiting_window", "waiting_wave", "applied", "overridden"].indexOf(b.state) || a.name.localeCompare(b.name))
        .map(
          (d) => `<tr class="link" data-href="#/devices/${h(d.id)}"><td><span class="mono">${h(d.name)}</span></td>
          <td><span class="cf-st ${d.state}"><i></i>${h(CF.find(([k]) => k === d.state)?.[1] || d.state)}</span></td>
          <td class="right num">${d.rev ?? "—"}</td><td class="muted">${h(d.error) || ""}</td><td class="muted">${ago(d.last_seen)}</td></tr>`,
        )
        .join("");
      if (first) {
        $("#cf-body").innerHTML = `
          <div class="grid g-4" id="cf-tiles"></div>
          <div class="grid g-3 mt">
            <section class="card"><div class="card-h"><h2>Edit</h2><div class="right sub" id="cf-dirty"></div></div>
              <form class="card-b" id="cf-form">
                <textarea class="input mono editor" id="cf-text" rows="16" spellcheck="false"></textarea>
                <div class="form-row mt cf-save"><div class="field"><label for="cf-note">Note</label><input class="input" id="cf-note" placeholder="What and why"></div>
                  <div class="field"><label for="cf-waves">Waves, % of devices</label><input class="input" id="cf-waves" placeholder="e.g. 10, 50" title="Empty: every device at once"></div>
                  <div class="field"><label for="cf-soak">Soak per wave, min</label><input class="input num" id="cf-soak" type="number" min="0" value="10"></div>
                  <div><button class="btn primary" type="submit" id="cf-go" disabled>${icon("check")}Save as revision ${next}</button></div></div>
              </form></section>
            <section class="card"><div class="card-h"><h2>Revisions</h2></div><div class="card-b"><ol class="revs" id="cf-revs"></ol></div></section>
          </div>
          <section class="card mt" id="cf-diff-card"><div class="card-h"><h2 id="cf-diff-h">Changes</h2>
              <div class="right"><span class="sub" id="cf-diff-n"></span><select class="input" id="cf-diff-dev" aria-label="Compare as" hidden></select></div></div><div class="card-b" id="cf-diff"></div></section>
          <section class="card mt" id="cf-fill-card"><div class="card-h"><h2>What a device gets</h2>
              <div class="right"><select class="input" id="cf-fill-dev" aria-label="Device"></select></div></div>
            <div class="card-b"><p class="muted cf-fill-hint">Write <code>\${label:KEY}</code> in the file and each device gets the value of its own label KEY, for example <code>\${label:site}</code>; <code>$\${label:</code> writes it as it is. A device without the label gets nothing. When a label changes, the device gets the new text without a new revision.</p>
              <div id="cf-fill"></div></div></section>
          <section class="card mt table-wrap"><table><thead><tr><th>Device</th><th>State</th><th class="right">Revision</th><th>Error</th><th>Last seen</th></tr></thead><tbody id="cf-devs"></tbody></table></section>`;
        $("#cf-text").value = cur.content;
        $("#cf-text").addEventListener("input", () => {
          const dirty = $("#cf-text").value !== (cfg.revisions[0] ? cfg.revisions[0].content : "");
          $("#cf-go").disabled = !dirty;
          $("#cf-dirty").textContent = dirty ? "unsaved changes" : "";
          this.drawDiff();
          clearTimeout(this.fillT);
          this.fillT = setTimeout(() => this.drawFill(), 300);
        });
        const picks = c.devices.filter((d) => d.state !== "overridden").sort((a, b) => a.name.localeCompare(b.name));
        $("#cf-fill-dev").innerHTML = picks.length
          ? picks.map((d) => `<option value="${h(d.id)}">${h(d.name)}</option>`).join("")
          : `<option value="">No device</option>`;
        $("#cf-fill-dev").addEventListener("change", () => this.drawFill());
        // With label variables, the change as one device gets it (faz-33/01).
        const dsel = $("#cf-diff-dev");
        dsel.hidden = !(c.keys && c.keys.length && picks.length);
        dsel.innerHTML = `<option value="">The file as written</option>` + picks.map((d) => `<option value="${h(d.id)}">As ${h(d.name)} gets it</option>`).join("");
        dsel.addEventListener("change", () => this.drawDiff());
        this.drawFill();
        $("#cf-form").addEventListener("submit", async (e) => {
          e.preventDefault();
          $("#cf-go").disabled = true;
          try {
            const body = { content: $("#cf-text").value, note: $("#cf-note").value };
            const waves = $("#cf-waves").value.split(/[\s,%]+/).filter(Boolean).map(Number);
            if (waves.length) {
              body.waves = waves;
              body.soak = Math.round(Number($("#cf-soak").value || 0) * 60);
            }
            const r = await api("POST", `/configs/${encodeURIComponent(id)}/revisions`, body);
            toast(r.pending && r.pending.rev > (r.rev || 0) ? `Revision ${r.pending.rev} proposed: another admin approves it` : `Revision ${r.rev} saved: devices get it with their next heartbeat`);
            $("#cf-note").value = "";
            cmp = null;
            cfg = null;
            this.update();
          } catch (err) {
            toast(err.message);
            $("#cf-go").disabled = false;
          }
        });
      } else if (newRev) {
        $("#cf-text").value = cur.content;
      }
      $("#cf-tiles").innerHTML = tiles;
      $("#cf-go").innerHTML = `${icon("check")}${S.info && S.info.require_approval ? "Propose" : "Save as"} revision ${next}`;
      // One proposal at a time: the server answers 409 to a second.
      if (p) $("#cf-go").disabled = true;
      $("#cf-revs").innerHTML = c.revisions
        .map(
          (r, i) => `<li class="rev ${r.rev === cmp ? "on" : ""}"><div class="rev-n num">${r.rev}</div>
          <div class="rev-b"><div>${h(r.note || (i === 0 ? "current" : "no note"))}${i === 0 ? ' <span class="pill good">current</span>' : ""}</div>
            <div class="k">${h(r.created_by)} · ${ago(r.created)} · <span class="mono">${h(r.sha256.slice(0, 10))}</span></div></div>
          ${i ? `<div class="rev-a"><button class="btn ghost" data-cmp="${r.rev}" title="Compare with the current revision">Compare</button>
            <button class="btn" data-back="${r.rev}" title="Make a new revision with this content">${icon("back")}Restore</button></div>` : ""}</li>`,
        )
        .join("");
      $$("#cf-revs [data-cmp]").forEach((b) =>
        b.addEventListener("click", () => {
          cmp = Number(b.dataset.cmp);
          $$("#cf-revs .rev").forEach((li) => li.classList.toggle("on", li.contains(b)));
          this.drawDiff();
        }),
      );
      $$("#cf-revs [data-back]").forEach((b) =>
        b.addEventListener("click", async () => {
          const rev = Number(b.dataset.back);
          if (!confirm(`Send revision ${rev}'s content to the devices again (as revision ${next})?`)) return;
          try {
            const r = await api("POST", `/configs/${encodeURIComponent(id)}/rollback`, { rev });
            toast(r.pending && r.pending.rev > (r.rev || 0) ? `Rollback proposed as revision ${r.pending.rev}: another admin approves it` : `Rolled back: revision ${r.rev} has revision ${rev}'s content`);
            cmp = null;
            cfg = null;
            this.update();
          } catch (err) {
            toast(err.message);
          }
        }),
      );
      $("#cf-devs").innerHTML = devRows || `<tr><td colspan="5"><div class="empty">No device matches the selector.</div></td></tr>`;
      $$("#cf-devs tr.link").forEach((tr) => tr.addEventListener("click", () => (location.hash = tr.dataset.href)));
      this.drawDiff();
    },
    drawDiff() {
      const cur = cfg.revisions[0] || { rev: 0, content: "" };
      const text = $("#cf-text").value;
      const count = (d) => {
        const a = d ? d.filter(([k]) => k === "+").length : 0;
        const r = d ? d.filter(([k]) => k === "-").length : 0;
        $("#cf-diff-n").innerHTML = a || r ? `<span class="good-ink">+${a}</span> <span class="bad-ink">−${r}</span>` : "";
      };
      $("#cf-diff-dev").disabled = false;
      if (text !== cur.content && !(cfg.pending && !cfg.revisions.length && text === cfg.pending.content)) {
        $("#cf-diff-h").textContent = `Unsaved changes against revision ${cur.rev}`;
        $("#cf-diff-dev").disabled = true;
        const d = lineDiff(cur.content, text);
        count(d);
        $("#cf-diff").innerHTML = diffHtml(d);
        return;
      }
      // What waits for approval comes first: the approver reads this (faz-33/01).
      let from, to, title;
      if (cmp == null && cfg.pending) {
        from = cur;
        to = cfg.pending;
        title = cur.rev ? `Proposed revision ${to.rev} against revision ${cur.rev}` : `Proposed revision ${to.rev}`;
      } else {
        from = cmp != null ? cfg.revisions.find((r) => r.rev === cmp) : cfg.revisions[1];
        to = cur;
        title = from ? `Revision ${from.rev} → ${cur.rev}` : "Changes";
      }
      $("#cf-diff-h").textContent = title;
      if (!from) {
        count(null);
        $("#cf-diff").innerHTML = `<div class="empty">Revision 1: nothing to compare with yet.</div>`;
        return;
      }
      const dev = $("#cf-diff-dev").hidden ? "" : $("#cf-diff-dev").value;
      if (!dev) {
        const d = lineDiff(from.content, to.content);
        count(d);
        $("#cf-diff").innerHTML = diffHtml(d);
        return;
      }
      // Filled on the server, as the device would get each revision.
      const seq = (this.diffSeq = (this.diffSeq || 0) + 1);
      api("GET", `/configs/${encodeURIComponent(id)}/diff?from=${from.rev}&to=${to.rev}&device=${encodeURIComponent(dev)}`)
        .then((v) => {
          if (seq !== this.diffSeq) return;
          $("#cf-diff-h").textContent = `${title} · as ${v.device.name} gets it`;
          $("#cf-diff-n").innerHTML = v.added || v.removed ? `<span class="good-ink">+${v.added}</span> <span class="bad-ink">−${v.removed}</span>` : "";
          $("#cf-diff").innerHTML = hunksHtml(v.hunks);
        })
        .catch((e) => {
          if (seq !== this.diffSeq) return;
          count(null);
          $("#cf-diff").innerHTML = `<div class="cf-fill-err warn-ink">${icon("alert")}${h(e.message)}</div>`;
        });
    },
    // The editor's text filled with one device's labels (faz-31/02).
    async drawFill() {
      const dev = $("#cf-fill-dev").value;
      const out = $("#cf-fill");
      if (!dev) {
        out.innerHTML = `<div class="empty">No device matches the selector.</div>`;
        return;
      }
      const seq = (this.fillSeq = (this.fillSeq || 0) + 1);
      let r;
      try {
        r = await api("POST", `/configs/${encodeURIComponent(id)}/preview`, { device: dev, content: $("#cf-text").value });
      } catch (e) {
        if (seq === this.fillSeq) out.innerHTML = `<div class="cf-fill-err bad-ink">${icon("alert")}${h(e.message)}</div>`;
        return;
      }
      if (seq !== this.fillSeq) return;
      const used = r.keys.length ? `Uses ${r.keys.map((k) => `<span class="mono">${h(k)}</span>`).join(", ")}` : "No label variables: every device gets the same text";
      out.innerHTML = r.missing
        ? `<div class="cf-fill-err warn-ink">${icon("alert")}${h(r.name)} has no label <span class="mono">${h(r.missing)}</span>: it does not get this file until it has one.</div>`
        : `<div class="sub cf-fill-k">${used}</div><pre class="code cf-fill-out">${h(r.content)}</pre>`;
    },
  };
}

// ---------- sites (faz-31/01) ----------
// Each value of the `serve --history-by` label side by side: now, the last
// day's online share and a chart of it on one shared 0–100 % axis, and the
// devices that need a look.
function siteChart(site, v) {
  const W = 300,
    H = 64,
    T = 4,
    B = 4;
  const n = site.chart.length;
  const x = (i) => (i / (n - 1)) * W;
  const y = (p) => T + (1 - p / 100) * (H - T - B);
  let marks = "";
  let run = [];
  const flush = () => {
    if (run.length > 1) {
      const line = run.map(([i, p], k) => `${k ? "L" : "M"}${x(i).toFixed(1)},${y(p).toFixed(1)}`).join("");
      marks += `<path class="area1" d="${line}L${x(run[run.length - 1][0]).toFixed(1)},${y(0)}L${x(run[0][0]).toFixed(1)},${y(0)}Z"/><path class="line l1" d="${line}"/>`;
    } else if (run.length === 1) marks += `<circle class="dot d1" r="2.5" cx="${x(run[0][0])}" cy="${y(run[0][1])}"/>`;
    run = [];
  };
  site.chart.forEach((p, i) => (p === null ? flush() : run.push([i, p])));
  flush();
  const grid = [100, 50, 0].map((p) => `<line class="${p ? "gridline" : "baseline"}" x1="0" x2="${W}" y1="${y(p)}" y2="${y(p)}"/>`).join("");
  return `<svg class="site-chart" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img"
      aria-label="${h(site.value)}: online share over the last 24 hours, ${site.online_share_24h ?? "no data"}%" data-site="${h(site.value)}">
      ${grid}${marks}<line class="cross" y1="${T}" y2="${H - B}" visibility="hidden"/>
      <rect x="0" y="0" width="${W}" height="${H}" fill="transparent" class="hit"/></svg>`;
}

// The monthly availability report (faz-32/02): per site, the share of
// device time online, the worst day and the outages; printable.
// A month that is over is frozen (faz-33/02): when, and whether the copy
// still has the digests the audit trail recorded.
function frozenBox(f) {
  if (!f) return `<div class="sr-frozen live no-print">${icon("clock")}<div><b>Month in progress</b> · figures move until the month is over; then the server freezes them once and records their SHA-256 in the audit trail.</div></div>`;
  const when = new Date(f.time * 1000).toISOString().slice(0, 16).replace("T", " ");
  return f.intact
    ? `<div class="sr-frozen">${icon("shield")}<div><b>Frozen ${h(when)} UTC</b> · these figures no longer change. SHA-256 JSON <span class="mono">${h(f.json_sha256.slice(0, 16))}…</span>, CSV <span class="mono">${h(f.csv_sha256.slice(0, 16))}…</span>, as recorded in the audit trail (event <span class="mono">sites.report</span>).</div></div>`
    : `<div class="sr-frozen bad">${icon("alert")}<div><b>Changed after it was frozen</b> · the stored copy no longer has the SHA-256 recorded on ${h(when)} UTC. Compare with the <span class="mono">sites.report</span> event in the audit trail.</div></div>`;
}
function siteReportView(month) {
  let shown = null;
  const open = new Set(); // sites whose devices are shown (faz-33/03)
  const share = (v) => (v == null ? "—" : `${v.toFixed(v >= 99.95 || v === 0 ? 1 : 2)}%`);
  const tone = (v) => (v == null ? "" : v >= 99.5 ? "good" : v >= 97 ? "warn" : "bad");
  return {
    mount(el) {
      setNav("#/sites", `<a href="#/sites">Sites</a><span class="faint">/</span><b>Monthly report</b>`);
      el.innerHTML = `<div id="sr"><div class="empty">Loading…</div></div>`;
    },
    async update() {
      let r;
      try {
        r = await api("GET", `/sites/report${month ? `?month=${encodeURIComponent(month)}` : ""}`);
      } catch (e) {
        $("#sr").innerHTML = `<section class="card"><div class="card-b empty">${h(e.message)}</div></section>`;
        return;
      }
      const key = JSON.stringify(r);
      if (key === shown) return;
      shown = key;
      const months = [...new Set([...r.months, r.month])].sort().reverse();
      const sites = [...r.sites].sort((a, b) => (a.online ?? 101) - (b.online ?? 101) || a.value.localeCompare(b.value));
      const f = r.fleet;
      const rows = sites
        .map(
          (x) => `<tr class="link sr-row" data-site="${h(x.value)}" title="Show the devices that pulled ${h(x.value)} down"><td><span class="sr-caret">${icon("chev")}</span><b>${h(x.value)}</b></td>
          <td><div class="sr-share"><span class="num ${tone(x.online)}-ink">${share(x.online)}</span><span class="bar"><i class="${tone(x.online)}" data-w="${x.online ?? 0}"></i></span></div></td>
          <td class="right num">${share(x.problems)}</td>
          <td class="right num">${x.outages}</td>
          <td class="right num">${x.offline_device_hours}</td>
          <td>${x.worst_day ? `<span class="mono">${h(x.worst_day.date)}</span> <span class="num ${tone(x.worst_day.online)}-ink">${share(x.worst_day.online)}</span>` : "—"}</td>
          <td class="right num muted">${share(x.measured)}</td></tr>`,
        )
        .join("");
      $("#sr").innerHTML = `
        <div class="hero"><div><h1>Availability · ${h(r.month)}</h1>
          <p>Share of device time online per value of the <span class="mono">${h(r.by)}</span> label, ${h(r.from)} to ${h(r.to)} (UTC). Counted while the server runs; “measured” is the share of the month it did.</p></div>
          <div class="ro-acts no-print"><select class="input" id="sr-month" aria-label="Month">${months.map((m) => `<option ${m === r.month ? "selected" : ""}>${h(m)}</option>`).join("")}</select>
            <a class="btn" href="/api/v1/sites/report?month=${encodeURIComponent(r.month)}&format=csv" download>${icon("down")}CSV</a>
            ${r.frozen && !scoped() ? `<a class="btn" href="/api/v1/sites/report?month=${encodeURIComponent(r.month)}&format=frozen" download title="The JSON as frozen: its SHA-256 is in the audit trail">${icon("down")}JSON</a>` : ""}
            <button class="btn primary" id="sr-print">${icon("print")}Print</button></div></div>
        ${frozenBox(r.frozen)}
        ${f ? `<div class="grid g-4">
          <section class="card tile"><div class="tile-label">${icon("pulse")}Fleet online</div><div class="tile-value num">${share(f.online)}</div><div class="tile-foot">${f.device_hours.toLocaleString()} device-hours counted</div></section>
          <section class="card tile"><div class="tile-label">${icon("alert")}Outages</div><div class="tile-value num">${f.outages}</div><div class="tile-foot">devices that went offline</div></section>
          <section class="card tile"><div class="tile-label">${icon("clock")}Offline</div><div class="tile-value num">${f.offline_device_hours.toLocaleString()}<small> h</small></div><div class="tile-foot">device-hours</div></section>
          <section class="card tile"><div class="tile-label">${icon("check")}Measured</div><div class="tile-value num">${share(f.measured)}</div><div class="tile-foot">${r.frozen ? "of the month" : "of the month so far"}</div></section></div>` : ""}
        <section class="card mt table-wrap"><table class="sr-table"><thead><tr><th>${h(r.by)}</th><th>Online</th><th class="right">With a problem</th><th class="right">Outages</th><th class="right">Offline device-h</th><th>Worst day</th><th class="right">Measured</th></tr></thead>
          <tbody>${rows || `<tr><td colspan="7"><div class="empty">No data for ${h(r.month)}: days are counted from the first sample with <span class="mono">--history-by</span>.</div></td></tr>`}</tbody></table></section>
        <p class="faint sr-note">Edgeslot Fleet · ${r.frozen ? `frozen ${new Date(r.frozen.time * 1000).toISOString().slice(0, 16).replace("T", " ")} UTC, SHA-256 ${h(r.frozen.json_sha256.slice(0, 16))}… (JSON) · printed` : "generated"} ${new Date().toISOString().slice(0, 16).replace("T", " ")} UTC · sorted by online share, lowest first</p>`;
      $$("#sr .bar i").forEach((i) => (i.style.width = `${i.dataset.w}%`));
      $("#sr-month").addEventListener("change", (e) => (location.hash = `#/sites/report/${e.target.value}`));
      $("#sr-print").addEventListener("click", () => window.print());
      // A site's worst devices under its row: from each device's own last
      // 35 days, by its label now.
      const devs = async (tr) => {
        const site = tr.dataset.site;
        tr.classList.add("on");
        const row = document.createElement("tr");
        row.className = "sr-devs";
        row.innerHTML = `<td colspan="7"><div class="empty">Loading…</div></td>`;
        tr.after(row);
        let v;
        try {
          v = (await api("GET", `/sites/report?month=${encodeURIComponent(r.month)}&site=${encodeURIComponent(site)}`)).site;
        } catch (e) {
          row.innerHTML = `<td colspan="7"><div class="empty">${h(e.message)}</div></td>`;
          return;
        }
        const list = v.devices
          .map(
            (d) => `<tr><td><a class="mono" href="#/devices/${encodeURIComponent(d.id)}">${h(d.name)}</a></td>
              <td><div class="sr-share"><span class="num ${tone(d.online)}-ink">${share(d.online)}</span><span class="bar"><i class="${tone(d.online)}" data-w="${d.online ?? 0}"></i></span></div></td>
              <td class="right num">${d.offline_hours}</td><td class="right num">${d.outages}</td><td class="right num">${d.longest_outage_min ? dur(d.longest_outage_min * 60) : "—"}</td><td class="right num muted">${d.days}</td></tr>`,
          )
          .join("");
        const more = v.counted > v.devices.length ? ` · the ${v.devices.length} lowest of ${v.counted}` : "";
        row.innerHTML = `<td colspan="7"><div class="sr-devs-b">
          <div class="sub">Devices of ${h(site)}, lowest online share first${more} · from ${v.from ? h(v.from) : "—"}: each device's last ${v.kept_days} days are kept, by its <span class="mono">${h(r.by)}</span> label now; not part of the frozen copy.</div>
          ${list ? `<table class="sr-dev-t"><thead><tr><th>Device</th><th>Online</th><th class="right">Offline h</th><th class="right">Outages</th><th class="right">Longest</th><th class="right">Days</th></tr></thead><tbody>${list}</tbody></table>` : `<div class="empty">No device of ${h(site)} has days counted in ${h(r.month)}.</div>`}</div></td>`;
        row.querySelectorAll(".bar i").forEach((i) => (i.style.width = `${i.dataset.w}%`));
      };
      $$("#sr tr.sr-row").forEach((tr) => {
        if (open.has(tr.dataset.site)) devs(tr);
        tr.addEventListener("click", (e) => {
          if (e.target.closest("a")) return;
          const site = tr.dataset.site;
          if (open.has(site)) {
            open.delete(site);
            tr.classList.remove("on");
            if (tr.nextElementSibling && tr.nextElementSibling.classList.contains("sr-devs")) tr.nextElementSibling.remove();
          } else {
            open.add(site);
            devs(tr);
          }
        });
      });
    },
  };
}

function sitesView() {
  let sort = "attention";
  let data = null;
  return {
    mount(el) {
      setNav("#/sites", "<b>Sites</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Sites</h1><p id="s-intro">Every site side by side: where devices are offline or failing now, and how much of the last day they were online.</p></div>
          <a class="btn" href="#/sites/report">${icon("clock")}Monthly report</a></div>
        <div class="toolbar"><span class="muted">Sort by</span><div class="seg-ctl" id="s-sort">
          <button data-s="attention" class="on">Needs attention</button><button data-s="share">Online share</button><button data-s="name">Name</button></div>
          <span class="right faint" id="s-n"></span></div>
        <div class="sites-grid" id="s-list"></div>`;
      $$("#s-sort button").forEach((b) =>
        b.addEventListener("click", () => {
          sort = b.dataset.s;
          $$("#s-sort button").forEach((x) => x.classList.toggle("on", x === b));
          this.render();
        }),
      );
    },
    async update() {
      data = await api("GET", "/sites");
      this.render();
    },
    render() {
      if (!data) return;
      const list = $("#s-list");
      if (!data.by) {
        $("#s-sort").parentElement.hidden = true;
        list.className = "";
        list.innerHTML = `<section class="card"><div class="empty">Sites are counted when the server runs with
          <span class="mono">--history-by site</span> (or another label every device has). Start it that way and
          this page fills from the next sample on.</div></section>`;
        return;
      }
      const by = data.by;
      $("#s-intro").innerHTML = `Every value of the <span class="mono">${h(by)}</span> label side by side: where devices are offline or failing now, and how much of the last day they were online.`;
      const sites = [...data.sites];
      if (sort === "name") sites.sort((a, b) => a.value.localeCompare(b.value));
      if (sort === "share") sites.sort((a, b) => (a.online_share_24h ?? 101) - (b.online_share_24h ?? 101) || a.value.localeCompare(b.value));
      const devices = sites.reduce((n, s) => n + s.devices, 0);
      $("#s-n").textContent = `${sites.length} site${sites.length === 1 ? "" : "s"} · ${devices} device${devices === 1 ? "" : "s"}`;
      if (!sites.length) {
        list.innerHTML = `<section class="card"><div class="empty">No device has the <span class="mono">${h(by)}</span> label yet. Set it on the Groups page.</div></section>`;
        return;
      }
      list.innerHTML = sites
        .map((s) => {
          const state = [
            s.offline ? `<span class="pill bad">${icon("ban")}${s.offline} offline</span>` : "",
            s.problems ? `<span class="pill warn">${icon("alert")}${s.problems} failing</span>` : "",
            !s.offline && !s.problems ? `<span class="pill good">${icon("check")}All healthy</span>` : "",
          ].join("");
          const worst = s.worst.length
            ? `<ul class="site-worst">${s.worst
                .map(
                  (d) => `<li><a href="#/devices/${encodeURIComponent(d.id)}">${h(d.name || d.id)}</a>
                  <span class="${d.state === "offline" ? "bad-ink" : "warn-ink"}">${d.state === "offline" ? "offline" : "plugin failing"}</span>
                  <span class="faint">${d.last_seen ? ago(d.last_seen) : "never"}</span></li>`,
                )
                .join("")}${s.offline + s.problems > s.worst.length ? `<li class="faint">and ${s.offline + s.problems - s.worst.length} more</li>` : ""}</ul>`
            : "";
          return `<section class="card site"><div class="card-h"><div class="pkg-ic">${icon("pin")}</div>
              <div><h2><span class="faint mono">${h(by)}=</span>${h(s.value)}</h2><div class="sub">${s.online} of ${s.devices} online</div></div>
              <a class="btn ghost right" href="#/devices" data-q="${h(s.value === "(other)" ? "" : `${by}=${s.value}`)}">${icon("chip")}Devices</a></div>
            <div class="card-b">
              <div class="site-state">${state}</div>
              <div class="site-share"><span class="num big">${s.online_share_24h === null ? "–" : `${s.online_share_24h}<small>%</small>`}</span><span class="faint">online, last 24 h</span></div>
              ${siteChart(s, data)}
              <div class="site-axis faint"><span>${clock(data.time - data.window)}</span><span>now</span></div>
              ${worst}
            </div></section>`;
        })
        .join("");
      $$("#s-list [data-q]").forEach((a) => a.addEventListener("click", () => Object.assign(S.filter, { q: a.dataset.q, state: "all", page: 0 })));
      // Hover: the 15-minute bucket under the pointer.
      const tip = $("#tip");
      $$("#s-list .site-chart").forEach((svg) => {
        const site = sites.find((s) => s.value === svg.dataset.site);
        const cross = $(".cross", svg);
        $(".hit", svg).addEventListener("mousemove", (ev) => {
          const r = svg.getBoundingClientRect();
          const n = site.chart.length;
          const i = Math.max(0, Math.min(n - 1, Math.round(((ev.clientX - r.left) / r.width) * (n - 1))));
          const cx = (i / (n - 1)) * 300;
          cross.setAttribute("x1", cx);
          cross.setAttribute("x2", cx);
          cross.setAttribute("visibility", "visible");
          const t = data.time - data.window + i * data.bucket;
          const p = site.chart[i];
          tip.innerHTML = `<div class="t-h">${clock(t)}–${clock(t + data.bucket)}</div>
            <div class="t-r"><i class="c1"></i>Online<b>${p === null ? "no samples" : `${p}%`}</b></div>`;
          tip.classList.add("on");
          tip.style.left = `${Math.min(ev.clientX + 14, window.innerWidth - 220)}px`;
          tip.style.top = `${ev.clientY + 14}px`;
        });
        $(".hit", svg).addEventListener("mouseleave", () => {
          cross.setAttribute("visibility", "hidden");
          tip.classList.remove("on");
        });
      });
    },
  };
}

// ---------- groups ----------
// The rows of a label import (faz-30/02): a header `device,<label>,...`,
// then a device id or name and its values; quotes as in RFC 4180.
function csvRows(text) {
  const lines = [];
  let row = [], cell = "", q = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (q) {
      if (c === '"' && text[i + 1] === '"') { cell += '"'; i++; }
      else if (c === '"') q = false;
      else cell += c;
    } else if (c === '"') q = true;
    else if (c === ",") { row.push(cell); cell = ""; }
    else if (c === "\n" || c === "\r") {
      if (c === "\r" && text[i + 1] === "\n") i++;
      row.push(cell); lines.push(row); row = []; cell = "";
    } else cell += c;
  }
  if (cell || row.length) { row.push(cell); lines.push(row); }
  const body = lines.filter((r) => r.some((c) => c.trim()));
  if (body.length < 2) throw new Error("A header row and at least one device are needed.");
  const keys = body[0].slice(1).map((k) => k.trim());
  if (!keys.length || keys.some((k) => !k)) throw new Error("The header names a label in every column after the first.");
  if (body.length - 1 > 10000) throw new Error("At most 10 000 devices in one import.");
  return body.slice(1).map((r) => {
    const labels = {};
    keys.forEach((k, i) => {
      const v = (r[i + 1] || "").trim();
      if (v) labels[k] = v;
    });
    return { device: (r[0] || "").trim(), labels };
  }).filter((r) => r.device && Object.keys(r.labels).length);
}

function groupsView() {
  let by = null;
  return {
    mount(el) {
      setNav("#/groups", "<b>Groups</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Groups</h1><p>The fleet by label: sites, lines, customers. Change many devices at once; every change lands in the audit trail.</p></div></div>
        <div class="toolbar"><span class="muted">Group by</span><div class="seg-ctl" id="g-keys"></div></div>
        <div class="grid g-2" id="g-list"></div>
        <section class="card mt"><div class="card-h"><h2>Bulk change</h2><div class="right sub" id="b-count"></div></div>
          <form class="card-b" id="b-form">
            <div class="form-row">
              <div class="field"><label for="b-sel">Devices (label selector)</label><input class="input mono" id="b-sel" placeholder="site=izmir" required></div>
              <div class="field"><label for="b-add">Set labels</label><input class="input mono" id="b-add" placeholder="line=2, customer=acme"></div>
              <div class="field"><label for="b-rm">Remove labels</label><input class="input mono" id="b-rm" placeholder="old-key"></div>
              <div class="field"><label for="b-ch">Channel</label><select class="input" id="b-ch"><option value="">keep</option><option>stable</option><option>canary</option><option>beta</option></select></div>
            </div>
            <div class="mt"><button class="btn primary" type="submit" id="b-go">${icon("check")}Apply</button>
              <span class="hint">Use <span class="mono">*</span> as the selector for every device.</span></div>
          </form></section>
        <section class="card mt"><div class="card-h"><h2>Import labels</h2><div class="right sub" id="i-sum"></div></div>
          <div class="card-b">
            <p class="muted">A CSV file: the first column a device id or name, a header row naming the labels, e.g. <span class="mono">device,site,line</span>. An empty cell leaves that label as it is.</p>
            <div class="form-row"><div class="field"><label for="i-file">CSV file</label><input class="input" type="file" id="i-file" accept=".csv,text/csv"></div></div>
            <div id="i-prev"></div>
            <div class="mt"><button class="btn primary" id="i-go" disabled>${icon("check")}Apply import</button></div>
          </div></section>`;
      let rows = [];
      $("#i-file").addEventListener("change", async (e) => {
        const f = e.target.files[0];
        rows = [];
        $("#i-go").disabled = true;
        if (!f) return;
        try {
          rows = csvRows(await f.text());
        } catch (err) {
          $("#i-prev").innerHTML = `<div class="empty">${h(err.message)}</div>`;
          return;
        }
        const keys = [...new Set(rows.flatMap((r) => Object.keys(r.labels)))];
        $("#i-sum").textContent = `${rows.length} row${rows.length === 1 ? "" : "s"} · ${keys.join(", ")}`;
        $("#i-prev").innerHTML = `<table class="tbl"><thead><tr><th>Device</th><th>Labels</th></tr></thead><tbody>${rows
          .slice(0, 8)
          .map((r) => `<tr><td class="mono">${h(r.device)}</td><td class="mono">${h(Object.entries(r.labels).map(([k, v]) => `${k}=${v}`).join(", "))}</td></tr>`)
          .join("")}${rows.length > 8 ? `<tr><td colspan="2" class="faint">and ${rows.length - 8} more</td></tr>` : ""}</tbody></table>`;
        $("#i-go").disabled = !rows.length;
      });
      $("#i-go").addEventListener("click", async () => {
        if (!confirm(`Apply labels to ${rows.length} device${rows.length === 1 ? "" : "s"}?`)) return;
        try {
          const r = await api("POST", "/devices/bulk", { rows });
          toast(`${r.changed} device${r.changed === 1 ? "" : "s"} changed${r.unknown.length ? `, ${r.unknown.length} not found: ${r.unknown.slice(0, 5).join(", ")}` : ""}`);
          refresh();
        } catch (err) {
          toast(err.message);
        }
      });
      const count = async () => {
        const v = $("#b-sel").value.trim();
        const sel = v === "*" ? {} : parseLabels(v);
        const n = v ? (await api("GET", `/devices?${new URLSearchParams({ selector: selStr(sel), state: "active", limit: 0 })}`)).total : 0;
        $("#b-count").textContent = v ? `${n} device${n === 1 ? "" : "s"} match` : "";
        return [sel, n];
      };
      let ct;
      $("#b-sel").addEventListener("input", () => {
        clearTimeout(ct);
        ct = setTimeout(count, 250);
      });
      $("#b-form").addEventListener("submit", async (e) => {
        e.preventDefault();
        const [selector, n] = await count();
        const body = { selector, labels: parseLabels($("#b-add").value) };
        const rm = $("#b-rm").value.split(",").map((x) => x.trim()).filter(Boolean);
        if (rm.length) body.remove_labels = rm;
        if ($("#b-ch").value) body.channel = $("#b-ch").value;
        if (!confirm(`Change ${n} device${n === 1 ? "" : "s"}?`)) return;
        try {
          const r = await api("POST", "/devices/bulk", body);
          toast(`${r.changed} device${r.changed === 1 ? "" : "s"} changed`);
          $("#b-form").reset();
          count();
          refresh();
        } catch (err) {
          toast(err.message);
        }
      });
      this.count = count;
    },
    async update() {
      const g = await api("GET", `/groups${by ? `?by=${encodeURIComponent(by)}` : ""}`);
      by = g.by;
      $("#g-keys").innerHTML = Object.entries(g.keys)
        .map(([k, n]) => `<button data-k="${h(k)}" class="${k === by ? "on" : ""}">${h(k)}<span class="n">${n}</span></button>`)
        .join("");
      $$("#g-keys button").forEach((b) =>
        b.addEventListener("click", () => {
          by = b.dataset.k;
          this.update();
        }),
      );
      $("#g-list").innerHTML = g.groups.length
        ? g.groups
            .map((x) => {
              const healthy = x.online - x.problems;
              const off = x.devices - x.online;
              const seg = [
                ["s-good", healthy, "Healthy"],
                ["s-warn", x.problems, "Degraded"],
                ["s-bad", off, "Offline"],
              ]
                .filter(([, n]) => n)
                .map(([c, n, l]) => `<span class="${c}" data-w="${(n / x.devices) * 100}" title="${l}: ${n}"></span>`)
                .join("");
              const chips = (m) =>
                Object.entries(m)
                  .sort((a, b) => b[1] - a[1])
                  .map(([k, n]) => `<span class="chip">${h(k)} <b>${n}</b></span>`)
                  .join("");
              return `<section class="card group"><div class="card-h"><div class="pkg-ic">${icon("tag")}</div>
                <div><h2><span class="faint mono">${h(by)}=</span>${h(x.value)}</h2><div class="sub">${x.devices} device${x.devices === 1 ? "" : "s"} · ${x.plugins} plugins</div></div>
                <a class="btn ghost right" href="#/devices" data-q="${h(`${by}=${x.value}`)}">${icon("chip")}Devices</a></div>
                <div class="card-b">
                  <div class="seg">${seg}</div>
                  <div class="group-stats"><span><b class="num">${x.online}</b> online</span><span class="${x.problems ? "warn-ink" : ""}"><b class="num">${x.problems}</b> degraded</span><span class="${off ? "bad-ink" : ""}"><b class="num">${off}</b> offline</span></div>
                  <div class="kv-row"><span class="k">Runtime</span><div>${chips(x.versions)}</div></div>
                  <div class="kv-row"><span class="k">Channel</span><div>${chips(x.channels)}</div></div>
                  <div class="mt"><button class="btn" data-pick="${h(`${by}=${x.value}`)}">${icon("sliders")}Change these devices</button></div>
                </div></section>`;
            })
            .join("")
        : `<section class="card"><div class="card-b empty">No device has the label <span class="mono">${h(by || "—")}</span>.</div></section>`;
      $$("#g-list [data-pick]").forEach((b) =>
        b.addEventListener("click", () => {
          $("#b-sel").value = b.dataset.pick;
          this.count();
          $("#b-form").scrollIntoView({ behavior: "smooth" });
          $("#b-add").focus();
        }),
      );
      $$("#g-list [data-q]").forEach((a) => a.addEventListener("click", () => Object.assign(S.filter, { q: a.dataset.q, state: "all", page: 0 })));
      if (g.unlabelled) $("#g-list").insertAdjacentHTML("beforeend", `<div class="faint">${g.unlabelled} device${g.unlabelled === 1 ? "" : "s"} without the label.</div>`);
      applyWidths($("#g-list"));
      this.count();
    },
  };
}

// ---------- enrollment ----------
function enrollView() {
  return {
    mount(el) {
      setNav("#/enroll", "<b>Enrollment</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Enrollment</h1><p>A token lets devices join this fleet. Each device gets its own key; the token is only used once per device.</p></div></div>
        <div id="reveal"></div>
        <section class="card"><div class="card-h"><h2>New enrollment token</h2></div>
          <form class="card-b" id="e-form"><div class="form-row">
            <div class="field"><label for="e-name">Name</label><input class="input" id="e-name" placeholder="Izmir plant, line 2" required></div>
            <div class="field"><label for="e-labels">Labels for its devices</label><input class="input mono" id="e-labels" placeholder="site=izmir, line=2"></div>
            <div class="field"><label for="e-uses">Devices</label><select class="input" id="e-uses"><option value="">Unlimited</option><option>1</option><option>10</option><option>50</option><option>500</option></select></div>
            <div class="field"><label for="e-exp">Expires</label><select class="input" id="e-exp"><option value="86400">in 1 day</option><option value="604800" selected>in 7 days</option><option value="2592000">in 30 days</option><option value="">never</option></select></div>
          </div><div class="mt"><button class="btn primary" type="submit">${icon("plus")}Create token</button></div></form></section>
        <section class="card mt table-wrap"><table><thead><tr><th>Name</th><th>Labels</th><th class="right">Enrolled</th><th class="right">Left</th><th>Expires</th><th>Created</th><th></th></tr></thead>
          <tbody id="e-rows"></tbody></table></section>`;
      $("#e-form").addEventListener("submit", async (e) => {
        e.preventDefault();
        const labels = Object.fromEntries(
          $("#e-labels")
            .value.split(",")
            .map((p) => p.trim())
            .filter(Boolean)
            .map((p) => p.split("=").map((x) => x.trim())),
        );
        const body = { name: $("#e-name").value, labels };
        if ($("#e-uses").value) body.uses = Number($("#e-uses").value);
        if ($("#e-exp").value) body.expires_in = Number($("#e-exp").value);
        try {
          const t = await api("POST", "/enroll-tokens", body);
          const i = S.info || {};
          const one = i.dist && i.dist_repo;
          // The server key pins this server for signed configuration.
          const key = t.server_key ? ` \\\n  --server-key ${t.server_key}` : "";
          const cmd = one
            ? `curl -fsSL ${location.origin}/install.sh | sudo sh -s -- \\\n  --fleet ${location.origin} --enroll-token ${t.token}${key}`
            : `edgeslot agent --fleet ${location.origin} \\\n  --enroll-token ${t.token}${key} \\\n  --repo <your package repository> --every 60`;
          const how = one
            ? "It is shown only once. Run this on each device: it installs the runtime and the update agent as services, trusts this fleet's package repository and enrolls the device (add <span class=\"mono\">--name gw-01</span> to name it)."
            : "It is shown only once. Run this on each device (the agent keeps its own key afterwards). For a one-line install, start the server with <span class=\"mono\">--dist</span> and <span class=\"mono\">--repo</span>.";
          $("#reveal").innerHTML = `<div class="reveal"><h3>Token created: copy it now</h3>
            <div class="muted">${how}</div>
            <div class="code"><pre id="cmd">${h(cmd)}</pre><button class="btn icon" id="cp" title="Copy">${icon("copy")}</button></div></div>`;
          $("#cp").addEventListener("click", () => copy(cmd));
          $("#e-form").reset();
          this.update();
        } catch (err) {
          toast(err.message);
        }
      });
    },
    async update() {
      const list = (await api("GET", "/enroll-tokens")).enroll_tokens;
      $("#e-rows").innerHTML = list.length
        ? list
            .sort((a, b) => b.created - a.created)
            .map((t) => {
              const expired = t.expires && t.expires < nowS();
              const exp = !t.expires ? "never" : expired ? `<span class="pill bad">expired</span>` : `in ${dur(t.expires - nowS())}`;
              return `<tr><td><div class="dname">${h(t.name)}</div><div class="did">${h(t.id)}</div></td>
                <td>${Object.entries(t.labels || {})
                  .map(([k, v]) => `<span class="chip">${h(k)}=${h(v)}</span>`)
                  .join("") || '<span class="faint">—</span>'}</td>
                <td class="right num">${t.used}</td><td class="right num">${t.uses_left ?? "∞"}</td><td>${exp}</td>
                <td class="muted">${ago(t.created)} · ${h(t.created_by)}</td>
                <td class="right"><button class="btn ghost" data-del="${h(t.id)}" title="Delete token">${icon("trash")}</button></td></tr>`;
            })
            .join("")
        : `<tr><td colspan="7"><div class="empty">No enrollment tokens yet.</div></td></tr>`;
      $$("[data-del]").forEach((b) =>
        b.addEventListener("click", async () => {
          if (!confirm("Delete this token? Devices already enrolled stay.")) return;
          await api("DELETE", `/enroll-tokens/${b.dataset.del}`).catch((e) => toast(e.message));
          this.update();
        }),
      );
    },
  };
}

// ---------- activity ----------
function activityView() {
  const f = { kind: "", device: "", actor: "", since: "", q: "" };
  const KINDS = [
    ["", "All"],
    ["device.", "Devices"],
    ["plugin.", "Plugins"],
    ["rollout.", "Rollouts"],
    ["config.", "Configuration"],
    ["alert.", "Alerts"],
    ["action.,bulk.", "Actions"],
    ["audit.,events.", "Audit"],
    ["token.,session.,enroll", "Access"],
  ];
  const query = (extra) => {
    const p = new URLSearchParams();
    if (f.kind) p.set("kind", f.kind);
    if (f.device) p.set("device", f.device);
    if (f.actor) p.set("actor", f.actor);
    if (f.since) p.set("since", String(nowS() - Number(f.since)));
    if (f.q) p.set("q", f.q);
    Object.entries(extra).forEach(([k, v]) => p.set(k, v));
    return p.toString();
  };
  return {
    mount(el) {
      setNav("#/activity", "<b>Activity</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Activity</h1><p>Every change and every device event, newest first: the fleet's audit trail. Exports cover every log file the server keeps.</p></div>
          <div class="ro-acts">${scoped() ? "" : `<a class="btn" id="x-csv" download>${icon("down")}Export CSV</a><a class="btn ghost" id="x-json" download>JSON</a>`}${role() === "admin" ? `<a class="btn ghost" id="x-audit" download title="Who proposed what, who approved or rejected it and how long it waited, failed sign-ins and the log's signed head (CSV; the period follows the time filter)">${icon("down")}Audit report</a><a class="btn ghost" href="/api/v1/events/export" download title="The whole log as written, chained and signed by the server key: check it with edgeslot verify-events">${icon("shield")}Signed log</a>` : ""}</div></div>
        <div class="toolbar"><div class="seg-ctl" id="a-f">
          ${KINDS.map(([k, l]) => `<button data-f="${k}" class="${k === f.kind ? "on" : ""}">${l}</button>`).join("")}</div></div>
        <div class="toolbar">
          <label class="search">${icon("search")}<input id="a-q" placeholder="Text in the message"></label>
          <select class="input slim" id="a-dev"><option value="">Any device</option></select>
          <select class="input slim" id="a-actor"><option value="">Anyone</option></select>
          <select class="input slim" id="a-since"><option value="">Any time</option><option value="3600">Last hour</option><option value="86400">Last 24 hours</option><option value="604800">Last 7 days</option></select>
          <span class="faint" id="a-n"></span>
        </div>
        <div id="a-audit"></div>
        <section class="card"><div class="card-b" id="a-list"></div></section>`;
      $$("#a-f button").forEach((b) =>
        b.addEventListener("click", () => {
          f.kind = b.dataset.f;
          $$("#a-f button").forEach((x) => x.classList.toggle("on", x === b));
          this.update();
        }),
      );
      let t;
      $("#a-q").addEventListener("input", (e) => {
        f.q = e.target.value.trim();
        clearTimeout(t);
        t = setTimeout(() => this.update(), 250);
      });
      [
        ["#a-dev", "device"],
        ["#a-actor", "actor"],
        ["#a-since", "since"],
      ].forEach(([sel, k]) =>
        $(sel).addEventListener("change", (e) => {
          f[k] = e.target.value;
          this.update();
        }),
      );
    },
    async update() {
      const [ev, toks, info] = await Promise.all([api("GET", `/events?${query({ limit: 300 })}`), role() === "admin" ? api("GET", "/tokens") : { tokens: [] }, api("GET", "/info")]);
      auditBox(info.audit_anchor);
      const dsel = $("#a-dev");
      if (dsel.options.length === 1) {
        // Names only (about 40 bytes a device), once per visit.
        const names = (await api("GET", "/device-names")).names;
        Object.assign(S.names, names);
        dsel.insertAdjacentHTML("beforeend", Object.entries(names).sort((a, b) => a[1].localeCompare(b[1])).map(([id, n]) => `<option value="${h(id)}">${h(n)}</option>`).join(""));
      }
      const asel = $("#a-actor");
      const actors = new Set([...ev.events.map((e) => e.actor).filter(Boolean), ...(toks.tokens || []).map((x) => x.name)]);
      const have = new Set([...asel.options].map((o) => o.value));
      asel.insertAdjacentHTML("beforeend", [...actors].filter((a) => !have.has(a)).map((a) => `<option>${h(a)}</option>`).join(""));
      $("#a-list").innerHTML = timeline(ev.events, nameOf);
      $("#a-n").textContent = `${ev.events.length}${ev.events.length === 300 ? "+" : ""} event${ev.events.length === 1 ? "" : "s"}`;
      if ($("#x-csv")) $("#x-csv").href = `/api/v1/events?${query({ format: "csv" })}`;
      if ($("#x-json")) $("#x-json").href = `/api/v1/events?${query({ format: "json" })}`;
      if ($("#x-audit")) $("#x-audit").href = `/api/v1/audit/report?format=csv${f.since ? `&from=${nowS() - Number(f.since)}` : ""}`;
    },
  };
}

// ---------- alerts ----------
const ALERT_KIND = {
  "device.offline": ["Device offline", "down"],
  "plugin.problem": ["Plugin not running", "alert"],
  "rollout.halted": ["Rollout halted", "back"],
  "config.failed": ["Configuration refused", "sliders"],
  "config.halted": ["Staged configuration halted", "back"],
  "approval.pending": ["Waiting for approval", "shield"],
  "sites.report": ["Monthly site report", "clock"],
};
function ruleWhen(r) {
  const m = r.minutes;
  const after = m ? ` for ${m} min` : "";
  if (r.kind === "device.offline") return `no heartbeat${after || " at all"}`;
  if (r.kind === "plugin.problem") return `a plugin failed or restarting${after}`;
  if (r.kind === "rollout.halted") return "health checks halt a rollout";
  if (r.kind === "approval.pending") return `a proposal waits for a second admin${after}`;
  if (r.kind === "sites.report") return "a month's site report is frozen (sent once a month)";
  return `a device refuses a configuration${after}`;
}
const scopeHtml = (sel) => {
  const e = Object.entries(sel || {});
  return e.length ? e.map(([k, v]) => `<span class="chip">${h(k)}=${h(v)}</span>`).join("") : `<span class="muted">all devices</span>`;
};
const targetsHtml = (ts) =>
  ts.length
    ? ts.map((t) => `<span class="chip" title="${h(t)}">${h(t.replace(/^https?:\/\//, "").split(/[/?]/)[0])}</span>`).join("")
    : `<span class="muted">panel only</span>`;

function alertsView() {
  return {
    mount(el) {
      setNav("#/alerts", "<b>Alerts</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Alerts</h1><p>Rules watch the fleet and post to a webhook (Slack, Teams or your own) when something goes wrong and again when it is fixed. An alert resolves after its condition has been gone for 2 minutes, so a flapping device pages once.</p></div></div>
        <div class="grid g-4" id="al-tiles"></div>
        <section class="card mt"><div class="card-h"><h2>Open</h2><span class="right muted" id="al-n"></span></div><div class="card-b" id="al-open"></div></section>
        <section class="card mt table-wrap"><div class="card-h"><h2>Rules</h2></div>
          <table><thead><tr><th>Rule</th><th>Alerts when</th><th>Devices</th><th>Notifies</th><th class="right">Open</th><th></th></tr></thead><tbody id="al-rules"></tbody></table></section>
        <section class="card mt"><div class="card-h"><h2>New rule</h2></div>
          <form class="card-b" id="al-form"><div class="form-row">
            <div class="field"><label for="al-name">Name</label><input class="input" id="al-name" placeholder="Izmir gateways offline" required></div>
            <div class="field"><label for="al-kind">When</label><select class="input" id="al-kind">${Object.entries(ALERT_KIND)
              .map(([k, [l]]) => `<option value="${k}">${l}</option>`)
              .join("")}</select></div>
            <div class="field"><label for="al-min">For at least</label><select class="input" id="al-min"><option value="0">at once</option><option value="1">1 min</option><option value="5" selected>5 min</option><option value="15">15 min</option><option value="60">1 hour</option></select></div>
            <div class="field"><label for="al-sel">Devices with labels</label><input class="input mono" id="al-sel" placeholder="site=izmir (empty: all)"></div>
          </div><div class="form-row mt">
            <div class="field grow"><label for="al-url">Webhook URL</label><input class="input mono" id="al-url" type="url" placeholder="https://hooks.slack.com/services/… (empty: panel only)"></div>
            <div class="field"><label for="al-fmt">Message format</label><select class="input" id="al-fmt"><option value="">Recognise from the URL</option><option value="slack:">Slack</option><option value="teams:">Microsoft Teams</option><option value="generic:">JSON (your own receiver)</option></select></div>
          </div>
          <p class="hint mt">${
            S.info && S.info.public_url
              ? `Messages link to the device or rollout at <span class="mono">${h(S.info.public_url)}</span>.`
              : `Messages carry no link to this panel: start the server with <span class="mono">--public-url https://…</span> to add one.`
          }</p><div class="mt"><button class="btn primary" type="submit">${icon("plus")}Add rule</button></div></form></section>
        <section class="card mt"><div class="card-h"><h2>Recently resolved</h2></div><div class="card-b" id="al-closed"></div></section>`;
      $("#al-form").addEventListener("submit", async (e) => {
        e.preventDefault();
        const selector = Object.fromEntries(
          $("#al-sel")
            .value.split(",")
            .map((p) => p.trim())
            .filter(Boolean)
            .map((p) => p.split("=").map((x) => x.trim())),
        );
        const url = $("#al-url").value.trim() && $("#al-fmt").value + $("#al-url").value.trim();
        try {
          await api("POST", "/alert-rules", { name: $("#al-name").value.trim(), kind: $("#al-kind").value, minutes: Number($("#al-min").value), selector, targets: url ? [url] : [] });
          toast("Rule added");
          $("#al-form").reset();
          this.update();
        } catch (err) {
          toast(err.message);
        }
      });
    },
    async update() {
      const a = await api("GET", "/alerts");
      const rules = Object.fromEntries(a.rules.map((r) => [r.id, r]));
      const day = nowS() - 86400;
      const tiles = [
        ["Open", a.open.length, a.open.length ? `${a.open.filter((x) => x.acked_by).length} silenced` : "all quiet", "bell", a.open.length ? "bad" : ""],
        ["Resolved today", a.closed.filter((x) => x.closed > day).length, "condition gone for 2 min", "check", ""],
        ["Rules", a.rules.length, `${a.rules.filter((r) => r.enabled).length} enabled`, "sliders", ""],
        ["Webhooks", new Set(a.rules.flatMap((r) => r.targets)).size, "receivers", "rocket", ""],
      ];
      $("#al-tiles").innerHTML = tiles
        .map(([l, v, sub, ic, cls]) => `<section class="card tile"><div class="tile-label">${icon(ic)}${l}</div><div class="tile-value num ${cls}">${v}</div><div class="tile-foot">${h(sub)}</div></section>`)
        .join("");
      $("#al-n").textContent = a.open.length ? `${a.open.length} open` : "";
      const row = (x, open) => {
        const r = rules[x.rule];
        const [, ic] = ALERT_KIND[x.kind] || ["", "bell"];
        const dev = x.device ? `<a class="mono" href="#/devices/${h(x.device)}">${h(x.device_name || nameOf(x.device))}</a> · ` : "";
        const when = open ? `open ${dur(nowS() - x.opened)}` : `lasted ${dur(x.closed - x.opened)} · resolved ${ago(x.closed)}`;
        return `<div class="ev alert-row${open ? " is-open" : ""}"><div class="ev-ic ${open ? "bad" : "good"}">${icon(open ? ic : "check")}</div>
          <div class="ev-msg"><div>${h(x.message)}</div><div class="k">${dev}${h(r ? r.name : x.kind)} · ${when}${x.acked_by ? ` · <span class="pill">silenced by ${h(x.acked_by)}</span>` : ""}${x.clear_since && open ? ' · <span class="pill good">recovering</span>' : ""}</div></div>
          <div class="ev-time">${open && !x.acked_by ? `<button class="btn ghost" data-ack="${h(x.id)}" title="Stop notifying until it resolves">${icon("pause")}Silence</button>` : `<span title="${stamp(x.opened)}">${ago(x.opened)}</span>`}</div></div>`;
      };
      $("#al-open").innerHTML = a.open.length ? `<div class="timeline">${a.open.map((x) => row(x, true)).join("")}</div>` : `<div class="empty">${icon("check")} Nothing is wrong right now.</div>`;
      $("#al-closed").innerHTML = a.closed.length ? `<div class="timeline">${a.closed.slice(0, 15).map((x) => row(x, false)).join("")}</div>` : `<div class="empty">No resolved alerts yet.</div>`;
      $("#al-rules").innerHTML = a.rules.length
        ? a.rules
            .map(
              (r) => `<tr class="${r.enabled ? "" : "off"}"><td><div class="dname">${icon((ALERT_KIND[r.kind] || [])[1] || "bell")} ${h(r.name)}</div><div class="did">${(ALERT_KIND[r.kind] || [r.kind])[0] === r.name ? "" : `${h((ALERT_KIND[r.kind] || [r.kind])[0])} · `}by ${h(r.created_by)}</div></td>
              <td>${h(ruleWhen(r))}</td><td>${scopeHtml(r.selector)}</td><td>${targetsHtml(r.targets)}</td>
              <td class="right num">${r.open ? `<span class="pill bad">${r.open}</span>` : "0"}</td>
              <td class="right nowrap"><button class="btn ghost" data-rtoggle="${h(r.id)}" data-on="${r.enabled ? 1 : 0}" title="${r.enabled ? "Disable" : "Enable"}">${icon(r.enabled ? "pause" : "rocket")}</button>${r.targets.length ? `<button class="btn ghost" data-rtest="${h(r.id)}" title="Send a test message">${icon("bell")}</button>` : ""}<button class="btn ghost" data-rdel="${h(r.id)}" title="Delete rule">${icon("trash")}</button></td></tr>`,
            )
            .join("")
        : `<tr><td colspan="6"><div class="empty">No rules yet.</div></td></tr>`;
      const act = (sel, fn) =>
        $$(sel).forEach((b) =>
          b.addEventListener("click", async () => {
            try {
              await fn(b);
            } catch (err) {
              toast(err.message);
            }
            this.update();
          }),
        );
      act("[data-ack]", (b) => api("POST", `/alerts/${b.dataset.ack}/ack`).then(() => toast("Silenced until it resolves")));
      act("[data-rtoggle]", (b) => api("PATCH", `/alert-rules/${b.dataset.rtoggle}`, { enabled: b.dataset.on !== "1" }));
      act("[data-rtest]", (b) => api("POST", `/alert-rules/${b.dataset.rtest}/test`).then(() => toast("Test message queued: see Activity for the result")));
      act("[data-rdel]", async (b) => {
        if (confirm("Delete this rule? Its open alerts close.")) await api("DELETE", `/alert-rules/${b.dataset.rdel}`);
      });
    },
  };
}

// ---------- users & access ----------
const ROLE_HELP = {
  viewer: "Sees everything, changes nothing.",
  operator: "Also changes devices, rollouts, configuration and groups.",
  admin: "Also manages users and API tokens.",
};
const roleSelect = (id, v) =>
  `<select class="input" id="${id}">${Object.keys(ROLE_LABEL)
    .map((r) => `<option value="${r}"${r === v ? " selected" : ""}>${ROLE_LABEL[r]}</option>`)
    .join("")}</select>`;
const rolePill = (r) => `<span class="pill role-${h(r)}">${h(ROLE_LABEL[r] || r)}</span>`;

// Open panel sessions (faz-31/03): where, how, when; close one.
const VIA = { password: "Password", "password+2fa": "Password + code", "recovery code": "Recovery code", sso: "Single sign-on" };
function browserOf(ua) {
  if (!ua) return "Unknown browser";
  const b = /Edg\//.test(ua) ? "Edge" : /Firefox\//.test(ua) ? "Firefox" : /Chrome\//.test(ua) ? "Chrome" : /Safari\//.test(ua) ? "Safari" : /curl|python|Go-http/i.test(ua) ? "Script" : "Browser";
  const os = /Windows/.test(ua) ? "Windows" : /Android/.test(ua) ? "Android" : /iPhone|iPad/.test(ua) ? "iOS" : /Mac OS X/.test(ua) ? "macOS" : /Linux/.test(ua) ? "Linux" : "";
  return os ? `${b} on ${os}` : b;
}
function sessionRows(list, own) {
  return list.length
    ? list
        .map(
          (x) => `<tr><td><div class="dname">${h(browserOf(x.agent))}${x.current ? ' <span class="pill good">This browser</span>' : ""}</div><div class="did" title="${h(x.agent)}">${h(x.id)}</div></td>
          <td class="mono">${h(x.addr)}</td><td>${h(VIA[x.via] || x.via)}</td>
          <td class="muted">${ago(x.opened)}</td><td class="muted">${ago(x.last_used)}</td><td class="muted">${ends(x.expires)}</td>
          <td class="right">${own && x.current ? "" : `<button class="btn ghost" data-close-session="${h(x.id)}" title="Sign this session out">${icon("out")}Close</button>`}</td></tr>`,
        )
        .join("")
    : `<tr><td colspan="7"><div class="empty">No open sessions.</div></td></tr>`;
}
function ends(t) {
  const s = Math.max(0, t - Math.floor(Date.now() / 1000));
  return s >= 3600 ? `in ${Math.round(s / 3600)} h` : `in ${Math.max(1, Math.round(s / 60))} min`;
}
const SESS_HEAD = `<thead><tr><th>Browser</th><th>Address</th><th>Signed in with</th><th>Opened</th><th>Last used</th><th>Ends</th><th></th></tr></thead>`;

function usersView() {
  return {
    mount(el) {
      setNav("#/users", "<b>Users & access</b>");
      el.innerHTML = `
        <div class="hero"><div><h1>Users & access</h1><p>Everyone signs in with their own account; the activity log names them. Roles: ${Object.entries(ROLE_HELP)
          .map(([r, t]) => `<b>${ROLE_LABEL[r]}</b> ${h(t.charAt(0).toLowerCase() + t.slice(1))}`)
          .join(" ")}</p></div></div>
        <div id="reveal"></div>
        <div class="grid-2">
          <section class="card"><div class="card-h"><h2>New user</h2></div>
            <form class="card-b" id="u-form"><div class="form-row">
              <div class="field"><label for="u-name">User name</label><input class="input" id="u-name" placeholder="ayse" pattern="[a-z0-9_\\-]{1,32}" autocapitalize="none" required></div>
              <div class="field"><label for="u-role">Role</label>${roleSelect("u-role", "operator")}</div>
              <div class="field"><label for="u-pw">First password</label><input class="input" id="u-pw" type="password" minlength="10" autocomplete="new-password" required></div>
              <div class="field"><label for="u-scope">Scope <span class="faint">(optional)</span></label><input class="input mono" id="u-scope" placeholder="site=izmir" autocapitalize="none" title="Only devices with these labels; empty: the whole fleet. Not for admins."></div>
            </div><div class="mt"><button class="btn primary" type="submit">${icon("plus")}Add user</button></div></form></section>
          <section class="card"><div class="card-h"><h2>New API token</h2></div>
            <form class="card-b" id="k-form"><div class="form-row">
              <div class="field"><label for="k-name">Name</label><input class="input" id="k-name" placeholder="CI pipeline" required></div>
              <div class="field"><label for="k-role">Role</label>${roleSelect("k-role", "viewer")}</div>
              <div class="field"><label for="k-scope">Scope <span class="faint">(optional)</span></label><input class="input mono" id="k-scope" placeholder="site=izmir" autocapitalize="none" title="Only devices with these labels; empty: the whole fleet. Not for admins."></div>
              <div class="field"><label for="k-exp">Expires</label><select class="input" id="k-exp"><option value="">never</option><option value="30">in 30 days</option><option value="90" selected>in 90 days</option><option value="365">in a year</option></select></div>
            </div><div class="mt"><button class="btn primary" type="submit">${icon("key")}Create token</button></div></form></section>
        </div>
        <section class="card mt table-wrap"><div class="card-h"><h2>Users</h2><span class="right muted" id="u-n"></span></div>
          <table><thead><tr><th>User</th><th>Role</th><th>Scope</th><th>Two-factor</th><th>Sessions</th><th>Last sign-in</th><th>Created</th><th></th></tr></thead><tbody id="u-rows"></tbody></table></section>
        <section class="card mt table-wrap" id="us-card" hidden><div class="card-h"><h2 id="us-h"></h2>
          <div class="right"><button class="btn danger" id="us-all">${icon("out")}Sign out everywhere</button> <button class="btn ghost" id="us-x" title="Close">${icon("x")}</button></div></div>
          <table>${SESS_HEAD}<tbody id="us-rows"></tbody></table></section>
        <section class="card mt table-wrap"><div class="card-h"><h2>API tokens</h2><span class="right muted">For scripts and CI; a token acts with its role.</span></div>
          <table><thead><tr><th>Token</th><th>Role</th><th>Scope</th><th>Expires</th><th>Last used</th><th>Created</th><th></th></tr></thead><tbody id="k-rows"></tbody></table></section>`;
      $("#u-form").addEventListener("submit", async (e) => {
        e.preventDefault();
        try {
          await api("POST", "/users", { name: $("#u-name").value.trim(), role: $("#u-role").value, password: $("#u-pw").value, scope: parseScope($("#u-scope").value) });
          toast(`User ${$("#u-name").value.trim()} added`);
          $("#u-form").reset();
          $("#u-role").value = "operator";
          this.update();
        } catch (err) {
          toast(err.message);
        }
      });
      $("#k-form").addEventListener("submit", async (e) => {
        e.preventDefault();
        try {
          const body = { name: $("#k-name").value.trim(), role: $("#k-role").value, scope: parseScope($("#k-scope").value) };
          if ($("#k-exp").value) body.expires_in_days = Number($("#k-exp").value);
          const t = await api("POST", "/tokens", body);
          revealToken("Token created: copy it now", t.token);
          $("#k-form").reset();
          this.update();
        } catch (err) {
          toast(err.message);
        }
      });
    },
    async update() {
      const [us, ks] = await Promise.all([api("GET", "/users"), api("GET", "/tokens")]);
      const me = S.info && S.info.user ? S.info.operator : null;
      $("#u-n").textContent = `${us.users.length} user${us.users.length === 1 ? "" : "s"}`;
      $("#u-rows").innerHTML = us.users.length
        ? us.users
            .map(
              (u) => `<tr><td><div class="who-row"><div class="avatar sm">${h(u.name.slice(0, 2).toUpperCase())}</div><div class="dname">${h(u.name)}${u.name === me ? ' <span class="faint">(you)</span>' : ""}${u.sso ? ` <span class="pill" title="Signs in through ${h((S.sso && S.sso.label) || "the identity provider")}; role and scope are set again from it at every sign-in">SSO</span>` : ""}</div></div></td>
              <td>${u.name === me ? rolePill(u.role) : roleSelect(`r-${u.name}`, u.role).replace("<select", `<select data-role-of="${h(u.name)}"`)}</td>
              <td>${u.name === me ? scopeCell(u.scope) : `<button class="btn ghost scope-btn" data-scope-of="${h(u.name)}" data-scope="${h(scopeText(u.scope))}" title="Change the scope">${scopeCell(u.scope)}</button>`}</td>
              <td>${u.sso ? `<span class="muted">Provider</span>` : u.totp ? `<span class="pill good">On</span>` : `<span class="pill">Off</span>`}</td>
              <td>${u.sessions ? `<button class="btn ghost sess-btn" data-sessions-of="${h(u.name)}" title="See and close ${h(u.name)}'s sessions"><b class="num">${u.sessions}</b> open</button>` : `<span class="faint">none</span>`}</td>
              <td class="muted">${u.last_login ? ago(u.last_login) : "never"}</td><td class="muted">${ago(u.created)}</td>
              <td class="right">${u.name === me ? "" : `${u.totp ? `<button class="btn ghost" data-reset2fa="${h(u.name)}" title="Turn off two-factor sign-in (lost phone)">${icon("shield")}</button>` : ""}${u.sso ? "" : `<button class="btn ghost" data-reset="${h(u.name)}" title="Set a new password">${icon("key")}</button>`}<button class="btn ghost" data-deluser="${h(u.name)}" title="Delete user">${icon("trash")}</button>`}</td></tr>`,
            )
            .join("")
        : `<tr><td colspan="8"><div class="empty">No users yet: add the first one above. API tokens keep working.</div></td></tr>`;
      $$("[data-sessions-of]").forEach((b) => b.addEventListener("click", () => this.sessions(b.dataset.sessionsOf)));
      if (this.open) this.sessions(this.open, true);
      $("#k-rows").innerHTML = ks.tokens
        .sort((a, b) => b.created - a.created)
        .map(
          (t) => `<tr><td><div class="dname">${h(t.name)}</div><div class="did">${h(t.id)}</div></td><td>${rolePill(t.role)}</td><td>${scopeCell(t.scope)}</td>
            <td>${expiryCell(t)}</td><td class="muted">${t.last_used ? ago(t.last_used) : "never"}</td><td class="muted">${ago(t.created)}</td>
            <td class="right"><button class="btn ghost" data-rotate="${h(t.id)}" data-name="${h(t.name)}" title="New secret (rotate)">${icon("restart")}</button><button class="btn ghost" data-deltok="${h(t.id)}" title="Delete token">${icon("trash")}</button></td></tr>`,
        )
        .join("");
      $$("[data-role-of]").forEach((sel) =>
        sel.addEventListener("change", async () => {
          try {
            await api("PATCH", `/users/${sel.dataset.roleOf}`, { role: sel.value });
            toast(`${sel.dataset.roleOf} is now ${ROLE_LABEL[sel.value]}`);
          } catch (err) {
            toast(err.message);
          }
          this.update();
        }),
      );
      $$("[data-scope-of]").forEach((b) =>
        b.addEventListener("click", async () => {
          const t = prompt(`Scope of ${b.dataset.scopeOf}: labels a device must have (site=izmir), empty for the whole fleet. They are signed out.`, b.dataset.scope);
          if (t === null) return;
          try {
            await api("PATCH", `/users/${b.dataset.scopeOf}`, { scope: parseScope(t) });
            toast(t.trim() ? `${b.dataset.scopeOf} now reaches ${t.trim()}` : `${b.dataset.scopeOf} now reaches the whole fleet`);
          } catch (err) {
            toast(err.message);
          }
          this.update();
        }),
      );
      $$("[data-reset]").forEach((b) =>
        b.addEventListener("click", async () => {
          const pw = prompt(`New password for ${b.dataset.reset} (at least 10 characters). They are signed out.`);
          if (!pw) return;
          await api("PATCH", `/users/${b.dataset.reset}`, { password: pw }).then(() => toast("Password set"), (e) => toast(e.message));
        }),
      );
      $$("[data-reset2fa]").forEach((b) =>
        b.addEventListener("click", async () => {
          if (!confirm(`Turn off two-factor sign-in for ${b.dataset.reset2fa}? They are signed out and sign in with the password alone until they set it up again.`)) return;
          await api("DELETE", `/users/${b.dataset.reset2fa}/2fa`).then(() => toast("Two-factor sign-in reset"), (e) => toast(e.message));
          this.update();
        }),
      );
      $$("[data-deluser]").forEach((b) =>
        b.addEventListener("click", async () => {
          if (!confirm(`Delete user ${b.dataset.deluser}? The activity log keeps their name.`)) return;
          await api("DELETE", `/users/${b.dataset.deluser}`).catch((e) => toast(e.message));
          this.update();
        }),
      );
      $$("[data-rotate]").forEach((b) =>
        b.addEventListener("click", async () => {
          const g = prompt(`New secret for ${b.dataset.name}. Hours the old one keeps working (0 to 24), so scripts can switch:`, "0");
          if (g === null) return;
          try {
            const t = await api("POST", `/tokens/${b.dataset.rotate}/rotate`, { grace_hours: Number(g) || 0 });
            revealToken(`New secret for ${t.name}: copy it now`, t.token);
            this.update();
          } catch (err) {
            toast(err.message);
          }
        }),
      );
      $$("[data-deltok]").forEach((b) =>
        b.addEventListener("click", async () => {
          if (!confirm("Delete this API token? Scripts using it stop working.")) return;
          await api("DELETE", `/tokens/${b.dataset.deltok}`).catch((e) => toast(e.message));
          this.update();
        }),
      );
    },
    // One user's sessions under the table (faz-31/03).
    async sessions(name, quiet) {
      let r;
      try {
        r = await api("GET", `/users/${encodeURIComponent(name)}/sessions`);
      } catch (e) {
        if (!quiet) toast(e.message);
        return;
      }
      const card = $("#us-card");
      // The page may have changed while the list was on its way.
      if (!card) return;
      this.open = name;
      card.hidden = false;
      $("#us-h").textContent = `Sessions of ${name}`;
      $("#us-rows").innerHTML = sessionRows(r.sessions, false);
      $("#us-all").disabled = !r.sessions.length;
      $("#us-all").onclick = async () => {
        if (!confirm(`Sign ${name} out everywhere? Every open session ends now.`)) return;
        const x = await api("DELETE", `/users/${encodeURIComponent(name)}/sessions`).catch((e) => toast(e.message));
        if (x) toast(`${x.closed} session${x.closed === 1 ? "" : "s"} closed`);
        this.update();
      };
      $("#us-x").onclick = () => {
        this.open = null;
        card.hidden = true;
      };
      $$("#us-rows [data-close-session]").forEach((b) =>
        b.addEventListener("click", async () => {
          await api("DELETE", `/users/${encodeURIComponent(name)}/sessions/${b.dataset.closeSession}`).then(() => toast("Session closed"), (e) => toast(e.message));
          this.update();
        }),
      );
      if (!quiet) card.scrollIntoView({ behavior: "smooth", block: "nearest" });
    },
  };
}

// A token's secret, shown once (create or rotate).
function revealToken(title, token) {
  $("#reveal").innerHTML = `<div class="reveal"><h3>${h(title)}</h3>
    <div class="muted">It is shown only once. Send it as <span class="mono">Authorization: Bearer …</span>.</div>
    <div class="code"><pre id="cmd">${h(token)}</pre><button class="btn icon" id="cp" title="Copy">${icon("copy")}</button></div></div>`;
  $("#cp").addEventListener("click", () => copy(token));
}

// When a token stops working (faz-30/03): its last week warns.
function expiryCell(t) {
  if (!t.expires) return `<span class="faint">never</span>`;
  const left = t.expires - nowS();
  const day = new Date(t.expires * 1000).toLocaleDateString();
  if (left <= 0) return `<span class="pill bad" title="${h(day)}">expired</span>`;
  const d = Math.ceil(left / 86400);
  const grace = t.previous_until ? `<div class="faint">old secret until ${h(new Date(t.previous_until * 1000).toLocaleTimeString())}</div>` : "";
  return `${d <= 7 ? `<span class="pill warn" title="${h(day)}">in ${d} day${d === 1 ? "" : "s"}</span>` : `<span class="muted" title="${h(day)}">in ${d} days</span>`}${grace}`;
}

function scopeCell(sc) {
  const t = scopeText(sc);
  return t ? `<span class="pill mono">${h(t)}</span>` : `<span class="faint">All devices</span>`;
}

function accountView() {
  return {
    mount(el) {
      setNav("", "<b>Your account</b>");
      const i = S.info || {};
      el.innerHTML = `
        <div class="hero"><div><h1>${h(i.operator || "")}</h1><p>${rolePill(role())} ${h(ROLE_HELP[role()] || "")}</p></div></div>
        ${
          i.user
            ? `${gated() ? `<div class="demo-banner banner-2fa">${icon("alert")}<span>This server requires two-factor sign-in. Set it up below to continue.</span></div>` : ""}
          <section class="card narrow"><div class="card-h"><h2>Two-factor sign-in</h2><span class="right" id="t-state"></span></div>
          <div class="card-b" id="t-body"></div></section>
          ${i.sso_user ? "" : `<section class="card narrow mt"><div class="card-h"><h2>Change password</h2></div>
          <form class="card-b" id="p-form">
            <div class="field"><label for="p-old">Current password</label><input class="input" id="p-old" type="password" autocomplete="current-password" required></div>
            <div class="field"><label for="p-new">New password</label><input class="input" id="p-new" type="password" minlength="10" autocomplete="new-password" required></div>
            <div class="mt"><button class="btn primary" type="submit">Change password</button></div>
            <div class="muted mt">You are signed out everywhere and sign in again.</div></form></section>`}
          <section class="card mt table-wrap"><div class="card-h"><h2>Your sessions</h2>
            <div class="right"><button class="btn" id="ms-others">${icon("out")}Sign out everywhere else</button></div></div>
            <table>${SESS_HEAD}<tbody id="ms-rows"><tr><td colspan="7"><div class="empty">Loading…</div></td></tr></tbody></table></section>`
            : `<section class="card narrow"><div class="card-b muted">You are signed in with an API token; it has no password.</div></section>`
        }`;
      const f = $("#p-form");
      if (f)
        f.addEventListener("submit", async (e) => {
          e.preventDefault();
          try {
            await api("POST", "/users/me/password", { old: $("#p-old").value, new: $("#p-new").value });
            renderLogin("Password changed. Sign in with the new one.");
          } catch (err) {
            toast(err.message);
          }
        });
      if (i.user) {
        if (!i.sso_user) this.twoFactor();
        else $("#t-body").closest("section").remove();
        this.mySessions();
        $("#ms-others").addEventListener("click", async () => {
          if (!confirm("Sign out every other session of yours? This one stays.")) return;
          const x = await api("DELETE", "/users/me/sessions").catch((e) => toast(e.message));
          if (x) toast(`${x.closed} other session${x.closed === 1 ? "" : "s"} closed`);
          this.mySessions();
        });
      }
    },
    async mySessions() {
      const r = await api("GET", "/users/me/sessions");
      if (!$("#ms-rows")) return;
      $("#ms-rows").innerHTML = sessionRows(r.sessions, true);
      $("#ms-others").disabled = r.sessions.length < 2;
      $$("#ms-rows [data-close-session]").forEach((b) =>
        b.addEventListener("click", async () => {
          await api("DELETE", `/users/me/sessions/${b.dataset.closeSession}`).then(() => toast("Session closed"), (e) => toast(e.message));
          this.mySessions();
        }),
      );
    },
    // Two-factor sign-in: off → setup (secret, code) → recovery codes → on.
    twoFactor(step) {
      const i = S.info || {};
      const body = $("#t-body");
      $("#t-state").innerHTML = i.totp ? `<span class="pill good">On</span>` : `<span class="pill">Off</span>`;
      const fail = (err) => toast(err.code === "wrong_code" ? "That code does not match." : err.message);
      if (step && step.recovery) {
        body.innerHTML = `<p>Two-factor sign-in is on. Keep these recovery codes somewhere safe: each signs you in once without your phone. They are not shown again.</p>
          <div class="code"><pre id="t-codes">${step.recovery.map(h).join("\n")}</pre><button class="btn icon" type="button" id="t-copy" title="Copy">${icon("copy")}</button></div>
          <div class="mt"><button class="btn primary" type="button" id="t-done">Done</button></div>`;
        $("#t-copy").addEventListener("click", () => copy(step.recovery.join("\n")));
        $("#t-done").addEventListener("click", async () => {
          S.info = await api("GET", "/info");
          if (gated()) return;
          renderShell();
          route();
        });
        return;
      }
      if (step && step.secret) {
        // The symbol is drawn here from the link (qr.js): no text of the
        // link goes into the markup.
        let qr = "";
        try {
          qr = `<div class="qr-box">${QR.svg(step.uri, 4)}<div class="k">Scan with the authenticator app</div></div>`;
        } catch {
          qr = "";
        }
        body.innerHTML = `<p>Add this account to an authenticator app (any that supports TOTP): scan the code, or enter the setup key. Then enter the code it shows.</p>
          ${qr}
          <div class="field"><label>Setup key</label><div class="code"><pre id="t-secret">${h(step.secret)}</pre><button class="btn icon" type="button" id="t-cps" title="Copy">${icon("copy")}</button></div></div>
          <div class="field"><label>Or this link (apps that import otpauth:// links)</label><div class="code"><pre>${h(step.uri)}</pre><button class="btn icon" type="button" id="t-cpu" title="Copy">${icon("copy")}</button></div></div>
          <form id="t-confirm" class="mt"><div class="field"><label for="t-code">Code from the app</label>
            <input class="input mono" id="t-code" inputmode="numeric" autocomplete="one-time-code" maxlength="6" required></div>
            <div class="mt"><button class="btn primary" type="submit">Turn on</button></div></form>`;
        $("#t-cps").addEventListener("click", () => copy(step.secret));
        $("#t-cpu").addEventListener("click", () => copy(step.uri));
        $("#t-confirm").addEventListener("submit", async (e) => {
          e.preventDefault();
          try {
            const r = await api("POST", "/users/me/2fa/confirm", { code: $("#t-code").value.trim() });
            this.twoFactor({ recovery: r.recovery_codes });
          } catch (err) {
            fail(err);
          }
        });
        return;
      }
      if (!i.totp) {
        body.innerHTML = `<p>Ask for a code from an authenticator app on your phone at every sign-in, besides the password.</p>
          <form id="t-start"><div class="field"><label for="t-pw">Your password</label>
            <input class="input" id="t-pw" type="password" autocomplete="current-password" required></div>
            <div class="mt"><button class="btn primary" type="submit">Set up</button></div></form>`;
        $("#t-start").addEventListener("submit", async (e) => {
          e.preventDefault();
          try {
            this.twoFactor(await api("POST", "/users/me/2fa", { password: $("#t-pw").value }));
          } catch (err) {
            fail(err);
          }
        });
        return;
      }
      body.innerHTML = `<p>Sign-in asks for a code from your authenticator app. ${i.recovery_left} recovery code${i.recovery_left === 1 ? "" : "s"} left.</p>
        <form id="t-new" class="mt"><div class="field"><label for="t-nc">New recovery codes: a current code from the app</label>
          <input class="input mono" id="t-nc" inputmode="numeric" autocomplete="one-time-code" maxlength="6" required></div>
          <button class="btn ghost" type="submit">New recovery codes</button></form>
        ${
          i.require_2fa
            ? `<div class="muted mt">This server requires two-factor sign-in; an admin can reset it if you lose your phone.</div>`
            : `<form id="t-off" class="mt"><div class="field"><label for="t-opw">Turn off: your password</label>
          <input class="input" id="t-opw" type="password" autocomplete="current-password" required></div>
          <div class="field"><label for="t-oc">and a code (or a recovery code)</label><input class="input mono" id="t-oc" autocomplete="one-time-code" required></div>
          <button class="btn danger" type="submit">Turn off</button></form>`
        }`;
      $("#t-new").addEventListener("submit", async (e) => {
        e.preventDefault();
        try {
          const r = await api("POST", "/users/me/2fa/recovery", { code: $("#t-nc").value.trim() });
          this.twoFactor({ recovery: r.recovery_codes });
        } catch (err) {
          fail(err);
        }
      });
      const off = $("#t-off");
      if (off)
        off.addEventListener("submit", async (e) => {
          e.preventDefault();
          try {
            await api("POST", "/users/me/2fa/disable", { password: $("#t-opw").value, code: $("#t-oc").value.trim() });
            S.info = await api("GET", "/info");
            toast("Two-factor sign-in is off");
            this.twoFactor();
          } catch (err) {
            fail(err);
          }
        });
    },
  };
}

// ---------- start ----------
// A single sign-on user whose session ended goes back to the provider
// (faz-31/03); at most once a minute, so a refusal there cannot loop.
function ssoAgain() {
  if (localStorage.getItem("es_sso") !== "1") return false;
  const last = Number(sessionStorage.getItem("es_sso_at") || 0);
  if (Date.now() - last < 60000) return false;
  sessionStorage.setItem("es_sso_at", String(Date.now()));
  location.href = "/api/v1/oidc/start";
  return true;
}

async function start() {
  try {
    S.info = await api("GET", "/info");
  } catch (e) {
    if (e instanceof AuthError) return ssoAgain() || renderLogin();
    $("#app").innerHTML = `<div class="login"><div class="card login-card"><h1>Server unreachable</h1><p>${h(e.message)}</p></div></div>`;
    return;
  }
  if (S.info.sso_user) localStorage.setItem("es_sso", "1");
  else localStorage.removeItem("es_sso");
  renderShell();
  route();
  clearInterval(S.timer);
  S.timer = setInterval(() => {
    if (!document.hidden) refresh();
    setLive();
  }, 5000);
}

window.addEventListener("hashchange", () => {
  if ($("#view")) route();
});
let resizeTimer;
window.addEventListener("resize", () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => current && current.update && refresh(), 200);
});
start();
