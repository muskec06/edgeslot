//! Operator accounts: users with a password and a role, panel sessions,
//! the login rate limit and the role check for every API route
//! (docs/FLEET.md, "Users and roles").

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};
use crate::store;

/// What a caller may do. Ordered: each role can do what the one before it
/// can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Reads everything except users and tokens.
    Viewer,
    /// Also changes devices, rollouts, configuration and groups.
    Operator,
    /// Also manages users and API tokens. Tokens made before roles existed
    /// are admin tokens.
    #[default]
    Admin,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "viewer" => Some(Role::Viewer),
            "operator" => Some(Role::Operator),
            "admin" => Some(Role::Admin),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Operator => "operator",
            Role::Admin => "admin",
        }
    }
}

/// The role a request needs. `users/me/...` is open to every signed-in
/// user (their own password).
pub fn required(method: &str, rest: &[&str]) -> Role {
    match rest {
        ["users", "me", ..] => Role::Viewer,
        ["users" | "tokens" | "backup", ..] => Role::Admin,
        // The whole audit trail, signed (faz-26/04).
        ["events", "export"] => Role::Admin,
        // Who proposed and approved what (faz-29/04).
        ["audit", ..] => Role::Admin,
        // A window holds updates back: only an admin changes one.
        ["windows", ..] if method != "GET" => Role::Admin,
        _ if method == "GET" => Role::Viewer,
        _ => Role::Operator,
    }
}

/// A user record (`<data>/users/<name>.json`). The name is the id.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct User {
    pub id: String,
    pub role: Role,
    /// `pbkdf2-sha256$<rounds>$<salt hex>$<hash hex>`.
    pub password: String,
    pub created: u64,
    #[serde(default)]
    pub last_login: u64,
    /// Second factor (faz-23/03): the TOTP secret (base32) once confirmed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp: Option<String>,
    /// A secret shown for enrollment, not confirmed with a code yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_pending: Option<String>,
    /// The last time step a code signed in with: it and older are refused.
    #[serde(default)]
    pub totp_step: u64,
    /// SHA-256 (hex) of the unused recovery codes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recovery: Vec<String>,
    /// Devices this user reaches (faz-29/03); empty: the whole fleet.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub scope: crate::scope::Scope,
    /// Signed in through the identity provider (faz-30/04a): `issuer|sub`.
    /// Such a user has no password; the provider owns the second factor.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sso: String,
}

impl User {
    pub fn new(id: &str, role: Role, password: &str, created: u64) -> User {
        User {
            id: id.to_string(),
            role,
            password: hash_password(password),
            created,
            last_login: 0,
            totp: None,
            totp_pending: None,
            totp_step: 0,
            recovery: Vec::new(),
            scope: Default::default(),
            sso: String::new(),
        }
    }

    /// Accepts a TOTP code (not one used before) or an unused recovery
    /// code, which is then spent. `Some(true)`: a recovery code.
    fn second_factor(&mut self, code: &str, now: u64) -> Option<bool> {
        let secret = self.totp.as_deref()?;
        if let Some(step) = crate::totp::check(secret, code, now) {
            if step > self.totp_step {
                self.totp_step = step;
                return Some(false);
            }
            return None;
        }
        let digest = crate::api::token_digest(&recovery_form(code));
        let i = self.recovery.iter().position(|r| *r == digest)?;
        self.recovery.remove(i);
        Some(true)
    }
}

/// Recovery codes: ten of `xxxxx-xxxxx` (hex), shown once.
pub const RECOVERY_CODES: usize = 10;

fn recovery_form(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// New recovery codes: (shown, kept digests).
fn new_recovery() -> (Vec<String>, Vec<String>) {
    (0..RECOVERY_CODES)
        .map(|_| {
            let h = store::hex(&store::random(5));
            let shown = format!("{}-{}", &h[..5], &h[5..]);
            let digest = crate::api::token_digest(&recovery_form(&shown));
            (shown, digest)
        })
        .unzip()
}

impl store::Record for User {
    const KIND: &'static str = "users";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut store::Data) -> &mut std::collections::BTreeMap<String, Self> {
        &mut d.users
    }
}

/// PBKDF2 rounds for new passwords (about 0.1 s on a small ARM board's
/// worth of SHA-256; tests use fewer).
#[cfg(not(test))]
pub const ROUNDS: u32 = 100_000;
#[cfg(test)]
pub const ROUNDS: u32 = 1_000;
pub const MIN_PASSWORD: usize = 10;
pub const MAX_PASSWORD: usize = 256;

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    use edgeslotd::sha256::{digest, Sha256};
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::default();
    inner.update(&k.map(|b| b ^ 0x36));
    for p in parts {
        inner.update(p);
    }
    let mut outer = Sha256::default();
    outer.update(&k.map(|b| b ^ 0x5c));
    outer.update(&inner.finish());
    outer.finish()
}

/// PBKDF2-HMAC-SHA256 with one 32-byte block (RFC 8018).
pub fn pbkdf2(password: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut u = hmac_sha256(password, &[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..rounds {
        u = hmac_sha256(password, &[&u]);
        for (o, b) in out.iter_mut().zip(u) {
            *o ^= b;
        }
    }
    out
}

pub fn hash_password(password: &str) -> String {
    let salt = store::random(16);
    let h = pbkdf2(password.as_bytes(), &salt, ROUNDS);
    format!(
        "pbkdf2-sha256${ROUNDS}${}${}",
        store::hex(&salt),
        store::hex(&h)
    )
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    let mut it = stored.split('$');
    let (Some("pbkdf2-sha256"), Some(rounds), Some(salt), Some(hash), None) =
        (it.next(), it.next(), it.next(), it.next(), it.next())
    else {
        return false;
    };
    let (Ok(rounds), Some(salt), Some(hash)) = (rounds.parse::<u32>(), unhex(salt), unhex(hash))
    else {
        return false;
    };
    if !(1..=10_000_000).contains(&rounds) {
        return false;
    }
    let got = pbkdf2(password.as_bytes(), &salt, rounds);
    // Constant time: every byte is compared.
    hash.len() == 32 && got.iter().zip(&hash).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0
}

pub fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name != "me"
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
}

fn check_password(p: &str) -> Result<(), Response> {
    if (MIN_PASSWORD..=MAX_PASSWORD).contains(&p.chars().count()) {
        Ok(())
    } else {
        Err(Response::error(
            400,
            "weak_password",
            &format!("password: {MIN_PASSWORD}-{MAX_PASSWORD} characters"),
        ))
    }
}

/// Panel sessions of users, in memory: a restart signs everybody out.
/// Keyed by the SHA-256 of the cookie value.
#[derive(Default)]
pub struct Sessions(Mutex<HashMap<String, Session>>);

pub const SESSION_PREFIX: &str = "ess_";

/// One open panel session (faz-31/03).
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub user: String,
    /// A short handle to show and close it by (not the cookie, nor
    /// enough to make one).
    pub id: String,
    pub opened: u64,
    pub last_used: u64,
    pub expires: u64,
    /// The client address it was opened from.
    pub addr: String,
    /// How it was opened: `password`, `password+2fa`, `recovery code`, `sso`.
    pub via: String,
    /// The browser's User-Agent, cut short.
    pub agent: String,
}

