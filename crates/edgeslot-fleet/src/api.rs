//! Routes of the fleet API (`/api/v1`, docs/FLEET.md) and operator
//! authentication.

use serde_json::{json, Value};

use crate::http::{Request, Response};
use crate::store::{self, Store, Token};
use crate::users::{Role, SESSION_PREFIX};

pub const API_VERSION: u32 = 1;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The commit a release was built from (scripts/release.sh sets
/// EDGESLOT_COMMIT); "unknown" for a plain `cargo build`.
pub const COMMIT: &str = match option_env!("EDGESLOT_COMMIT") {
    Some(c) => c,
    None => "unknown",
};
/// The panel's session cookie: it holds an operator token (step 05).
pub const COOKIE: &str = "esf_session";
/// Header the panel sends with every change made through its cookie.
pub const PANEL_HEADER: &str = "x-edgeslot-panel";
/// How long a panel session lasts.
pub const SESSION_SECS: u64 = 12 * 3600;

/// The `Set-Cookie` value for a session (empty value and 0: log out).
/// `Secure` when the reverse proxy says the browser used HTTPS.
pub fn session_cookie(req: &Request, token: &str, max_age: u64) -> String {
    let secure = req
        .header("x-forwarded-proto")
        .is_some_and(|p| p.eq_ignore_ascii_case("https"));
    format!(
        "{COOKIE}={token}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Strict{}",
        if secure { "; Secure" } else { "" }
    )
}

/// `last_used` of a token is written to disk at most this often.
const LAST_USED_EVERY: u64 = 300;

pub struct App {
    pub store: Store,
    pub started: u64,
    /// Unix time for tests; 0: the real clock.
    pub clock: std::sync::atomic::AtomicU64,
    /// Demo mode: simulated devices (`serve --demo`); the panel says so.
    pub demo: std::sync::atomic::AtomicBool,
    /// The demo story's progress (`serve --demo N --story`), for the panel.
    pub story: std::sync::Mutex<Option<Value>>,
    /// The package repository the devices pull from (`serve --repo`).
    pub repo: Option<crate::releases::Repo>,
    /// The server's own key (`<data>/server.key`): signs configuration
    /// files; devices learn its public half when they enroll.
    pub key: Option<edgeslotd::sign::Signer>,
    /// Users' panel sessions (memory only).
    pub sessions: crate::users::Sessions,
    /// Failed logins per client address.
    pub limiter: crate::users::Limiter,
    /// Wrong passwords per user name and address (faz-24/01).
    pub user_limiter: crate::users::Limiter<(String, std::net::IpAddr)>,
    /// Wrong passwords per user name from all addresses (looser).
    pub name_limiter: crate::users::Limiter<String>,
    /// Wrong two-factor codes per user name (faz-23/03).
    pub code_limiter: crate::users::Limiter<String>,
    /// `serve --require-2fa`: users without a second factor see only their
    /// account until they set one up.
    pub require_2fa: std::sync::atomic::AtomicBool,
    /// `serve --require-approval`: a new rollout waits for a second admin
    /// (faz-26/03).
    pub require_approval: std::sync::atomic::AtomicBool,
    /// Alert first-seen times and the webhook queue (memory only).
    pub alerts: crate::alerts::Alerts,
    /// Signed log heads sent outward (faz-27/04).
    pub anchors: crate::anchor::Anchors,
    /// Live plugin log watches (memory only).
    pub logs: crate::logs::Logs,
    /// Per-device metrics from heartbeats (memory only).
    pub metrics: crate::metrics::Metrics,
    /// Release files for device installation (`serve --dist`).
    pub dist: Option<crate::dist::Dist>,
    /// The panel's address as people reach it (`--public-url`): links in
    /// notifications.
    pub public_url: Option<String>,
    /// Devices waiting for work (`POST .../wait`, faz-22/01).
    pub parker: std::sync::Arc<crate::http::Parker>,
    /// Request counters for `/metrics` (faz-23/04).
    pub stats: crate::observe::Stats,
    /// The data folder's lock, once `serve` holds it.
    pub lock: std::sync::OnceLock<crate::observe::Lock>,
    /// Where the next history journal record starts (faz-24/03; 0: no
    /// snapshot on disk yet, the next write takes one).
    pub history_mark: std::sync::atomic::AtomicU64,
    /// `serve --history-by KEY`: history samples also count devices per
    /// value of this label (faz-30/01).
    pub history_by: std::sync::OnceLock<String>,
    /// Parsed config templates and per-device signatures (faz-31/02).
    pub fills: crate::fill::Cache,
    /// Single sign-on (faz-30/04a): `None` unless configured.
    pub oidc: Option<crate::oidc::Oidc>,
    /// The last backup taken through the server (Unix time; 0: none).
    pub last_backup: std::sync::atomic::AtomicU64,
}

/// Loads the server key from the data folder, making it on the first run.
pub fn server_key(dir: &std::path::Path) -> Result<edgeslotd::sign::Signer, String> {
    let path = dir.join("server.key");
    if !path.exists() {
        edgeslotd::sign::keygen(&dir.join("server"), "edgeslot fleet server key")?;
    }
    edgeslotd::sign::Signer::load(&path)
}

/// Who made a request: an API token (`token` is its id) or a signed-in
/// user (`token` is empty).
#[derive(Debug, Clone, PartialEq)]
pub struct Caller {
    pub token: String,
    pub name: String,
    pub role: Role,
    /// Labels every device it reaches has (faz-29/03); empty: all.
    pub scope: crate::scope::Scope,
}

impl Caller {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// An API token, not a user's panel session.
    pub fn token_only(&self) -> bool {
        !self.token.is_empty()
    }

    /// An admin token caller, for tests.
    pub fn test(name: &str) -> Caller {
        Caller {
            token: "t".into(),
            name: name.into(),
            role: Role::Admin,
            scope: Default::default(),
        }
    }
}

pub fn token_digest(token: &str) -> String {
    edgeslotd::sha256::hex(&edgeslotd::sha256::digest(token.as_bytes()))
}

/// A new operator token: `esf_` and 64 hex digits; the record keeps only
/// its digest. Returns the record and the token (shown once).
pub fn new_token(name: &str, role: Role) -> (Token, String) {
    let secret = format!("esf_{}", store::hex(&store::random(32)));
    let sha256 = token_digest(&secret);
    let t = Token {
        id: format!("t{}", &sha256[..10]),
        name: name.to_string(),
        sha256,
        created: store::now(),
        last_used: 0,
        role,
        scope: Default::default(),
        expires: 0,
        rotated: 0,
        previous: None,
        expired_noted: false,
    };
    (t, secret)
}

pub(crate) fn bearer(req: &Request) -> Option<&str> {
    if let Some(h) = req.header("authorization") {
        let (scheme, v) = h.split_once(' ')?;
        return scheme.eq_ignore_ascii_case("bearer").then(|| v.trim());
    }
    req.cookie(COOKIE)
}

impl App {
    pub fn new(store: Store) -> App {
        store.update(|tx| tx.event("server.start", "", "", format!("edgeslot-fleet {VERSION}")));
        let key = match server_key(store.dir()) {
            Ok(k) => Some(k),
            Err(e) => {
                eprintln!("edgeslot-fleet: server key: {e}; remote configuration is off");
                None
            }
        };
        let parker = crate::http::Parker::start(std::time::Duration::from_millis(500));
        // A device record written (pins, channel, labels by an operator or a
        // rollout) or a configuration changed: waiting devices come for it.
        let p = parker.clone();
        store.on_put(Box::new(move |kind, id| match kind {
            "devices" => p.wake(id),
            "configs" => p.wake_all(),
            _ => {}
        }));
        App {
            parker,
            key,
            store,
            started: store::now(),
            clock: std::sync::atomic::AtomicU64::new(0),
            demo: std::sync::atomic::AtomicBool::new(false),
            story: std::sync::Mutex::new(None),
            repo: None,
            sessions: Default::default(),
            limiter: Default::default(),
            user_limiter: Default::default(),
            name_limiter: crate::users::Limiter::with_tries(crate::users::NAME_TRIES),
            code_limiter: Default::default(),
            require_2fa: std::sync::atomic::AtomicBool::new(false),
            require_approval: std::sync::atomic::AtomicBool::new(false),
            alerts: Default::default(),
            anchors: Default::default(),
            logs: Default::default(),
            metrics: Default::default(),
            dist: None,
            public_url: None,
            stats: Default::default(),
            lock: Default::default(),
            last_backup: Default::default(),
            history_mark: Default::default(),
            history_by: Default::default(),
            fills: Default::default(),
            oidc: None,
        }
    }

    pub fn metrics_response(&self) -> Response {
        Response::new(
            200,
            "text/plain; version=0.0.4; charset=utf-8",
            self.metrics_text(),
        )
    }

    pub fn now(&self) -> u64 {
        match self.clock.load(std::sync::atomic::Ordering::Relaxed) {
            0 => store::now(),
            t => t,
        }
    }

    /// The operator behind a request's bearer token or session cookie.
    /// Tokens made with `edgeslot-fleet admin token` while the server runs
    /// are picked up from disk on a miss.
    pub fn operator(&self, req: &Request) -> Option<Caller> {
        let secret = bearer(req)?;
        if secret.starts_with(SESSION_PREFIX) {
            return self.session_caller(secret);
        }
        if !secret.starts_with("esf_") {
            return None;
        }
        let digest = token_digest(secret);
        let at = self.now();
        // Its secret, or the one a rotation replaced while in its grace;
        // not once expired (faz-30/03).
        let find = |d: &store::Data| {
            d.tokens
                .values()
                .find(|t| crate::tokens::matches(t, &digest, at) && !crate::tokens::expired(t, at))
                .cloned()
        };
        let t = match self.store.read(find) {
            Some(t) => t,
            None => {
                self.store.reload::<Token>().ok()?;
                self.store.read(find)?
            }
        };
        let now = store::now();
        if now.saturating_sub(t.last_used) >= LAST_USED_EVERY {
            let mut t2 = t.clone();
            t2.last_used = now;
            let _ = self.store.update(|tx| tx.put(t2));
        }
        Some(Caller {
            token: t.id,
            name: t.name,
            role: t.role,
            scope: t.scope,
        })
    }

    /// `POST /api/v1/session` `{"token"}` or `{"user","password"}`: checks
    /// the credentials and sets the session cookie.
    fn login(&self, req: &Request) -> Response {
        let body = serde_json::from_slice::<Value>(&req.body).unwrap_or_default();
        if let Some(user) = body["user"].as_str() {
            return self.user_login(
                req,
                user.trim(),
                body["password"].as_str().unwrap_or(""),
                body["code"].as_str(),
            );
        }
        let token = body["token"]
            .as_str()
            .map(|t| t.trim().to_string())
            .unwrap_or_default();
        let now = self.now();
        let ip = crate::users::client_ip(req);
        if self.limiter.blocked(&ip, now) {
            return Response::error(
                429,
                "too_many_attempts",
                "too many failed logins; wait a minute",
            );
        }
        let probe = Request {
            headers: vec![("authorization".into(), format!("Bearer {token}"))],
            ..Default::default()
        };
        match self.operator(&probe) {
            Some(c) => {
                let name = c.name().to_string();
                self.store
                    .update(|tx| tx.event("session.login", "", &name, "panel login"));
                Response::json(200, &json!({"name": name, "role": c.role}))
                    .with_header("Set-Cookie", &session_cookie(req, &token, SESSION_SECS))
            }
            None => {
                self.limiter.failed(ip, now);
                self.stale_token(&probe)
                    .unwrap_or_else(|| Response::error(401, "unauthorized", "token not valid"))
            }
        }
    }

    pub fn handle(&self, req: &Request) -> Response {
        let t0 = std::time::Instant::now();
        let mut resp = self.route(req);
        self.stats
            .record(crate::observe::class(&req.path), resp.status, t0.elapsed());
        resp.headers.extend([
            ("X-Content-Type-Options".into(), "nosniff".into()),
            ("Referrer-Policy".into(), "no-referrer".into()),
        ]);
        if req.path.starts_with("/api/") {
            resp.headers
                .push(("Cache-Control".into(), "no-store".into()));
        }
        resp
    }

    fn route(&self, req: &Request) -> Response {
        let seg = req.segments();
        let m = req.method.as_str();
        let m = if m == "HEAD" { "GET" } else { m };
        match (m, seg.as_slice()) {
            ("GET", ["healthz"]) => Response::new(200, "text/plain", "ok\n"),
            ("GET", ["readyz"]) => match self.ready() {
                Ok(()) => Response::new(200, "text/plain", "ready\n"),
                Err(e) => Response::new(503, "text/plain", format!("not ready: {e}\n")),
            },
            // Any operator token or session (a viewer's will do).
            ("GET", ["metrics"]) => match self.operator(req) {
                Some(c) if !self.needs_2fa(&c) => self.metrics_response(),
                Some(_) => Response::error(403, "2fa_required", "set up two-factor sign-in first"),
                None => Response::error(401, "unauthorized", "operator token required")
                    .with_header("WWW-Authenticate", "Bearer"),
            },
            // Device installation: public, like any download.
            ("GET", ["install.sh"]) => self.install_sh(),
            ("GET", ["dist", rest @ ..]) => self.dist_file(rest),
            // Device requests carry their own credentials.
            ("POST", ["api", "v1", "enroll"]) => self.enroll(req),
            ("POST", ["api", "v1", "devices", id, "heartbeat"]) => self.heartbeat(req, id),
            ("POST", ["api", "v1", "devices", id, "logs", "upload"]) => self.logs_upload(req, id),
            ("POST", ["api", "v1", "devices", id, "wait"]) => self.wait(req, id),
            ("POST", ["api", "v1", "devices", id, "actions", "result"]) => {
                self.actions_result(req, id)
            }
            // The panel's login: the operator token becomes a session cookie.
            ("POST", ["api", "v1", "session"]) => self.login(req),
            ("GET", ["api", "v1", "oidc", "start"]) => self.oidc_start(),
            // Before sign-in: whether to show the single sign-on button.
            ("GET", ["api", "v1", "sso"]) => Response::json(
                200,
                &json!({"enabled": self.oidc.is_some(),
                        "label": self.oidc.as_ref().map(|o| o.label.as_str())}),
            ),
            ("GET", ["api", "v1", "oidc", "callback"]) => self.oidc_callback(req),
            ("DELETE", ["api", "v1", "session"]) => {
                if let Some(s) = req.cookie(COOKIE).filter(|s| s.starts_with(SESSION_PREFIX)) {
                    self.sessions.close(s);
                }
                Response::new(204, "text/plain", "")
                    .with_header("Set-Cookie", &session_cookie(req, "", 0))
            }
            (_, ["api", "v1", rest @ ..]) => {
                let Some(caller) = self.operator(req) else {
                    return self.token_refusal(req);
                };
                // A cookie rides along with any request the browser makes:
                // a change through it needs the panel's own header, which a
                // page on another site cannot set (CSRF).
                if m != "GET"
                    && req.header("authorization").is_none()
                    && req.header(PANEL_HEADER) != Some("1")
                {
                    return Response::error(403, "csrf", "X-Edgeslot-Panel: 1 required");
                }
                if self.needs_2fa(&caller) && !matches!(rest, ["info"] | ["users", "me", ..]) {
                    return Response::error(
                        403,
                        "2fa_required",
                        "set up two-factor sign-in first (your account page)",
                    );
                }
                let need = crate::users::required(m, rest);
                if caller.role < need {
                    let what = format!("{m} /api/v1/{} needs {}", rest.join("/"), need.as_str());
                    self.store
                        .update(|tx| tx.event("access.denied", "", caller.name(), what));
                    return Response::error(
                        403,
                        "forbidden",
                        &format!("this needs the {} role", need.as_str()),
                    );
                }
                if let Some(r) = self.scope_gate(m, rest, req, &caller) {
                    return r;
                }
                let r = self.operator_api(m, rest, req, &caller);
                self.scope_filter(m, rest, r, &caller)
            }
            (_, ["api", ..]) => Response::error(404, "not_found", "unknown API version"),
            ("GET", _) => crate::web::page(&req.path),
            _ => Response::error(404, "not_found", "no such page"),
        }
    }

    fn operator_api(&self, m: &str, rest: &[&str], req: &Request, caller: &Caller) -> Response {
        match (m, rest) {
            ("GET", ["releases"]) => {
                let v = self
                    .store
                    .read(|d| crate::releases::view(self.repo.as_ref(), d));
                Response::json(200, &v)
            }
            ("POST", ["releases", "refresh"]) => match &self.repo {
                Some(r) => {
                    r.refresh(self.now());
                    let v = self.store.read(|d| crate::releases::view(Some(r), d));
                    Response::json(200, &v)
                }
                None => Response::error(409, "no_repo", "the server was started without --repo"),
            },
            ("GET", ["info"]) => {
                let mut v = self.info();
                v["operator"] = json!(caller.name());
                v["role"] = json!(caller.role);
                v["scope"] = json!(caller.scope);
                v["history_by"] = json!(self.history_by.get());
                v["user"] = json!(caller.token.is_empty());
                let own = self.store.read(|d| d.users.get(caller.name()).cloned());
                v["totp"] = json!(own.as_ref().is_some_and(|u| u.totp.is_some()));
                // Signs in through the provider: the panel sends it back
                // there when its session ends (faz-31/03).
                v["sso_user"] = json!(own.as_ref().is_some_and(|u| !u.sso.is_empty()));
                v["recovery_left"] = json!(own.as_ref().map_or(0, |u| u.recovery.len()));
                v["require_2fa"] =
                    json!(self.require_2fa.load(std::sync::atomic::Ordering::Relaxed));
                v["audit_anchor"] = self.anchors.view(caller.role >= Role::Admin);
                Response::json(200, &v)
            }
            ("GET", ["events"]) => self.events_api(req),
            // Proposals waiting for an admin (faz-28/03).
            ("GET", ["approvals"]) => {
                let list: Vec<Value> = self.store.read(|d| {
                    crate::approval::pending(d)
                        .iter()
                        .map(|p| p.view())
                        .collect()
                });
                Response::json(200, &json!({ "approvals": list }))
            }
            ("GET", ["events", "export"]) => self.events_export(caller),
            ("GET", ["audit", "report"]) => self.audit_report(req, caller),
            ("POST", ["devices", id, "logs"]) => self.logs_watch(req, id, caller),
            (m @ ("GET" | "POST"), ["devices", id, "actions"]) => {
                self.actions_api(m, id, req, caller)
            }
            ("GET", ["backup"]) => {
                // A consistent copy of the state (faz-22/05); it holds the
                // server key and token hashes: keep it like the data folder.
                // Written to an unlinked file and sent from there, the
                // history streamed into it (faz-29/01): ~a chunk in memory.
                use std::os::unix::fs::OpenOptionsExt;
                let r = (|| -> Result<(std::fs::File, Value), String> {
                    let mut history = match req.query("history") {
                        Some("0") => None,
                        _ => Some(self.history_file()?),
                    };
                    let path = self
                        .store
                        .dir()
                        .join(format!(".backup-{}.tmp", store::hex(&store::random(6))));
                    let f = std::fs::OpenOptions::new()
                        .read(true)
                        .write(true)
                        .create_new(true)
                        .mode(0o600)
                        .open(&path)
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    let _ = std::fs::remove_file(&path);
                    let mut w = std::io::BufWriter::with_capacity(1 << 16, &f);
                    let info = crate::backup::create(
                        &self.store,
                        history
                            .as_mut()
                            .map(|(h, len)| (h as &mut dyn std::io::Read, *len)),
                        None,
                        &mut w,
                    )?;
                    std::io::Write::flush(&mut w).map_err(|e| e.to_string())?;
                    drop(w);
                    Ok((f, info))
                })();
                match r {
                    Ok((f, info)) => {
                        let len = f.metadata().map_or(0, |m| m.len());
                        self.last_backup
                            .fetch_max(self.now(), std::sync::atomic::Ordering::Relaxed);
                        let r = self.store.update(|tx| {
                            tx.event(
                                "backup.create",
                                "",
                                caller.name(),
                                format!("backup of {len} bytes"),
                            );
                            Ok::<_, String>(())
                        });
                        if let Err(e) = r {
                            return Response::error(500, "store", &e);
                        }
                        let name = format!(
                            "edgeslot-fleet-backup-{}.tar",
                            info["created"].as_u64().unwrap_or(0)
                        );
                        Response::file(200, "application/x-tar", f).with_header(
                            "Content-Disposition",
                            &format!("attachment; filename=\"{name}\""),
                        )
                    }
                    Err(e) => Response::error(500, "backup", &e),
                }
            }
            ("GET", ["tokens"]) => {
                let list: Vec<Value> = self.store.read(|d| {
                    d.tokens
                        .values()
                        .map(|t| crate::tokens::view(t, self.now()))
                        .collect()
                });
                Response::json(200, &json!({ "tokens": list }))
            }
            ("POST", ["tokens"]) => {
                let body: Value = match serde_json::from_slice(&req.body) {
                    Ok(v) => v,
                    Err(e) => return Response::error(400, "bad_json", &e.to_string()),
                };
                let name = body["name"].as_str().unwrap_or("").trim();
                if name.is_empty() || name.len() > 64 {
                    return Response::error(400, "bad_name", "name: 1-64 characters");
                }
                let role = match body.get("role").map(|r| r.as_str().and_then(Role::parse)) {
                    None => Role::Admin,
                    Some(Some(r)) => r,
                    Some(None) => {
                        return Response::error(400, "bad_role", "role: viewer, operator or admin")
                    }
                };
                let scope = match crate::scope::from_body(&body) {
                    Ok(s) => s.unwrap_or_default(),
                    Err(r) => return r,
                };
                if role == Role::Admin && !scope.is_empty() {
                    return crate::scope::admin_refused();
                }
                let days = match crate::tokens::days(&body, "expires_in_days") {
                    Ok(d) => d,
                    Err(r) => return r,
                };
                let (mut t, secret) = new_token(name, role);
                t.scope = scope.clone();
                t.created = self.now();
                t.expires = days.map_or(0, |d| self.now() + d * 86_400);
                let expires = t.expires;
                let id = t.id.clone();
                let within = if scope.is_empty() {
                    String::new()
                } else {
                    format!(", scope {}", crate::scope::text(&scope))
                };
                let r = self.store.update(|tx| {
                    tx.put(t)?;
                    tx.event(
                        "token.create",
                        "",
                        caller.name(),
                        format!(
                            "token {id} ({name}, {}{within}{})",
                            role.as_str(),
                            if expires == 0 {
                                String::new()
                            } else {
                                format!(", expires {}", crate::groups::utc(expires))
                            }
                        ),
                    );
                    Ok::<_, String>(())
                });
                match r {
                    Ok(()) => Response::json(
                        201,
                        &json!({"id": id, "name": name, "role": role, "scope": scope, "expires": expires, "token": secret}),
                    ),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            ("POST", ["tokens", id, "rotate"]) => self.rotate_token(id, req, caller),
            ("DELETE", ["tokens", id]) => {
                if caller.token == *id {
                    return Response::error(409, "own_token", "a token cannot delete itself");
                }
                let r = self.store.update(|tx| {
                    let gone = tx.remove::<Token>(id)?;
                    if gone.is_some() {
                        tx.event("token.delete", "", caller.name(), format!("token {id}"));
                    }
                    Ok::<_, String>(gone)
                });
                match r {
                    Ok(Some(_)) => Response::new(204, "text/plain", ""),
                    Ok(None) => Response::error(404, "not_found", "no such token"),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            (_, ["info" | "events" | "tokens" | "releases" | "backup", ..]) => {
                Response::error(405, "method_not_allowed", "method not allowed")
            }
            _ => self
                .users_api(m, rest, req, caller)
                .or_else(|| self.alert_api(m, rest, req, caller))
                .or_else(|| self.group_api(m, rest, req, caller))
                .or_else(|| self.device_api(m, rest, req, caller))
                .or_else(|| self.rollout_api(m, rest, req, caller))
                .or_else(|| self.config_api(m, rest, req, caller))
                .or_else(|| self.window_api(m, rest, req, caller))
                .or_else(|| self.bulk_api(m, rest, req, caller))
                .unwrap_or_else(|| Response::error(404, "not_found", "no such endpoint")),
        }
    }

    /// The event log as written, ending in a line signed by the server key
    /// (faz-26/04): `edgeslot verify-events FILE` checks it.
    fn events_export(&self, caller: &Caller) -> Response {
        let Some(key) = &self.key else {
            return Response::error(503, "no_key", "the server has no key to sign with");
        };
        let (mut body, count, last) = self.store.event_log();
        let time = self.now();
        let end = json!({"export": {"count": count, "last": last, "time": time,
                                    "server_key": key.public_hex(),
                                    "signature": key.sign_events(count, &last, time)}});
        body.extend_from_slice(end.to_string().as_bytes());
        body.push(b'\n');
        self.store.update(|tx| {
            tx.event(
                "events.export",
                "",
                caller.name(),
                format!("{count} events exported"),
            )
        });
        Response::new(200, "application/x-ndjson", body).with_header(
            "Content-Disposition",
            &format!("attachment; filename=\"edgeslot-fleet-events-{time}.jsonl\""),
        )
    }

    pub fn info(&self) -> Value {
        let now = store::now();
        json!({
            "name": "edgeslot-fleet",
            "version": VERSION,
            "commit": COMMIT,
            "api": API_VERSION,
            "time": now,
            "started": self.started,
            "uptime": now.saturating_sub(self.started),
            "demo": self.demo.load(std::sync::atomic::Ordering::Relaxed),
            "story": self.story.lock().map(|s| s.clone()).unwrap_or_default(),
            "dist": self.dist.is_some(),
            "public_url": self.public_url,
            "dist_repo": self.dist.as_ref().map(|d| d.repo.is_some()),
            "require_approval": self.require_approval.load(std::sync::atomic::Ordering::Relaxed),
            "sso": self.oidc.is_some(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> (App, String, std::path::PathBuf) {
        let d = std::env::temp_dir().join(format!("es-fleet-api-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let store = Store::open(&d).unwrap();
        let (t, secret) = new_token("ops", Role::Admin);
        store.update(|tx| tx.put(t)).unwrap();
        (App::new(store), secret, d)
    }

    fn req(method: &str, path: &str, auth: Option<&str>, body: &str) -> Request {
        let mut r = Request {
            method: method.into(),
            path: path.split('?').next().unwrap().into(),
            query: crate::http::parse_query(path.split_once('?').map_or("", |(_, q)| q)),
            body: body.as_bytes().to_vec(),
            ..Default::default()
        };
        if let Some(a) = auth {
            r.headers
                .push(("authorization".into(), format!("Bearer {a}")));
        }
        r
    }

    fn body(r: &Response) -> Value {
        serde_json::from_slice(&r.body).unwrap()
    }

    #[test]
    fn the_event_export_is_chained_across_rotation_and_restart() {
        let d = std::env::temp_dir().join(format!("es-fleet-api-chain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // Two lines from before the chain.
        std::fs::write(
            d.join(store::EVENTS_FILE),
            "{\"time\":1,\"kind\":\"old\",\"message\":\"a\"}\n{\"time\":2,\"kind\":\"old\",\"message\":\"b\"}\n",
        )
        .unwrap();
        let store = Store::open(&d).unwrap();
        let (t, admin) = new_token("ada", Role::Admin);
        let (o, op) = new_token("olga", Role::Operator);
        store
            .update(|tx| {
                tx.put(t)?;
                tx.put(o)?;
                // Small files: the log rotates while it is written.
                tx.data.events_max = 1500;
                for i in 0..40 {
                    tx.event("test.event", "", "ada", format!("event {i}"));
                }
                Ok::<_, String>(())
            })
            .unwrap();
        let app = App::new(store);
        let key = app.key.as_ref().unwrap().public_hex();
        let export = |app: &App| {
            let r = app.handle(&req("GET", "/api/v1/events/export", Some(&admin), ""));
            assert_eq!(r.status, 200);
            String::from_utf8(r.body).unwrap()
        };
        let text = export(&app);
        assert!(store::event_files(&d).len() > 2, "rotated");
        // The count an anchor signs follows rotation without reading the
        // files (faz-27/04).
        assert_eq!(app.store.event_head().0, app.store.event_log().1);
        let r = edgeslot_tool::audit::verify(&text, Some(&key)).unwrap();
        // The pre-chain lines are still kept, first.
        assert_eq!(r.unchained, 2);
        assert!(r.events > 10);
        // An operator may read events, not export the signed trail.
        let r = app.handle(&req("GET", "/api/v1/events/export", Some(&op), ""));
        assert_eq!(r.status, 403);
        // After a restart the chain goes on from the last line written.
        drop(app);
        let app = App::new(Store::open(&d).unwrap());
        app.store
            .update(|tx| tx.event("test.event", "", "ada", "after restart"));
        let text = export(&app);
        assert!(edgeslot_tool::audit::verify(&text, Some(&key)).is_ok());
        assert_eq!(app.store.event_head().0, app.store.event_log().1);
        // A line edited on disk breaks it.
        let f = d.join(store::EVENTS_FILE);
        let s = std::fs::read_to_string(&f).unwrap();
        std::fs::write(&f, s.replacen("after restart", "after restarT", 1)).unwrap();
        let e = edgeslot_tool::audit::verify(&export(&app), Some(&key)).unwrap_err();
        assert!(
            e.contains("chain breaks") || e.contains("signed end"),
            "{e}"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_api_needs_an_operator_token() {
        let (app, secret, d) = app("auth");
        assert_eq!(app.handle(&req("GET", "/healthz", None, "")).status, 200);
        let r = app.handle(&req("GET", "/api/v1/info", None, ""));
        assert_eq!(r.status, 401);
        assert_eq!(body(&r)["error"]["code"], "unauthorized");
        assert_eq!(
            app.handle(&req("GET", "/api/v1/info", Some("esf_00"), ""))
                .status,
            401
        );
        assert_eq!(
            app.handle(&req("GET", "/api/v1/info", Some("nope"), ""))
                .status,
            401
        );
        let r = app.handle(&req("GET", "/api/v1/info", Some(&secret), ""));
        assert_eq!(r.status, 200);
        assert_eq!(body(&r)["api"], 1);
        assert!(r
            .headers
            .iter()
            .any(|(k, v)| k == "Cache-Control" && v == "no-store"));
        // The panel's session cookie works the same way.
        let mut c = req("GET", "/api/v1/info", None, "");
        c.headers
            .push(("cookie".into(), format!("x=1; {COOKIE}={secret}")));
        assert_eq!(app.handle(&c).status, 200);
        assert_eq!(
            app.handle(&req("GET", "/api/v1/nope", Some(&secret), ""))
                .status,
            404
        );
        assert_eq!(
            app.handle(&req("PUT", "/api/v1/info", Some(&secret), ""))
                .status,
            405
        );
        assert_eq!(
            app.handle(&req("GET", "/api/v9/info", Some(&secret), ""))
                .status,
            404
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn tokens_are_made_listed_and_deleted_and_logged() {
        let (app, secret, d) = app("tokens");
        let r = app.handle(&req(
            "POST",
            "/api/v1/tokens",
            Some(&secret),
            r#"{"name":"ci"}"#,
        ));
        assert_eq!(r.status, 201);
        let made = body(&r);
        let new = made["token"].as_str().unwrap().to_string();
        let id = made["id"].as_str().unwrap().to_string();
        assert_eq!(
            app.handle(&req("GET", "/api/v1/info", Some(&new), ""))
                .status,
            200
        );
        let list = body(&app.handle(&req("GET", "/api/v1/tokens", Some(&new), "")));
        assert_eq!(list["tokens"].as_array().unwrap().len(), 2);
        assert!(!list.to_string().contains(&new[4..]), "token secret listed");
        assert_eq!(
            app.handle(&req(
                "POST",
                "/api/v1/tokens",
                Some(&secret),
                r#"{"name":""}"#
            ))
            .status,
            400
        );
        let own = format!("/api/v1/tokens/{id}");
        assert_eq!(app.handle(&req("DELETE", &own, Some(&new), "")).status, 409);
        assert_eq!(
            app.handle(&req("DELETE", &own, Some(&secret), "")).status,
            204
        );
        assert_eq!(
            app.handle(&req("GET", "/api/v1/info", Some(&new), ""))
                .status,
            401
        );
        let ev = body(&app.handle(&req("GET", "/api/v1/events?limit=2", Some(&secret), "")));
        let kinds: Vec<&str> = ev["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["token.delete", "token.create"]);
        assert_eq!(ev["events"][0]["actor"], "ops");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn metrics_need_a_token_of_any_role_and_count_requests() {
        let (app, secret, d) = app("metrics");
        let (t, viewer) = new_token("prom", Role::Viewer);
        app.store.update(|tx| tx.put(t)).unwrap();
        let r = app.handle(&req("GET", "/metrics", None, ""));
        assert_eq!(r.status, 401);
        assert_eq!(app.handle(&req("GET", "/readyz", None, "")).status, 200);
        assert_eq!(
            app.handle(&req("GET", "/api/v1/info", Some(&secret), ""))
                .status,
            200
        );
        let r = app.handle(&req("GET", "/metrics", Some(&viewer), ""));
        assert_eq!(r.status, 200);
        assert!(r.headers[0].1.starts_with("text/plain; version=0.0.4"));
        let text = String::from_utf8(r.body).unwrap();
        assert!(text.contains("edgeslot_fleet_http_requests_total{class=\"api\",code=\"2xx\"} 1\n"));
        assert!(
            text.contains("edgeslot_fleet_http_requests_total{class=\"other\",code=\"4xx\"} 1\n")
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_token_written_by_the_cli_while_running_is_accepted() {
        let (app, _secret, d) = app("cli");
        let other = Store::open(&d).unwrap();
        let (t, secret) = new_token("late", Role::Admin);
        other.update(|tx| tx.put(t)).unwrap();
        assert_eq!(
            app.handle(&req("GET", "/api/v1/info", Some(&secret), ""))
                .status,
            200
        );
        std::fs::remove_dir_all(&d).unwrap();
    }
}
