//! Routes of the fleet API (`/api/v1`, docs/FLEET.md) and operator
//! authentication.

use serde_json::{json, Value};

use crate::http::{Request, Response};
use crate::store::{self, Store, Token};

pub const API_VERSION: u32 = 1;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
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
    /// The package repository the devices pull from (`serve --repo`).
    pub repo: Option<crate::releases::Repo>,
    /// The server's own key (`<data>/server.key`): signs configuration
    /// files; devices learn its public half when they enroll.
    pub key: Option<edgeslotd::sign::Signer>,
}

/// Loads the server key from the data folder, making it on the first run.
pub fn server_key(dir: &std::path::Path) -> Result<edgeslotd::sign::Signer, String> {
    let path = dir.join("server.key");
    if !path.exists() {
        edgeslotd::sign::keygen(&dir.join("server"), "edgeslot fleet server key")?;
    }
    edgeslotd::sign::Signer::load(&path)
}

/// Who made a request.
#[derive(Debug, Clone, PartialEq)]
pub enum Caller {
    Operator { token: String, name: String },
}

impl Caller {
    pub fn name(&self) -> &str {
        match self {
            Caller::Operator { name, .. } => name,
        }
    }
}

pub fn token_digest(token: &str) -> String {
    edgeslotd::sha256::hex(&edgeslotd::sha256::digest(token.as_bytes()))
}

/// A new operator token: `esf_` and 64 hex digits; the record keeps only
/// its digest. Returns the record and the token (shown once).
pub fn new_token(name: &str) -> (Token, String) {
    let secret = format!("esf_{}", store::hex(&store::random(32)));
    let sha256 = token_digest(&secret);
    let t = Token {
        id: format!("t{}", &sha256[..10]),
        name: name.to_string(),
        sha256,
        created: store::now(),
        last_used: 0,
    };
    (t, secret)
}

fn bearer(req: &Request) -> Option<&str> {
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
        App {
            key,
            store,
            started: store::now(),
            clock: std::sync::atomic::AtomicU64::new(0),
            demo: std::sync::atomic::AtomicBool::new(false),
            repo: None,
        }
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
        if !secret.starts_with("esf_") {
            return None;
        }
        let digest = token_digest(secret);
        let find = |d: &store::Data| d.tokens.values().find(|t| t.sha256 == digest).cloned();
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
        Some(Caller::Operator {
            token: t.id,
            name: t.name,
        })
    }

    /// `POST /api/v1/session` `{"token"}`: checks the token and sets the
    /// session cookie.
    fn login(&self, req: &Request) -> Response {
        let token = serde_json::from_slice::<Value>(&req.body)
            .ok()
            .and_then(|v| v["token"].as_str().map(|t| t.trim().to_string()))
            .unwrap_or_default();
        let probe = Request {
            headers: vec![("authorization".into(), format!("Bearer {token}"))],
            ..Default::default()
        };
        match self.operator(&probe) {
            Some(c) => {
                let name = c.name().to_string();
                self.store
                    .update(|tx| tx.event("session.login", "", &name, "panel login"));
                Response::json(200, &json!({"name": name}))
                    .with_header("Set-Cookie", &session_cookie(req, &token, SESSION_SECS))
            }
            None => Response::error(401, "unauthorized", "token not valid"),
        }
    }

    pub fn handle(&self, req: &Request) -> Response {
        let mut resp = self.route(req);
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
            // Device requests carry their own credentials.
            ("POST", ["api", "v1", "enroll"]) => self.enroll(req),
            ("POST", ["api", "v1", "devices", id, "heartbeat"]) => self.heartbeat(req, id),
            // The panel's login: the operator token becomes a session cookie.
            ("POST", ["api", "v1", "session"]) => self.login(req),
            ("DELETE", ["api", "v1", "session"]) => Response::new(204, "text/plain", "")
                .with_header("Set-Cookie", &session_cookie(req, "", 0)),
            (_, ["api", "v1", rest @ ..]) => {
                let Some(caller) = self.operator(req) else {
                    return Response::error(401, "unauthorized", "operator token required")
                        .with_header("WWW-Authenticate", "Bearer");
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
                self.operator_api(m, rest, req, &caller)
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
                Response::json(200, &v)
            }
            ("GET", ["events"]) => {
                let limit = req
                    .query("limit")
                    .and_then(|l| l.parse::<usize>().ok())
                    .unwrap_or(100)
                    .min(store::EVENTS_IN_MEMORY);
                let events: Vec<Value> = self.store.read(|d| {
                    d.events
                        .iter()
                        .rev()
                        .take(limit)
                        .map(|e| serde_json::to_value(e).unwrap_or(Value::Null))
                        .collect()
                });
                Response::json(200, &json!({ "events": events }))
            }
            ("GET", ["tokens"]) => {
                let list: Vec<Value> = self.store.read(|d| {
                    d.tokens
                        .values()
                        .map(|t| json!({"id": t.id, "name": t.name, "created": t.created, "last_used": t.last_used}))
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
                let (t, secret) = new_token(name);
                let id = t.id.clone();
                let r = self.store.update(|tx| {
                    tx.put(t)?;
                    tx.event(
                        "token.create",
                        "",
                        caller.name(),
                        format!("token {id} ({name})"),
                    );
                    Ok::<_, String>(())
                });
                match r {
                    Ok(()) => {
                        Response::json(201, &json!({"id": id, "name": name, "token": secret}))
                    }
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            ("DELETE", ["tokens", id]) => {
                let Caller::Operator { token, .. } = caller;
                if token == id {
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
            (_, ["info" | "events" | "tokens" | "releases", ..]) => {
                Response::error(405, "method_not_allowed", "method not allowed")
            }
            _ => self
                .device_api(m, rest, req, caller)
                .or_else(|| self.rollout_api(m, rest, req, caller))
                .or_else(|| self.config_api(m, rest, req, caller))
                .unwrap_or_else(|| Response::error(404, "not_found", "no such endpoint")),
        }
    }

    pub fn info(&self) -> Value {
        let now = store::now();
        json!({
            "name": "edgeslot-fleet",
            "version": VERSION,
            "api": API_VERSION,
            "time": now,
            "started": self.started,
            "uptime": now.saturating_sub(self.started),
            "demo": self.demo.load(std::sync::atomic::Ordering::Relaxed),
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
        let (t, secret) = new_token("ops");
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
    fn a_token_written_by_the_cli_while_running_is_accepted() {
        let (app, _secret, d) = app("cli");
        let other = Store::open(&d).unwrap();
        let (t, secret) = new_token("late");
        other.update(|tx| tx.put(t)).unwrap();
        assert_eq!(
            app.handle(&req("GET", "/api/v1/info", Some(&secret), ""))
                .status,
            200
        );
        std::fs::remove_dir_all(&d).unwrap();
    }
}