/// Where a session comes from, for [`Sessions::open`].
pub struct Origin<'a> {
    pub addr: String,
    pub via: &'a str,
    pub agent: &'a str,
    pub secs: u64,
}

impl Origin<'_> {
    pub fn of<'a>(req: &'a Request, via: &'a str, secs: u64) -> Origin<'a> {
        Origin {
            addr: client_ip(req).to_string(),
            via,
            agent: req.header("user-agent").unwrap_or(""),
            secs,
        }
    }
}

impl Session {
    pub fn json(&self, current: Option<&str>) -> Value {
        json!({"id": self.id, "opened": self.opened, "last_used": self.last_used,
               "expires": self.expires, "addr": self.addr, "via": self.via,
               "agent": self.agent, "current": current == Some(self.id.as_str())})
    }
}

/// Last-use times are written at most this often (a busy panel polls).
const TOUCH_EVERY: u64 = 30;

impl Sessions {
    pub fn open(&self, user: &str, now: u64, o: Origin) -> String {
        let secret = format!("{SESSION_PREFIX}{}", store::hex(&store::random(32)));
        let key = crate::api::token_digest(&secret);
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.retain(|_, x| x.expires > now);
        m.insert(
            key.clone(),
            Session {
                user: user.to_string(),
                id: key[..16].to_string(),
                opened: now,
                last_used: now,
                expires: now + o.secs,
                addr: o.addr,
                via: o.via.to_string(),
                agent: o.agent.chars().take(160).collect(),
            },
        );
        secret
    }

    /// The user of a live session, marking it used.
    pub fn user(&self, secret: &str, now: u64) -> Option<String> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let x = m.get_mut(&crate::api::token_digest(secret))?;
        if x.expires <= now {
            return None;
        }
        if now >= x.last_used + TOUCH_EVERY {
            x.last_used = now;
        }
        Some(x.user.clone())
    }

    /// The handle of the session behind a cookie value.
    pub fn id_of(secret: &str) -> String {
        crate::api::token_digest(secret)[..16].to_string()
    }

    /// A user's live sessions, newest first.
    pub fn of_user(&self, user: &str, now: u64) -> Vec<Session> {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut v: Vec<Session> = m
            .values()
            .filter(|x| x.user == user && x.expires > now)
            .cloned()
            .collect();
        v.sort_by(|a, b| b.opened.cmp(&a.opened).then(a.id.cmp(&b.id)));
        v
    }

    /// Live sessions per user.
    pub fn counts(&self, now: u64) -> HashMap<String, usize> {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut c = HashMap::new();
        for x in m.values().filter(|x| x.expires > now) {
            *c.entry(x.user.clone()).or_default() += 1;
        }
        c
    }

    /// Closes one session of a user by its handle.
    pub fn close_id(&self, user: &str, id: &str) -> Option<Session> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let key = m
            .iter()
            .find(|(_, x)| x.user == user && x.id == id)
            .map(|(k, _)| k.clone())?;
        m.remove(&key)
    }

    pub fn close(&self, secret: &str) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.remove(&crate::api::token_digest(secret));
    }

    /// Signs a user out everywhere but this session (`None`: everywhere);
    /// how many were closed.
    pub fn close_user_except(&self, user: &str, keep: Option<&str>) -> usize {
        let keep = keep.map(crate::api::token_digest);
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let before = m.len();
        m.retain(|k, x| x.user != user || Some(k) == keep.as_ref());
        before - m.len()
    }

    /// Signs a user out everywhere (password change, role change, removal).
    pub fn close_user(&self, user: &str) -> usize {
        self.close_user_except(user, None)
    }
}

/// Failed logins per key (client address, user name and address, ...):
/// at most `tries` a minute ([`LOGIN_TRIES`] by default).
pub struct Limiter<K = IpAddr>(Mutex<HashMap<K, (u64, u32)>>, u32);

impl<K> Default for Limiter<K> {
    fn default() -> Self {
        Limiter(Mutex::new(HashMap::new()), LOGIN_TRIES)
    }
}

pub const LOGIN_TRIES: u32 = 10;
/// Wrong passwords for one user name from all addresses together, a
/// minute (faz-24/01): one address cannot lock someone out (it stops at
/// [`LOGIN_TRIES`]); a spread-out guess is still slowed.
pub const NAME_TRIES: u32 = 100;

impl<K: std::hash::Hash + Eq> Limiter<K> {
    pub fn with_tries(tries: u32) -> Self {
        Limiter(Mutex::new(HashMap::new()), tries)
    }

    pub fn blocked(&self, key: &K, now: u64) -> bool {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.get(key)
            .is_some_and(|(start, n)| now < start + 60 && *n >= self.1)
    }

    pub fn failed(&self, key: K, now: u64) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() > 10_000 {
            m.retain(|_, (start, _)| now < *start + 60);
        }
        let e = m.entry(key).or_insert((now, 0));
        if now >= e.0 + 60 {
            *e = (now, 0);
        }
        e.1 += 1;
    }
}

/// The client's address: the reverse proxy's `X-Forwarded-For` when the
/// connection comes from this machine, else the peer.
pub fn client_ip(req: &Request) -> IpAddr {
    let peer = req
        .peer
        .map(|p| p.ip())
        .unwrap_or(IpAddr::from([127, 0, 0, 1]));
    if peer.is_loopback() {
        if let Some(ip) = req
            .header("x-forwarded-for")
            .and_then(|h| h.split(',').next_back())
            .and_then(|s| s.trim().parse().ok())
        {
            return ip;
        }
    }
    peer
}

/// A scope for the event log: `all` when empty.
fn or_all(s: &crate::scope::Scope) -> String {
    if s.is_empty() {
        "all".into()
    } else {
        crate::scope::text(s)
    }
}

fn user_json(u: &User) -> Value {
    json!({"name": u.id, "role": u.role, "created": u.created, "last_login": u.last_login,
           "totp": u.totp.is_some(), "recovery_left": u.recovery.len(), "scope": u.scope,
           "sso": !u.sso.is_empty()})
}

impl App {
    /// `POST /api/v1/session` with `{"user","password"[,"code"]}`: a user
    /// session. A user with a second factor also needs `code`: without it
    /// the answer is 403 `totp_required`, with a wrong one 401.
    pub(crate) fn user_login(
        &self,
        req: &Request,
        name: &str,
        password: &str,
        code: Option<&str>,
    ) -> Response {
        let now = self.now();
        let ip = client_ip(req);
        let key: String = name.chars().take(32).collect();
        let from = (key.clone(), ip);
        if self.limiter.blocked(&ip, now)
            || self.user_limiter.blocked(&from, now)
            || self.name_limiter.blocked(&key, now)
        {
            return Response::error(
                429,
                "too_many_attempts",
                "too many failed logins; wait a minute",
            );
        }
        let user = self.store.read(|d| d.users.get(name).cloned()).or_else(|| {
            self.store.reload::<User>().ok()?;
            self.store.read(|d| d.users.get(name).cloned())
        });
        let ok = match &user {
            Some(u) => verify_password(password, &u.password),
            None => {
                // The same work for an unknown name, so timing does not
                // tell which names exist.
                verify_password(password, &format!("pbkdf2-sha256${ROUNDS}$00$00"));
                false
            }
        };
        // A wrong password counts for this address and, loosely, for the
        // name; a wrong code (the password was right) counts strictly for
        // the name: six digits are guessed from many addresses otherwise.
        let fail = |why: &str, code: bool| {
            self.limiter.failed(ip, now);
            if code {
                self.code_limiter.failed(key.clone(), now);
            } else {
                self.user_limiter.failed(from.clone(), now);
                self.name_limiter.failed(key.clone(), now);
            }
            self.store.update(|tx| {
                tx.event(
                    "session.failed",
                    "",
                    "",
                    format!("login failed for {key:?} from {ip}: {why}"),
                )
            });
        };
        let Some(mut u) = user.filter(|_| ok) else {
            fail("wrong user name or password", false);
            return Response::error(401, "unauthorized", "wrong user name or password");
        };
        let mut how = "panel login";
        let mut via = "password";
        if u.totp.is_some() && self.code_limiter.blocked(&key, now) {
            return Response::error(
                429,
                "too_many_attempts",
                "too many wrong codes for this user; wait a minute",
            );
        }
        if u.totp.is_some() {
            match code.map(str::trim).filter(|c| !c.is_empty()) {
                None => {
                    return Response::error(
                        403,
                        "totp_required",
                        "enter the code from your authenticator app",
                    )
                }
                Some(c) => match u.second_factor(c, now) {
                    Some(false) => {
                        how = "panel login (two-factor)";
                        via = "password+2fa";
                    }
                    Some(true) => {
                        how = "panel login with a recovery code";
                        via = "recovery code";
                    }
                    None => {
                        fail("wrong two-factor code", true);
                        return Response::error(401, "wrong_code", "wrong or used code");
                    }
                },
            }
        }
        let secret = self
            .sessions
            .open(&u.id, now, Origin::of(req, via, crate::api::SESSION_SECS));
        u.last_login = now;
        let (id, role) = (u.id.clone(), u.role);
        let _ = self.store.update(|tx| {
            tx.put(u)?;
            tx.event("session.login", "", &id, how);
            Ok::<_, String>(())
        });
        Response::json(200, &json!({"name": id, "role": role})).with_header(
            "Set-Cookie",
            &crate::api::session_cookie(req, &secret, crate::api::SESSION_SECS),
        )
    }

    /// Whether a caller may use only its own account pages: a user without
    /// a second factor while the server requires one (`--require-2fa`).
    pub(crate) fn needs_2fa(&self, caller: &Caller) -> bool {
        self.require_2fa.load(std::sync::atomic::Ordering::Relaxed)
            && caller.token.is_empty()
            && !self.store.read(|d| {
                d.users
                    .get(caller.name())
                    .is_some_and(|u| u.totp.is_some() || !u.sso.is_empty())
            })
    }

    /// `/api/v1/users/me/2fa...`: the caller's own second factor.
    fn own_2fa(&self, m: &str, what: Option<&str>, b: &Value, caller: &Caller) -> Response {
        let Some(mut u) = self
            .store
            .read(|d| d.users.get(caller.name()).cloned())
            .filter(|_| caller.token.is_empty())
        else {
            return Response::error(409, "not_a_user", "API tokens have no second factor");
        };
        let now = self.now();
        let save = |u: User, event: &str| {
            let id = u.id.clone();
            let event = event.to_string();
            self.store
                .update(|tx| {
                    tx.put(u)?;
                    tx.event("user.2fa", "", &id, event);
                    Ok::<_, String>(())
                })
                .map_err(|e| Response::error(500, "store", &e))
        };
        match (m, what) {
            // Start: a new secret, shown once; the password proves it is you.
            ("POST", None) => {
                if u.totp.is_some() {
                    return Response::error(409, "enabled", "two-factor sign-in is already on");
                }
                if !verify_password(b["password"].as_str().unwrap_or(""), &u.password) {
                    return Response::error(403, "wrong_password", "the password is wrong");
                }
                let secret = crate::totp::base32(&store::random(20));
                let uri = crate::totp::uri("Edgeslot Fleet", &u.id, &secret);
                u.totp_pending = Some(secret.clone());
                match save(u, "two-factor setup started") {
                    Ok(()) => Response::json(200, &json!({"secret": secret, "uri": uri})),
                    Err(r) => r,
                }
            }
            // Confirm with a code from the app: on, with recovery codes.
            ("POST", Some("confirm")) => {
                let Some(secret) = u.totp_pending.clone() else {
                    return Response::error(409, "not_started", "start the setup first");
                };
                let Some(step) = crate::totp::check(&secret, b["code"].as_str().unwrap_or(""), now)
                else {
                    return Response::error(400, "wrong_code", "that code does not match");
                };
                let (shown, kept) = new_recovery();
                u.totp = Some(secret);
                u.totp_pending = None;
                u.totp_step = step;
                u.recovery = kept;
                let id = u.id.clone();
                match save(u, "two-factor sign-in turned on") {
                    Ok(()) => {
                        // Other sessions were opened without it.
                        self.sessions.close_user_except(&id, caller_session(b));
                        Response::json(200, &json!({ "recovery_codes": shown }))
                    }
                    Err(r) => r,
                }
            }
            // New recovery codes (a code from the app needed).
            ("POST", Some("recovery")) => {
                if u.second_factor(b["code"].as_str().unwrap_or(""), now) != Some(false) {
                    return Response::error(
                        403,
                        "wrong_code",
                        "a current code from the app is needed",
                    );
                }
                let (shown, kept) = new_recovery();
                u.recovery = kept;
                match save(u, "new recovery codes") {
                    Ok(()) => Response::json(200, &json!({ "recovery_codes": shown })),
                    Err(r) => r,
                }
            }
            // Off: the password and a code (or a recovery code).
            ("POST", Some("disable")) => {
                if self.require_2fa.load(std::sync::atomic::Ordering::Relaxed) {
                    return Response::error(
                        409,
                        "required",
                        "this server requires two-factor sign-in",
                    );
                }
                if u.totp.is_none() {
                    return Response::error(409, "not_enabled", "two-factor sign-in is off");
                }
                if !verify_password(b["password"].as_str().unwrap_or(""), &u.password)
                    || u.second_factor(b["code"].as_str().unwrap_or(""), now)
                        .is_none()
                {
                    return Response::error(403, "wrong_code", "the password or the code is wrong");
                }
                u.totp = None;
                u.totp_pending = None;
                u.recovery.clear();
                match save(u, "two-factor sign-in turned off") {
                    Ok(()) => Response::new(204, "text/plain", ""),
                    Err(r) => r,
                }
            }
            _ => Response::error(405, "method_not_allowed", "method not allowed"),
        }
    }

    /// The user behind a session cookie.
    pub(crate) fn session_caller(&self, secret: &str) -> Option<Caller> {
        let name = self.sessions.user(secret, self.now())?;
        let u = self.store.read(|d| d.users.get(&name).cloned())?;
        Some(Caller {
            token: String::new(),
            name: u.id,
            role: u.role,
            scope: u.scope,
        })
    }

    /// `/api/v1/users...` (admin, except `users/me/password`).
    pub(crate) fn users_api(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let body = || {
            serde_json::from_slice::<Value>(&req.body)
                .map_err(|e| Response::error(400, "bad_json", &e.to_string()))
        };
        let r = match (m, rest) {
            (_, ["users", "me", "2fa", what @ ..]) if what.len() <= 1 => {
                let b = if req.body.is_empty() {
                    Value::Null
                } else {
                    match body() {
                        Ok(b) => b,
                        Err(r) => return Some(r),
                    }
                };
                let mut b = b;
                if let Some(s) = req.cookie(crate::api::COOKIE) {
                    b["_session"] = json!(s);
                }
                self.own_2fa(m, what.first().copied(), &b, caller)
            }
            // An admin turns a user's second factor off (a lost phone).
            ("DELETE", ["users", name, "2fa"]) => {
                let r = self.store.update(|tx| {
                    let Some(mut u) = tx.data.users.get(*name).cloned() else {
                        return Err(Response::error(404, "not_found", "no such user"));
                    };
                    u.totp = None;
                    u.totp_pending = None;
                    u.recovery.clear();
                    tx.put(u).map_err(|e| Response::error(500, "store", &e))?;
                    tx.event(
                        "user.2fa",
                        "",
                        caller.name(),
                        format!("two-factor sign-in of {name} reset"),
                    );
                    Ok(())
                });
                match r {
                    Ok(()) => {
                        self.sessions.close_user(name);
                        Response::new(204, "text/plain", "")
                    }
                    Err(r) => r,
                }
            }
            ("GET", ["users"]) => {
                let counts = self.sessions.counts(self.now());
                let list: Vec<Value> = self.store.read(|d| {
                    d.users
                        .values()
                        .map(|u| {
                            let mut v = user_json(u);
                            v["sessions"] = json!(counts.get(&u.id).copied().unwrap_or(0));
                            v
                        })
                        .collect()
                });
                Response::json(200, &json!({ "users": list }))
            }
            // Open sessions (faz-31/03): one's own, or (admin) a user's.
            ("GET", ["users", name, "sessions"]) => {
                let me = *name == "me";
                if me && caller.token_only() {
                    return Some(no_sessions());
                }
                let user = if me { caller.name() } else { name };
                if !me && !self.store.read(|d| d.users.contains_key(user)) {
                    return Some(Response::error(404, "not_found", "no such user"));
                }
                let current = req.cookie(crate::api::COOKIE).map(Sessions::id_of);
                let list: Vec<Value> = self
                    .sessions
                    .of_user(user, self.now())
                    .iter()
                    .map(|x| x.json(current.as_deref()))
                    .collect();
                Response::json(200, &json!({ "user": user, "sessions": list }))
            }
            // Close one session, or all (own: all but this one).
            ("DELETE", ["users", name, "sessions", rest @ ..]) if rest.len() <= 1 => {
                let me = *name == "me";
                if me && caller.token_only() {
                    return Some(no_sessions());
                }
                let user = if me { caller.name() } else { name };
                let (n, what) = match rest.first() {
                    Some(id) => match self.sessions.close_id(user, id) {
                        Some(x) => (
                            1,
                            format!("session of {user} from {} ({}) closed", x.addr, x.via),
                        ),
                        None => return Some(Response::error(404, "not_found", "no such session")),
                    },
                    None => {
                        let keep = if me {
                            req.cookie(crate::api::COOKIE)
                        } else {
                            None
                        };
                        let n = self.sessions.close_user_except(user, keep);
                        (
                            n,
                            if me {
                                format!("{user} signed out everywhere else ({n} sessions)")
                            } else {
                                format!("{user} signed out everywhere ({n} sessions)")
                            },
                        )
                    }
                };
                self.store
                    .update(|tx| tx.event("session.close", "", caller.name(), what));
                Response::json(200, &json!({ "closed": n }))
            }
            ("POST", ["users"]) => {
                let b = match body() {
                    Ok(b) => b,
                    Err(r) => return Some(r),
                };
                let name = b["name"].as_str().unwrap_or("");
                if !valid_name(name) {
                    return Some(Response::error(
                        400,
                        "bad_name",
                        "name: 1-32 of a-z 0-9 _ - (not \"me\")",
                    ));
                }
                let Some(role) = b["role"].as_str().and_then(Role::parse) else {
                    return Some(Response::error(
                        400,
                        "bad_role",
                        "role: viewer, operator or admin",
                    ));
                };
                let password = b["password"].as_str().unwrap_or("");
                if let Err(r) = check_password(password) {
                    return Some(r);
                }
                let scope = match crate::scope::from_body(&b) {
                    Ok(s) => s.unwrap_or_default(),
                    Err(r) => return Some(r),
                };
                if role == Role::Admin && !scope.is_empty() {
                    return Some(crate::scope::admin_refused());
                }
                let mut u = User::new(name, role, password, self.now());
                u.scope = scope;
                let within = if u.scope.is_empty() {
                    String::new()
                } else {
                    format!(", scope {}", crate::scope::text(&u.scope))
                };
                let v = user_json(&u);
                let r = self.store.update(|tx| {
                    if tx.data.users.contains_key(name) {
                        return Err(Response::error(
                            409,
                            "exists",
                            "a user with this name exists",
                        ));
                    }
                    tx.put(u).map_err(|e| Response::error(500, "store", &e))?;
                    tx.event(
                        "user.create",
                        "",
                        caller.name(),
                        format!("user {name} ({}{within})", role.as_str()),
                    );
                    Ok(())
                });
                match r {
                    Ok(()) => Response::json(201, &v),
                    Err(r) => r,
                }
            }
            ("POST", ["users", "me", "password"]) => {
                let b = match body() {
                    Ok(b) => b,
                    Err(r) => return Some(r),
                };
                let Some(mut u) = self
                    .store
                    .read(|d| d.users.get(caller.name()).cloned())
                    .filter(|_| caller.token.is_empty())
                else {
                    return Some(Response::error(
                        409,
                        "not_a_user",
                        "API tokens have no password",
                    ));
                };
                if !verify_password(b["old"].as_str().unwrap_or(""), &u.password) {
                    return Some(Response::error(
                        403,
                        "wrong_password",
                        "the current password is wrong",
                    ));
                }
                let new = b["new"].as_str().unwrap_or("");
                if let Err(r) = check_password(new) {
                    return Some(r);
                }
                u.password = hash_password(new);
                let id = u.id.clone();
                let r = self.store.update(|tx| {
                    tx.put(u)?;
                    tx.event("user.password", "", &id, "own password changed");
                    Ok::<_, String>(())
                });
                match r {
                    Ok(()) => {
                        self.sessions.close_user(&id);
                        Response::new(204, "text/plain", "")
                    }
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            ("PATCH", ["users", name]) => {
                let b = match body() {
                    Ok(b) => b,
                    Err(r) => return Some(r),
                };
                let role = match b.get("role").map(|r| r.as_str().and_then(Role::parse)) {
                    None => None,
                    Some(Some(r)) => Some(r),
                    Some(None) => {
                        return Some(Response::error(
                            400,
                            "bad_role",
                            "role: viewer, operator or admin",
                        ))
                    }
                };
                let scope = match crate::scope::from_body(&b) {
                    Ok(s) => s,
                    Err(r) => return Some(r),
                };
                let password = b.get("password").map(|p| p.as_str().unwrap_or(""));
                if let Some(p) = password {
                    if let Err(r) = check_password(p) {
                        return Some(r);
                    }
                }
                let hashed = password.map(hash_password);
                let r = self.store.update(|tx| {
                    let Some(mut u) = tx.data.users.get(*name).cloned() else {
                        return Err(Response::error(404, "not_found", "no such user"));
                    };
                    let mut what = vec![];
                    if let Some(r) = role.filter(|r| *r != u.role) {
                        if u.role == Role::Admin && last_admin(&tx.data, name) {
                            return Err(Response::error(
                                409,
                                "last_admin",
                                "the last admin cannot lose the role",
                            ));
                        }
                        what.push(format!("role {} → {}", u.role.as_str(), r.as_str()));
                        u.role = r;
                    }
                    if let Some(s) = scope.filter(|s| *s != u.scope) {
                        what.push(format!("scope {} → {}", or_all(&u.scope), or_all(&s)));
                        u.scope = s;
                    }
                    if u.role == Role::Admin && !u.scope.is_empty() {
                        return Err(crate::scope::admin_refused());
                    }
                    if let Some(h) = hashed {
                        if !u.sso.is_empty() {
                            return Err(Response::error(
                                409,
                                "sso_user",
                                "this user signs in through the identity provider",
                            ));
                        }
                        u.password = h;
                        what.push("password reset".into());
                    }
                    let v = user_json(&u);
                    if !what.is_empty() {
                        tx.put(u).map_err(|e| Response::error(500, "store", &e))?;
                        tx.event(
                            "user.update",
                            "",
                            caller.name(),
                            format!("user {name}: {}", what.join(", ")),
                        );
                    }
                    Ok(v)
                });
                match r {
                    Ok(v) => {
                        self.sessions.close_user(name);
                        Response::json(200, &v)
                    }
                    Err(r) => r,
                }
            }
            ("DELETE", ["users", name]) => {
                if *name == caller.name() && caller.token.is_empty() {
                    return Some(Response::error(
                        409,
                        "own_user",
                        "a user cannot delete itself",
                    ));
                }
                let r = self.store.update(|tx| {
                    let Some(u) = tx.data.users.get(*name).cloned() else {
                        return Err(Response::error(404, "not_found", "no such user"));
                    };
                    if u.role == Role::Admin && last_admin(&tx.data, name) {
                        return Err(Response::error(
                            409,
                            "last_admin",
                            "the last admin cannot be deleted",
                        ));
                    }
                    tx.remove::<User>(name)
                        .map_err(|e| Response::error(500, "store", &e))?;
                    tx.event("user.delete", "", caller.name(), format!("user {name}"));
                    Ok(())
                });
                match r {
                    Ok(()) => {
                        self.sessions.close_user(name);
                        Response::new(204, "text/plain", "")
                    }
                    Err(r) => r,
                }
            }
            (_, ["users", ..]) => Response::error(405, "method_not_allowed", "method not allowed"),
            _ => return None,
        };
        Some(r)
    }
}

/// The caller's own session secret, passed along in the body by
/// [`App::users_api`] (`_session`).
fn no_sessions() -> Response {
    Response::error(
        409,
        "no_sessions",
        "an API token has no panel sessions; sign in as a user",
    )
}

fn caller_session(b: &Value) -> Option<&str> {
    b["_session"].as_str()
}

/// Whether `name` is the only admin user and no admin API token exists:
/// removing it would leave nobody to manage the server.
fn last_admin(d: &store::Data, name: &str) -> bool {
    !d.users
        .values()
        .any(|u| u.role == Role::Admin && u.id != name)
        && !d.tokens.values().any(|t| t.role == Role::Admin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbkdf2_matches_the_rfc_7914_vector() {
        // RFC 7914 §11: PBKDF2-HMAC-SHA256("passwd", "salt", 1, 64), first block.
        assert_eq!(
            store::hex(&pbkdf2(b"passwd", b"salt", 1)),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc"
        );
        let h = hash_password("correct horse");
        assert!(verify_password("correct horse", &h));
        assert!(!verify_password("correct hors", &h));
        assert!(!verify_password("x", "pbkdf2-sha256$0$00$00"));
        assert!(!verify_password("x", "garbage"));
    }

    #[test]
    fn roles_are_ordered_and_routes_need_the_right_one() {
        assert!(Role::Viewer < Role::Operator && Role::Operator < Role::Admin);
        assert_eq!(required("GET", &["devices"]), Role::Viewer);
        assert_eq!(required("POST", &["rollouts"]), Role::Operator);
        assert_eq!(required("GET", &["users"]), Role::Admin);
        assert_eq!(required("GET", &["tokens"]), Role::Admin);
        assert_eq!(required("GET", &["backup"]), Role::Admin);
        assert_eq!(required("POST", &["users", "me", "password"]), Role::Viewer);
        assert!(
            valid_name("ayse_k")
                && !valid_name("a.b")
                && !valid_name("me")
                && !valid_name("A")
                && !valid_name("")
        );
    }

    #[test]
    fn the_limiter_blocks_after_ten_failures_for_a_minute() {
        let l: Limiter = Limiter::default();
        let ip = IpAddr::from([10, 0, 0, 1]);
        for _ in 0..LOGIN_TRIES {
            assert!(!l.blocked(&ip, 100));
            l.failed(ip, 100);
        }
        assert!(l.blocked(&ip, 130));
        assert!(!l.blocked(&IpAddr::from([10, 0, 0, 2]), 130));
        assert!(!l.blocked(&ip, 161));
    }

    fn app(name: &str) -> (App, String, std::path::PathBuf) {
        let d = std::env::temp_dir().join(format!("es-fleet-users-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let store = store::Store::open(&d).unwrap();
        let (t, secret) = crate::api::new_token("root", Role::Admin);
        store.update(|tx| tx.put(t)).unwrap();
        (App::new(store), secret, d)
    }

    fn call(app: &App, m: &str, path: &str, auth: &str, body: Value) -> Response {
        let mut r = Request {
            method: m.into(),
            path: path.into(),
            body: if body.is_null() {
                vec![]
            } else {
                body.to_string().into_bytes()
            },
            peer: Some("10.1.2.3:5000".parse().unwrap()),
            ..Default::default()
        };
        if auth.starts_with(SESSION_PREFIX) {
            r.headers
                .push(("cookie".into(), format!("{}={auth}", crate::api::COOKIE)));
            r.headers
                .push((crate::api::PANEL_HEADER.into(), "1".into()));
        } else if !auth.is_empty() {
            r.headers
                .push(("authorization".into(), format!("Bearer {auth}")));
        }
        app.handle(&r)
    }

    fn login(app: &App, user: &str, pw: &str) -> Option<String> {
        let r = call(
            app,
            "POST",
            "/api/v1/session",
            "",
            json!({"user": user, "password": pw}),
        );
        if r.status != 200 {
            return None;
        }
        let c = r
            .headers
            .iter()
            .find(|(k, _)| k == "Set-Cookie")
            .unwrap()
            .1
            .clone();
        Some(
            c.split(';')
                .next()
                .unwrap()
                .split_once('=')
                .unwrap()
                .1
                .to_string(),
        )
    }

    #[test]
    fn each_role_can_do_exactly_its_share() {
        let (app, root, d) = app("roles");
        for (n, r) in [("vera", "viewer"), ("omer", "operator"), ("ada", "admin")] {
            let resp = call(
                &app,
                "POST",
                "/api/v1/users",
                &root,
                json!({"name": n, "role": r, "password": "long enough pw"}),
            );
            assert_eq!(resp.status, 201, "{n}");
        }
        assert_eq!(
            call(
                &app,
                "POST",
                "/api/v1/users",
                &root,
                json!({"name": "x", "role": "viewer", "password": "short"})
            )
            .status,
            400
        );
        assert_eq!(
            call(
                &app,
                "POST",
                "/api/v1/users",
                &root,
                json!({"name": "vera", "role": "viewer", "password": "long enough pw"})
            )
            .status,
            409
        );
        let s: Vec<String> = ["vera", "omer", "ada"]
            .iter()
            .map(|u| login(&app, u, "long enough pw").unwrap())
            .collect();
        let info = call(&app, "GET", "/api/v1/info", &s[0], Value::Null);
        assert_eq!(info.status, 200);
        let v: Value = serde_json::from_slice(&info.body).unwrap();
        assert_eq!(
            (
                v["operator"].as_str(),
                v["role"].as_str(),
                v["user"].as_bool()
            ),
            (Some("vera"), Some("viewer"), Some(true))
        );
        // (method, path, body, lowest role that may): read, change, manage.
        let cases: [(&str, &str, Value, usize); 6] = [
            ("GET", "/api/v1/devices", Value::Null, 0),
            ("GET", "/api/v1/rollouts", Value::Null, 0),
            ("POST", "/api/v1/enroll-tokens", json!({"name": "x"}), 1),
            ("POST", "/api/v1/configs", json!({}), 1),
            ("GET", "/api/v1/users", Value::Null, 2),
            (
                "POST",
                "/api/v1/tokens",
                json!({"name": "ci", "role": "viewer"}),
                2,
            ),
        ];
        for (m, path, body, lowest) in &cases {
            for (i, sess) in s.iter().enumerate() {
                let st = call(&app, m, path, sess, body.clone()).status;
                if i < *lowest {
                    assert_eq!(st, 403, "{m} {path} as role {i}");
                } else {
                    assert_ne!(st, 403, "{m} {path} as role {i}");
                    assert_ne!(st, 401, "{m} {path} as role {i}");
                }
            }
        }
        let denied = app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind == "access.denied")
                .count()
        });
        assert_eq!(denied, 6);
        // A viewer token is a viewer too.
        let made: Value = serde_json::from_slice(
            &call(
                &app,
                "POST",
                "/api/v1/tokens",
                &root,
                json!({"name": "ro", "role": "viewer"}),
            )
            .body,
        )
        .unwrap();
        let ro = made["token"].as_str().unwrap();
        assert_eq!(
            call(&app, "GET", "/api/v1/devices", ro, Value::Null).status,
            200
        );
        assert_eq!(
            call(&app, "POST", "/api/v1/devices/bulk", ro, json!({})).status,
            403
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn passwords_sessions_and_the_last_admin_are_guarded() {
        let (app, root, d) = app("guard");
        call(
            &app,
            "POST",
            "/api/v1/users",
            &root,
            json!({"name": "ada", "role": "admin", "password": "first password"}),
        );
        assert!(login(&app, "ada", "wrong password").is_none());
        assert!(login(&app, "nobody", "first password").is_none());
        let s = login(&app, "ada", "first password").unwrap();
        // Own password: the old one is needed; the change signs out.
        let ch = |old: &str, new: &str| {
            call(
                &app,
                "POST",
                "/api/v1/users/me/password",
                &s,
                json!({"old": old, "new": new}),
            )
            .status
        };
        assert_eq!(ch("nope", "second password"), 403);
        assert_eq!(ch("first password", "second password"), 204);
        assert_eq!(
            call(&app, "GET", "/api/v1/info", &s, Value::Null).status,
            401
        );
        let s = login(&app, "ada", "second password").unwrap();
        assert_eq!(
            call(&app, "DELETE", "/api/v1/users/ada", &s, Value::Null).status,
            409
        );
        // Tokens have no password.
        assert_eq!(
            call(
                &app,
                "POST",
                "/api/v1/users/me/password",
                &root,
                json!({"old": "a", "new": "bbbbbbbbbbbb"})
            )
            .status,
            409
        );
        // With the admin token gone, ada is the last admin.
        let tid = app.store.read(|d| d.tokens.keys().next().unwrap().clone());
        app.store
            .update(|tx| tx.remove::<crate::store::Token>(&tid))
            .unwrap();
        assert_eq!(
            call(
                &app,
                "PATCH",
                "/api/v1/users/ada",
                &s,
                json!({"role": "viewer"})
            )
            .status,
            409
        );
        call(
            &app,
            "POST",
            "/api/v1/users",
            &s,
            json!({"name": "bo", "role": "operator", "password": "bo password"}),
        );
        let bo = login(&app, "bo", "bo password").unwrap();
        // A role change signs the user out.
        assert_eq!(
            call(
                &app,
                "PATCH",
                "/api/v1/users/bo",
                &s,
                json!({"role": "viewer"})
            )
            .status,
            200
        );
        assert_eq!(
            call(&app, "GET", "/api/v1/info", &bo, Value::Null).status,
            401
        );
        assert_eq!(
            call(&app, "DELETE", "/api/v1/users/bo", &s, Value::Null).status,
            204
        );
        assert!(login(&app, "bo", "bo password").is_none());
        // Logging out ends the session.
        let mut out = Request {
            method: "DELETE".into(),
            path: "/api/v1/session".into(),
            ..Default::default()
        };
        out.headers
            .push(("cookie".into(), format!("{}={s}", crate::api::COOKIE)));
        assert_eq!(app.handle(&out).status, 204);
        assert_eq!(
            call(&app, "GET", "/api/v1/info", &s, Value::Null).status,
            401
        );
        // The password hash is never listed.
        let fresh = login(&app, "ada", "second password").unwrap();
        let list = call(&app, "GET", "/api/v1/users", &fresh, Value::Null);
        assert!(!String::from_utf8_lossy(&list.body).contains("pbkdf2"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn logins_are_rate_limited_per_address() {
        let (app, root, d) = app("limit");
        call(
            &app,
            "POST",
            "/api/v1/users",
            &root,
            json!({"name": "ada", "role": "admin", "password": "first password"}),
        );
        for _ in 0..LOGIN_TRIES {
            assert!(login(&app, "ada", "guess guess").is_none());
        }
        let r = call(
            &app,
            "POST",
            "/api/v1/session",
            "",
            json!({"user": "ada", "password": "first password"}),
        );
        assert_eq!(r.status, 429);
        let r = call(&app, "POST", "/api/v1/session", "", json!({"token": root}));
        assert_eq!(r.status, 429);
        let failed = app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind == "session.failed")
                .count()
        });
        assert_eq!(failed, LOGIN_TRIES as usize);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn one_address_cannot_lock_a_user_out() {
        let (app, root, d) = app("lockout");
        let pw = "the right password";
        call(
            &app,
            "POST",
            "/api/v1/users",
            &root,
            json!({"name": "ada", "role": "admin", "password": pw}),
        );
        // Someone at 10.9.0.66 guesses until that address is blocked.
        for _ in 0..LOGIN_TRIES {
            let r = try_login(&app, 66, json!({"user": "ada", "password": "guess guess"}));
            assert_eq!(r.status, 401);
        }
        let r = try_login(&app, 66, json!({"user": "ada", "password": pw}));
        assert_eq!(r.status, 429);
        // Ada, elsewhere, signs in.
        let r = try_login(&app, 7, json!({"user": "ada", "password": pw}));
        assert_eq!(r.status, 200);
        // Guesses spread over many addresses: the name is limited too,
        // at [`NAME_TRIES`] a minute.
        let mut n = LOGIN_TRIES;
        'outer: for from in 100..=255u8 {
            for _ in 0..LOGIN_TRIES {
                if n >= NAME_TRIES {
                    break 'outer;
                }
                let r = try_login(&app, from, json!({"user": "ada", "password": "guess"}));
                assert_eq!(r.status, 401);
                n += 1;
            }
        }
        let r = try_login(&app, 8, json!({"user": "ada", "password": pw}));
        assert_eq!(r.status, 429);
        // A minute later: open again.
        app.clock.store(
            crate::store::now() + 61,
            std::sync::atomic::Ordering::Relaxed,
        );
        let r = try_login(&app, 8, json!({"user": "ada", "password": pw}));
        assert_eq!(r.status, 200);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A session request from another address each time.
    fn try_login(app: &App, from: u8, body: Value) -> Response {
        app.handle(&Request {
            method: "POST".into(),
            path: "/api/v1/session".into(),
            body: body.to_string().into_bytes(),
            peer: Some(std::net::SocketAddr::from(([10, 9, 0, from], 4000))),
            ..Default::default()
        })
    }

    fn cookie(r: &Response) -> String {
        let c = &r.headers.iter().find(|(k, _)| k == "Set-Cookie").unwrap().1;
        c.split(';')
            .next()
            .unwrap()
            .split_once('=')
            .unwrap()
            .1
            .to_string()
    }

    #[test]
    fn two_factor_sign_in_is_set_up_used_limited_and_reset() {
        use crate::totp::{hotp, unbase32, STEP};
        let (app, root, d) = app("totp");
        app.clock
            .store(1_000_000, std::sync::atomic::Ordering::Relaxed);
        let pw = "first password";
        call(
            &app,
            "POST",
            "/api/v1/users",
            &root,
            json!({"name": "ada", "role": "admin", "password": pw}),
        );
        let s = login(&app, "ada", pw).unwrap();
        let other = login(&app, "ada", pw).unwrap();

        // Setup: the password, then a code from the app.
        let r = call(
            &app,
            "POST",
            "/api/v1/users/me/2fa",
            &s,
            json!({"password": "wrong one!!"}),
        );
        assert_eq!(r.status, 403);
        let r = call(
            &app,
            "POST",
            "/api/v1/users/me/2fa",
            &s,
            json!({"password": pw}),
        );
        assert_eq!(r.status, 200);
        let v: Value = serde_json::from_slice(&r.body).unwrap();
        let key = unbase32(v["secret"].as_str().unwrap()).unwrap();
        assert_eq!(key.len(), 20);
        assert!(v["uri"]
            .as_str()
            .unwrap()
            .starts_with("otpauth://totp/Edgeslot%20Fleet:ada?"));
        let code = |t: u64| format!("{:06}", hotp(&key, t / STEP, 6));
        let r = call(
            &app,
            "POST",
            "/api/v1/users/me/2fa/confirm",
            &s,
            json!({"code": "000000"}),
        );
        assert_eq!(r.status, 400);
        let r = call(
            &app,
            "POST",
            "/api/v1/users/me/2fa/confirm",
            &s,
            json!({"code": code(1_000_000)}),
        );
        assert_eq!(r.status, 200);
        let rec: Vec<String> = serde_json::from_slice::<Value>(&r.body).unwrap()["recovery_codes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap().to_string())
            .collect();
        assert_eq!(rec.len(), RECOVERY_CODES);
        // This session stays; the other one was opened without the factor.
        assert_eq!(
            call(&app, "GET", "/api/v1/info", &s, Value::Null).status,
            200
        );
        assert_eq!(
            call(&app, "GET", "/api/v1/info", &other, Value::Null).status,
            401
        );
        let stored = app.store.read(|d| d.users["ada"].clone());
        assert!(stored.totp.is_some() && stored.recovery.iter().all(|r| r.len() == 64));
        assert!(!stored.recovery.contains(&rec[0]), "only digests are kept");

        // Sign-in: the password alone is not enough; a used code is refused.
        let r = try_login(&app, 1, json!({"user": "ada", "password": pw}));
        assert_eq!(r.status, 403);
        assert!(String::from_utf8_lossy(&r.body).contains("totp_required"));
        let r = try_login(
            &app,
            1,
            json!({"user": "ada", "password": pw, "code": code(1_000_000)}),
        );
        assert_eq!(r.status, 401, "the confirming code was used");
        app.clock
            .store(1_000_030, std::sync::atomic::Ordering::Relaxed);
        let r = try_login(
            &app,
            1,
            json!({"user": "ada", "password": pw, "code": code(1_000_030)}),
        );
        assert_eq!(r.status, 200);
        let s = cookie(&r);
        let r = try_login(
            &app,
            2,
            json!({"user": "ada", "password": pw, "code": code(1_000_030)}),
        );
        assert_eq!(r.status, 401, "replay");
        // A recovery code works once, written any way.
        let messy = rec[0].to_uppercase().replace('-', " ");
        let r = try_login(
            &app,
            3,
            json!({"user": "ada", "password": pw, "code": messy}),
        );
        assert_eq!(r.status, 200);
        let r = try_login(
            &app,
            3,
            json!({"user": "ada", "password": pw, "code": rec[0]}),
        );
        assert_eq!(r.status, 401);
        let (_, info) = {
            let r = call(&app, "GET", "/api/v1/info", &s, Value::Null);
            (r.status, serde_json::from_slice::<Value>(&r.body).unwrap())
        };
        assert_eq!(info["totp"], true);
        assert_eq!(info["recovery_left"], RECOVERY_CODES - 1);

        // Guessing codes from many addresses: the account is limited too.
        for i in 0..LOGIN_TRIES as u8 {
            let r = try_login(
                &app,
                10 + i,
                json!({"user": "ada", "password": pw, "code": "123456"}),
            );
            assert_ne!(r.status, 200);
        }
        let r = try_login(
            &app,
            99,
            json!({"user": "ada", "password": pw, "code": code(1_000_060)}),
        );
        assert_eq!(r.status, 429);
        app.clock
            .store(1_000_200, std::sync::atomic::Ordering::Relaxed);

        // --require-2fa: a user without it sees only its account.
        call(
            &app,
            "POST",
            "/api/v1/users",
            &root,
            json!({"name": "bob", "role": "operator", "password": pw}),
        );
        app.require_2fa
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let b = login(&app, "bob", pw).unwrap();
        let r = call(&app, "GET", "/api/v1/devices", &b, Value::Null);
        assert_eq!(r.status, 403);
        assert!(String::from_utf8_lossy(&r.body).contains("2fa_required"));
        assert_eq!(
            call(&app, "GET", "/api/v1/info", &b, Value::Null).status,
            200
        );
        assert_eq!(
            call(
                &app,
                "POST",
                "/api/v1/users/me/2fa",
                &b,
                json!({"password": pw})
            )
            .status,
            200
        );
        // Tokens and users with it are not held back.
        assert_eq!(
            call(&app, "GET", "/api/v1/devices", &root, Value::Null).status,
            200
        );
        assert_eq!(
            call(&app, "GET", "/api/v1/devices", &s, Value::Null).status,
            200
        );
        let r = call(
            &app,
            "POST",
            "/api/v1/users/me/2fa/disable",
            &s,
            json!({"password": pw, "code": rec[1]}),
        );
        assert_eq!(r.status, 409, "required by the server");
        app.require_2fa
            .store(false, std::sync::atomic::Ordering::Relaxed);

        // An admin resets it (a lost phone): the password is enough again.
        assert_eq!(
            call(&app, "DELETE", "/api/v1/users/ada/2fa", &root, Value::Null).status,
            204
        );
        assert_eq!(
            call(&app, "GET", "/api/v1/info", &s, Value::Null).status,
            401,
            "signed out"
        );
        assert!(login(&app, "ada", pw).is_some());
        let users = call(&app, "GET", "/api/v1/users", &root, Value::Null);
        assert!(String::from_utf8_lossy(&users.body).contains(r#""totp":false"#));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn sessions_are_listed_closed_one_by_one_or_everywhere() {
        let (app, root, d) = app("sessions");
        for (n, r) in [("ada", "admin"), ("bo", "operator")] {
            call(
                &app,
                "POST",
                "/api/v1/users",
                &root,
                json!({"name": n, "role": r, "password": format!("{n} password!")}),
            );
        }
        let ada = login(&app, "ada", "ada password!").unwrap();
        let bo1 = login(&app, "bo", "bo password!").unwrap();
        app.clock
            .store(app.now() + 60, std::sync::atomic::Ordering::Relaxed);
        let bo2 = login(&app, "bo", "bo password!").unwrap();
        let json = |r: Response| serde_json::from_slice::<Value>(&r.body).unwrap();
        let info = |s: &str| call(&app, "GET", "/api/v1/info", s, Value::Null).status;
        // Own list: newest first, this one marked, where and how.
        let mine = json(call(
            &app,
            "GET",
            "/api/v1/users/me/sessions",
            &bo2,
            Value::Null,
        ));
        let list = mine["sessions"].as_array().unwrap();
        assert_eq!(list.len(), 2, "{mine}");
        assert_eq!(list[0]["current"], true);
        assert_eq!(list[1]["current"], false);
        assert_eq!(list[0]["addr"], "10.1.2.3");
        assert_eq!(list[0]["via"], "password");
        assert_eq!(list[0]["id"].as_str().unwrap().len(), 16);
        // The admin sees counts and anybody's list; others may not.
        let users = json(call(&app, "GET", "/api/v1/users", &ada, Value::Null));
        let bo = users["users"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["name"] == "bo")
            .unwrap()
            .clone();
        assert_eq!(bo["sessions"], 2);
        assert_eq!(
            call(&app, "GET", "/api/v1/users/ada/sessions", &bo1, Value::Null).status,
            403
        );
        let theirs = json(call(
            &app,
            "GET",
            "/api/v1/users/bo/sessions",
            &ada,
            Value::Null,
        ));
        assert!(theirs["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["current"] == false));
        // Close one: that cookie is refused at once, the other stays.
        let old = list[1]["id"].as_str().unwrap().to_string();
        let r = call(
            &app,
            "DELETE",
            &format!("/api/v1/users/bo/sessions/{old}"),
            &ada,
            Value::Null,
        );
        assert_eq!((r.status, json(r)["closed"].clone()), (200, json!(1)));
        assert_eq!((info(&bo1), info(&bo2)), (401, 200));
        assert_eq!(
            call(
                &app,
                "DELETE",
                &format!("/api/v1/users/bo/sessions/{old}"),
                &ada,
                Value::Null
            )
            .status,
            404
        );
        // Signing out everywhere else keeps this one.
        let bo3 = login(&app, "bo", "bo password!").unwrap();
        let r = call(
            &app,
            "DELETE",
            "/api/v1/users/me/sessions",
            &bo3,
            Value::Null,
        );
        assert_eq!(json(r)["closed"], 1);
        assert_eq!((info(&bo2), info(&bo3)), (401, 200));
        // An admin's "everywhere" leaves none.
        let r = call(
            &app,
            "DELETE",
            "/api/v1/users/bo/sessions",
            &ada,
            Value::Null,
        );
        assert_eq!(json(r)["closed"], 1);
        assert_eq!(info(&bo3), 401);
        // A token has no sessions.
        assert_eq!(
            call(&app, "GET", "/api/v1/users/me/sessions", &root, Value::Null).status,
            409
        );
        // A role change or removal takes effect at once: sessions closed.
        let bo4 = login(&app, "bo", "bo password!").unwrap();
        call(
            &app,
            "PATCH",
            "/api/v1/users/bo",
            &ada,
            json!({"role": "viewer"}),
        );
        assert_eq!(info(&bo4), 401);
        let bo5 = login(&app, "bo", "bo password!").unwrap();
        assert_eq!(
            json(call(&app, "GET", "/api/v1/info", &bo5, Value::Null))["role"],
            "viewer"
        );
        call(&app, "DELETE", "/api/v1/users/bo", &ada, Value::Null);
        assert_eq!(info(&bo5), 401);
        // A session ends with its time.
        app.clock.store(
            app.now() + crate::api::SESSION_SECS,
            std::sync::atomic::Ordering::Relaxed,
        );
        assert_eq!(info(&ada), 401);
        let closes = app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind == "session.close")
                .count()
        });
        assert_eq!(closes, 3);
        let _ = std::fs::remove_dir_all(&d);
    }
}
