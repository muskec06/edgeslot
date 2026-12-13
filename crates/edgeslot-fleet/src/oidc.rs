//! Panel sign-in through the organisation's identity provider (OpenID
//! Connect, faz-30/04a, D-202): the authorization code flow with PKCE
//! (S256), `state` and `nonce`; the ID token's RS256 signature checked
//! against the provider's JWKS ([`crate::rsa`]), and `iss`, `aud`, `exp`,
//! `iat`, `nonce`. A claim of the token (e.g. `groups`) maps to a role and
//! a scope; no mapping, no sign-in. The user is kept as a local record
//! marked `sso` that cannot sign in with a password; a local user of the
//! same name is never taken over.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Deserialize;
use serde_json::Value;

use crate::api::App;
use crate::http::{Request, Response};
use crate::store;
use crate::users::{Role, User};

/// A sign-in must come back within this long.
pub const PENDING_SECS: u64 = 600;
/// Most sign-ins waiting at once (older ones are dropped).
pub const PENDING_MAX: usize = 1000;
/// Clock difference allowed with the provider.
pub const SKEW: u64 = 60;
/// The discovery document and the keys are fetched again after this long;
/// an unknown key id fetches the keys at most this often.
pub const META_SECS: u64 = 3600;
pub const KEYS_RETRY_SECS: u64 = 60;
/// Largest document read from the provider.
const MAX_BODY: usize = 1 << 20;

/// What a claim value gives (first match wins).
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Rule {
    pub value: String,
    pub role: Role,
    #[serde(default)]
    pub scope: crate::scope::Scope,
}

/// `--oidc-map FILE`: `{"claim": "groups", "rules": [{"value", "role",
/// "scope"?}], "name_claim"?: "preferred_username"}`.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Mapping {
    pub claim: String,
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub name_claim: Option<String>,
}

impl Mapping {
    pub fn parse(text: &str) -> Result<Mapping, String> {
        let m: Mapping = serde_json::from_str(text).map_err(|e| format!("oidc map: {e}"))?;
        if m.claim.is_empty() || m.rules.is_empty() {
            return Err("oidc map: a claim and at least one rule".into());
        }
        for r in &m.rules {
            if r.role == Role::Admin && !r.scope.is_empty() {
                return Err(format!("oidc map: {}: an admin is never scoped", r.value));
            }
        }
        Ok(m)
    }

    /// The rule the claims match: the claim a string, or a list of them.
    pub fn pick(&self, claims: &Value) -> Option<&Rule> {
        let c = &claims[&self.claim];
        let has = |v: &str| match c {
            Value::String(s) => s == v,
            Value::Array(a) => a.iter().any(|x| x.as_str() == Some(v)),
            _ => false,
        };
        self.rules.iter().find(|r| has(&r.value))
    }
}

/// From the provider's discovery document.
#[derive(Debug, Clone, Deserialize)]
pub struct Meta {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub jwks_uri: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Jwk {
    kty: String,
    #[serde(default)]
    kid: Option<String>,
    #[serde(default, rename = "use")]
    use_: Option<String>,
    #[serde(default)]
    n: Option<String>,
    #[serde(default)]
    e: Option<String>,
}

/// A sign-in under way.
struct Pending {
    nonce: String,
    verifier: String,
    since: u64,
}

pub struct Oidc {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    /// The provider's name on the sign-in button (`--oidc-label`; the
    /// issuer's host when not given).
    pub label: String,
    /// Where the provider sends the browser back.
    pub redirect: String,
    pub map: Mapping,
    /// How long a single sign-on session lasts (`--oidc-session-hours`,
    /// faz-31/03; default 12 h like a password one).
    pub session_secs: u64,
    meta: Mutex<Option<(Meta, u64)>>,
    keys: Mutex<(Vec<Jwk>, u64)>,
    pending: Mutex<HashMap<String, Pending>>,
}

impl Oidc {
    pub fn new(
        issuer: &str,
        client_id: &str,
        client_secret: &str,
        public_url: &str,
        map: Mapping,
    ) -> Oidc {
        Oidc {
            issuer: issuer.trim_end_matches('/').to_string(),
            client_id: client_id.to_string(),
            client_secret: client_secret.to_string(),
            session_secs: crate::api::SESSION_SECS,
            label: edgeslot_tool::http::Url::parse(issuer)
                .map(|u| u.host)
                .unwrap_or_else(|_| "single sign-on".into()),
            redirect: format!("{}/api/v1/oidc/callback", public_url.trim_end_matches('/')),
            map,
            meta: Mutex::new(None),
            keys: Mutex::new((Vec::new(), 0)),
            pending: Mutex::new(HashMap::new()),
        }
    }

    /// The issuer URL, checked: https, or http to this machine (tests and
    /// a provider on the same host).
    pub fn check_issuer(url: &str) -> Result<(), String> {
        let u = edgeslot_tool::http::Url::parse(url).map_err(|e| format!("--oidc-issuer: {e}"))?;
        if !u.https && !matches!(u.host.as_str(), "127.0.0.1" | "localhost" | "[::1]" | "::1") {
            return Err("--oidc-issuer: an https:// URL (http only to this machine)".into());
        }
        Ok(())
    }

    fn meta(&self, now: u64) -> Result<Meta, String> {
        let mut g = self.meta.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((m, at)) = g.as_ref() {
            if now < at + META_SECS {
                return Ok(m.clone());
            }
        }
        let v = get_json(&format!("{}/.well-known/openid-configuration", self.issuer))?;
        let m: Meta = serde_json::from_value(v).map_err(|e| format!("discovery: {e}"))?;
        if m.issuer.trim_end_matches('/') != self.issuer {
            return Err(format!(
                "discovery: issuer {} is not {}",
                m.issuer, self.issuer
            ));
        }
        *g = Some((m.clone(), now));
        Ok(m)
    }

    /// The RSA key (`n`, `e`) of `kid` (any signing RSA key without one).
    fn key(&self, meta: &Meta, kid: Option<&str>, now: u64) -> Result<(Vec<u8>, Vec<u8>), String> {
        let find = |keys: &[Jwk]| {
            keys.iter()
                .filter(|k| k.kty == "RSA" && k.use_.as_deref().unwrap_or("sig") == "sig")
                .find(|k| kid.is_none() || k.kid.as_deref() == kid)
                .and_then(|k| Some((b64url(k.n.as_deref()?)?, b64url(k.e.as_deref()?)?)))
        };
        let mut g = self.keys.lock().unwrap_or_else(|p| p.into_inner());
        let fresh = now < g.1 + META_SECS;
        if fresh {
            if let Some(k) = find(&g.0) {
                return Ok(k);
            }
        }
        if fresh && now < g.1 + KEYS_RETRY_SECS {
            return Err("no such signing key".into());
        }
        let v = get_json(&meta.jwks_uri)?;
        let keys: Vec<Jwk> =
            serde_json::from_value(v["keys"].clone()).map_err(|e| format!("jwks: {e}"))?;
        *g = (keys, now);
        find(&g.0).ok_or_else(|| "no such signing key".to_string())
    }

    /// Checks an ID token and returns its claims.
    pub fn check_token(
        &self,
        meta: &Meta,
        token: &str,
        nonce: &str,
        now: u64,
    ) -> Result<Value, String> {
        let mut parts = token.split('.');
        let (Some(h), Some(p), Some(s), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err("not a signed token".into());
        };
        let header: Value = b64url(h)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .ok_or("bad token header")?;
        if header["alg"] != "RS256" {
            return Err(format!("token algorithm {} (RS256 only)", header["alg"]));
        }
        let (n, e) = self.key(meta, header["kid"].as_str(), now)?;
        let sig = b64url(s).ok_or("bad signature encoding")?;
        crate::rsa::verify(&n, &e, format!("{h}.{p}").as_bytes(), &sig)?;
        let c: Value = b64url(p)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .ok_or("bad token claims")?;
        if c["iss"].as_str().map(|i| i.trim_end_matches('/')) != Some(self.issuer.as_str()) {
            return Err("token from another issuer".into());
        }
        let aud_ok = match &c["aud"] {
            Value::String(a) => *a == self.client_id,
            Value::Array(a) => {
                a.iter().any(|x| x.as_str() == Some(&self.client_id))
                    && (a.len() == 1 || c["azp"].as_str() == Some(&self.client_id))
            }
            _ => false,
        };
        if !aud_ok {
            return Err("token for another client".into());
        }
        let exp = c["exp"].as_u64().ok_or("token without exp")?;
        if now >= exp + SKEW {
            return Err("token expired".into());
        }
        if c["iat"].as_u64().is_some_and(|t| t > now + SKEW) {
            return Err("token issued in the future".into());
        }
        if c["nonce"].as_str() != Some(nonce) {
            return Err("token nonce does not match".into());
        }
        if !c["sub"].as_str().is_some_and(|s| !s.is_empty()) {
            return Err("token without sub".into());
        }
        Ok(c)
    }
}

impl App {
    /// `GET /api/v1/oidc/start`: to the provider's sign-in page.
    pub(crate) fn oidc_start(&self) -> Response {
        let Some(o) = &self.oidc else {
            return Response::error(404, "no_sso", "single sign-on is not set up");
        };
        let now = self.now();
        let meta = match o.meta(now) {
            Ok(m) => m,
            Err(e) => {
                return page(
                    502,
                    &format!("The identity provider cannot be reached: {e}"),
                )
            }
        };
        let state = store::hex(&store::random(16));
        let nonce = store::hex(&store::random(16));
        let verifier = b64url_encode(&store::random(32));
        let challenge = b64url_encode(&edgeslotd::sha256::digest(verifier.as_bytes()));
        {
            let mut p = o.pending.lock().unwrap_or_else(|p| p.into_inner());
            p.retain(|_, x| now < x.since + PENDING_SECS);
            if p.len() >= PENDING_MAX {
                if let Some(old) = p
                    .iter()
                    .min_by_key(|(_, x)| x.since)
                    .map(|(k, _)| k.clone())
                {
                    p.remove(&old);
                }
            }
            p.insert(
                state.clone(),
                Pending {
                    nonce: nonce.clone(),
                    verifier,
                    since: now,
                },
            );
        }
        let q = [
            ("response_type", "code"),
            ("client_id", o.client_id.as_str()),
            ("redirect_uri", o.redirect.as_str()),
            ("scope", "openid profile email"),
            ("state", state.as_str()),
            ("nonce", nonce.as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
        ];
        let sep = if meta.authorization_endpoint.contains('?') {
            '&'
        } else {
            '?'
        };
        Response::new(302, "text/plain", "").with_header(
            "Location",
            &format!("{}{sep}{}", meta.authorization_endpoint, form(&q)),
        )
    }

    /// `GET /api/v1/oidc/callback?code=&state=`: the provider sends the
    /// browser back; the code becomes an ID token, the token a session.
    pub(crate) fn oidc_callback(&self, req: &Request) -> Response {
        let Some(o) = &self.oidc else {
            return Response::error(404, "no_sso", "single sign-on is not set up");
        };
        let now = self.now();
        if let Some(e) = req.query("error") {
            return page(
                401,
                &format!("The identity provider refused the sign-in: {e}"),
            );
        }
        let (Some(code), Some(state)) = (req.query("code"), req.query("state")) else {
            return page(400, "The sign-in came back without a code.");
        };
        let pending = o
            .pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(state);
        let Some(p) = pending.filter(|p| now < p.since + PENDING_SECS) else {
            return page(
                400,
                "This sign-in has expired or was already used: start again.",
            );
        };
        // The log keeps the technical reason; the page says it plainly.
        let refuse = |why: String, shown: &str| {
            self.store.update(|tx| {
                tx.event(
                    "session.failed",
                    "",
                    "",
                    format!("sso sign-in failed: {why}"),
                )
            });
            page(401, shown)
        };
        let fail = |why: String| {
            let shown = format!("The sign-in could not be completed: {why}");
            refuse(why, &shown)
        };
        let meta = match o.meta(now) {
            Ok(m) => m,
            Err(e) => return fail(e),
        };
        let body = form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", o.redirect.as_str()),
            ("client_id", o.client_id.as_str()),
            ("client_secret", o.client_secret.as_str()),
            ("code_verifier", p.verifier.as_str()),
        ]);
        let tok = match post_form(&meta.token_endpoint, &body) {
            Ok(v) => v,
            Err(e) => return fail(e),
        };
        let Some(id_token) = tok["id_token"].as_str() else {
            return fail("no id_token from the token endpoint".into());
        };
        let claims = match o.check_token(&meta, id_token, &p.nonce, now) {
            Ok(c) => c,
            Err(e) => return fail(e),
        };
        let sub = claims["sub"].as_str().unwrap_or("");
        let Some(rule) = o.map.pick(&claims).cloned() else {
            let who = user_name(&claims, o.map.name_claim.as_deref()).unwrap_or(sub.to_string());
            return refuse(
                format!("{sub} has no {} the map gives a role", o.map.claim),
                &format!(
                    "Your account ({who}) is not in a group that has access to this panel. \
                     Ask an administrator to add you to one."
                ),
            );
        };
        let name = user_name(&claims, o.map.name_claim.as_deref());
        let Some(name) = name else {
            return fail("no usable user name in the token".into());
        };
        let sso = format!("{}|{sub}", o.issuer);
        let r = self.store.update(|tx| {
            let mut u = match tx.data.users.get(&name).cloned() {
                Some(u) if u.sso != sso => {
                    return Err(format!("the name {name} belongs to another account"))
                }
                Some(u) => u,
                None => {
                    let mut u = User::new(&name, rule.role, "", now);
                    u.password = String::new();
                    u.sso = sso.clone();
                    u.scope = rule.scope.clone();
                    tx.event(
                        "user.create",
                        "",
                        &name,
                        format!(
                            "user {name} ({}{}) by single sign-on",
                            rule.role.as_str(),
                            if rule.scope.is_empty() {
                                String::new()
                            } else {
                                format!(" {}", crate::scope::text(&rule.scope))
                            }
                        ),
                    );
                    u
                }
            };
            if u.role != rule.role || u.scope != rule.scope {
                tx.event(
                    "user.update",
                    "",
                    &name,
                    format!(
                        "user {name}: {} {} from single sign-on",
                        rule.role.as_str(),
                        crate::scope::text(&rule.scope)
                    ),
                );
            }
            u.role = rule.role;
            u.scope = rule.scope.clone();
            u.last_login = now;
            tx.put(u).map_err(|e| e.to_string())?;
            tx.event(
                "session.login",
                "",
                &name,
                format!("single sign-on ({})", o.issuer),
            );
            Ok(())
        });
        if let Err(e) = r {
            return fail(e);
        }
        let secret = self.sessions.open(
            &name,
            now,
            crate::users::Origin::of(req, "sso", o.session_secs),
        );
        // The cookie is SameSite=Strict: a page of our own moves on, so the
        // next request is not the provider's redirect.
        card(
            200,
            "Signed in",
            &format!("Welcome, {}. Opening the panel…", esc(&name)),
            "<a class=\"btn primary\" href=\"/\">Continue</a>",
            "<meta http-equiv=\"refresh\" content=\"0;url=/\">",
        )
        .with_header(
            "Set-Cookie",
            &crate::api::session_cookie(req, &secret, o.session_secs),
        )
    }
}

/// A local user name from the token: `name_claim`, else
/// `preferred_username`, else the part of `email` before the @: lower case,
/// other characters as `-`, at most 32.
fn user_name(c: &Value, name_claim: Option<&str>) -> Option<String> {
    let raw = name_claim
        .and_then(|k| c[k].as_str())
        .or_else(|| c["preferred_username"].as_str())
        .or_else(|| c["email"].as_str())?;
    let raw = raw.split('@').next().unwrap_or(raw);
    let n: String = raw
        .to_ascii_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '-'
            }
        })
        .take(32)
        .collect();
    crate::users::valid_name(&n).then_some(n)
}

/// A page in the panel's sign-in card (its stylesheet, no script): an
/// error with a way back, or the step after a sign-in.
fn page(status: u16, msg: &str) -> Response {
    card(
        status,
        "Sign-in failed",
        &esc(msg),
        "<a class=\"btn primary\" href=\"/\">Back to sign-in</a>",
        "",
    )
}

fn card(status: u16, title: &str, body: &str, foot: &str, head: &str) -> Response {
    let logo = LOGO;
    Response::new(
        status,
        "text/html; charset=utf-8",
        format!(
            "<!DOCTYPE html>\n<html lang=\"en\" data-theme=\"dark\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">{head}\
             <title>{title} · Edgeslot Fleet</title><link rel=\"icon\" href=\"/favicon.svg\" type=\"image/svg+xml\">\
             <link rel=\"stylesheet\" href=\"/app.css\"></head><body><div id=\"app\"><div class=\"login\">\
             <div class=\"card login-card\"><div class=\"brand\">{logo}\
             <div><div class=\"brand-name\">Edgeslot Fleet</div><div class=\"brand-sub\">Device management</div></div></div>\
             <h1>{title}</h1><p id=\"sso-msg\">{body}</p>{foot}</div></div></div></body></html>\n"
        ),
    )
    .with_header("Content-Security-Policy", crate::web::CSP)
}

/// The panel's mark (web/app.js `LOGO`).
const LOGO: &str = r##"<svg class="brand-logo" viewBox="0 0 32 32" aria-hidden="true"><rect width="32" height="32" rx="8" fill="#1b64be"/><path d="M9 10h14M9 16h9M9 22h14" stroke="#fff" stroke-width="3" stroke-linecap="round"/><circle cx="23" cy="16" r="2.6" fill="#6ee7a8"/></svg>"##;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn get_json(url: &str) -> Result<Value, String> {
    fetch("GET", url, None)
}

fn post_form(url: &str, body: &str) -> Result<Value, String> {
    fetch("POST", url, Some(body))
}

fn fetch(method: &str, url: &str, body: Option<&str>) -> Result<Value, String> {
    let u = edgeslot_tool::http::Url::parse(url)?;
    let mut headers = vec![("Accept".to_string(), "application/json".to_string())];
    if body.is_some() {
        headers.push((
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        ));
    }
    let mut out = Vec::new();
    let r = edgeslot_tool::http::request(method, &u, &headers, body.map(str::as_bytes), &mut out)
        .map_err(|e| format!("{url}: {e}"))?;
    if !(200..300).contains(&r.status) {
        return Err(format!("{url}: HTTP {}", r.status));
    }
    if out.len() > MAX_BODY {
        return Err(format!("{url}: answer too large"));
    }
    serde_json::from_slice(&out).map_err(|e| format!("{url}: {e}"))
}

/// `k=v&...`, percent-encoded.
pub fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", pct(k), pct(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn pct(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding.
pub fn b64url_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..=c.len() {
            out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// Base64url, padding optional; `None` if malformed.
pub fn b64url(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for ch in s.bytes() {
        let v = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    (bits < 6).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rsa::test_key;
    use serde_json::json;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

    /// code → (PKCE challenge, claims to sign, spoil the signature)
    type Codes = Arc<Mutex<HashMap<String, (String, Value, bool)>>>;

    /// A fake provider: discovery, keys, and a token endpoint that hands
    /// out the ID token prepared for a code once its PKCE verifier matches.
    struct Idp {
        base: String,
        codes: Codes,
    }

    fn sign(claims: &Value, kid: &str) -> String {
        let h = b64url_encode(
            json!({"alg": "RS256", "kid": kid, "typ": "JWT"})
                .to_string()
                .as_bytes(),
        );
        let p = b64url_encode(claims.to_string().as_bytes());
        let s = crate::rsa::sign(
            &test_key::unhex(test_key::N),
            &test_key::unhex(test_key::D),
            format!("{h}.{p}").as_bytes(),
        );
        format!("{h}.{p}.{}", b64url_encode(&s))
    }

    fn idp() -> Idp {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let codes: Codes = Default::default();
        let (c2, b2) = (codes.clone(), base.clone());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let mut len = 0;
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
                let (status, out) = match path.as_str() {
                    "/.well-known/openid-configuration" => (
                        200,
                        json!({
                        "issuer": b2, "authorization_endpoint": format!("{b2}/authorize"),
                        "token_endpoint": format!("{b2}/token"), "jwks_uri": format!("{b2}/jwks")}),
                    ),
                    "/jwks" => (
                        200,
                        json!({"keys": [{"kty": "RSA", "kid": "k1", "use": "sig",
                        "n": b64url_encode(&test_key::unhex(test_key::N)), "e": "AQAB"}]}),
                    ),
                    "/token" => {
                        let f: HashMap<String, String> = String::from_utf8(body)
                            .unwrap()
                            .split('&')
                            .filter_map(|kv| kv.split_once('='))
                            .map(|(k, v)| {
                                (
                                    k.to_string(),
                                    crate::http::parse_query(&format!("x={v}"))[0].1.clone(),
                                )
                            })
                            .collect();
                        let entry = c2.lock().unwrap().remove(&f["code"]);
                        match entry {
                            Some((challenge, claims, tamper))
                                if b64url_encode(&edgeslotd::sha256::digest(
                                    f["code_verifier"].as_bytes(),
                                )) == challenge
                                    && f["client_id"] == "fleet"
                                    && f["client_secret"] == "s3cret" =>
                            {
                                let mut t = sign(&claims, "k1");
                                if tamper {
                                    t = t.replacen('.', ".eyJ", 1);
                                }
                                (200, json!({"id_token": t, "token_type": "Bearer"}))
                            }
                            _ => (400, json!({"error": "invalid_grant"})),
                        }
                    }
                    _ => (404, json!({})),
                };
                let b = out.to_string();
                let mut s = s;
                let _ = write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
            }
        });
        Idp { base, codes }
    }

    fn get(app: &App, path: &str, cookie: Option<&str>) -> Response {
        let (p, q) = path.split_once('?').unwrap_or((path, ""));
        let mut headers = Vec::new();
        if let Some(c) = cookie {
            headers.push(("cookie".to_string(), format!("{}={c}", crate::api::COOKIE)));
        }
        app.handle(&Request {
            method: "GET".into(),
            path: p.into(),
            query: crate::http::parse_query(q),
            headers,
            ..Default::default()
        })
    }

    #[test]
    fn single_sign_on_maps_claims_to_a_role_and_refuses_bad_tokens() {
        let dir = std::env::temp_dir().join(format!("es-fleet-oidc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let idp = idp();
        let mut app = App::new(crate::store::Store::open(&dir).unwrap());
        let map = Mapping::parse(
            r#"{"claim": "groups", "rules": [
            {"value": "fleet-admins", "role": "admin"},
            {"value": "izmir-ops", "role": "operator", "scope": {"site": "izmir"}}]}"#,
        )
        .unwrap();
        app.oidc = Some(Oidc::new(
            &idp.base,
            "fleet",
            "s3cret",
            "https://fleet.example",
            map,
        ));
        // `--oidc-session-hours 2` (faz-31/03).
        app.oidc.as_mut().unwrap().session_secs = 2 * 3600;
        let v: Value = serde_json::from_slice(&get(&app, "/api/v1/sso", None).body).unwrap();
        assert_eq!(v["enabled"], true);
        // A local user that SSO must not take over.
        app.store
            .update(|tx| tx.put(User::new("ada", Role::Admin, "long enough pass", 0)))
            .unwrap();
        let now = app.now();
        let claims = |name: &str, groups: Value| {
            json!({"iss": idp.base, "aud": "fleet", "sub": format!("sub-{name}"), "exp": now + 300,
                   "iat": now, "preferred_username": name, "groups": groups})
        };
        // One sign-in: start, the provider's code, the callback.
        let sign_in = |c: Value, tamper: bool, nonce_ok: bool| -> Response {
            let r = get(&app, "/api/v1/oidc/start", None);
            assert_eq!(r.status, 302);
            let loc = r
                .headers
                .iter()
                .find(|(k, _)| k == "Location")
                .unwrap()
                .1
                .clone();
            assert!(
                loc.starts_with(&format!("{}/authorize?", idp.base)),
                "{loc}"
            );
            let q = crate::http::parse_query(loc.split_once('?').unwrap().1);
            let qv = |k: &str| q.iter().find(|(x, _)| x == k).unwrap().1.clone();
            assert_eq!(qv("code_challenge_method"), "S256");
            assert_eq!(
                qv("redirect_uri"),
                "https://fleet.example/api/v1/oidc/callback"
            );
            let mut c = c;
            c["nonce"] = json!(if nonce_ok {
                qv("nonce")
            } else {
                "other".into()
            });
            let code = store::hex(&store::random(8));
            idp.codes
                .lock()
                .unwrap()
                .insert(code.clone(), (qv("code_challenge"), c, tamper));
            get(
                &app,
                &format!("/api/v1/oidc/callback?code={code}&state={}", qv("state")),
                None,
            )
        };
        let cookie = |r: &Response| {
            r.headers
                .iter()
                .find(|(k, _)| k == "Set-Cookie")
                .map(|(_, v)| {
                    v.split(';')
                        .next()
                        .unwrap()
                        .split_once('=')
                        .unwrap()
                        .1
                        .to_string()
                })
        };

        // An izmir operator: signed in, scoped.
        let r = sign_in(
            claims("Iris.Op", json!(["staff", "izmir-ops"])),
            false,
            true,
        );
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        let c = cookie(&r).unwrap();
        let set = r
            .headers
            .iter()
            .find(|(k, _)| k == "Set-Cookie")
            .unwrap()
            .1
            .clone();
        assert!(set.contains("Max-Age=7200"), "{set}");
        let info: Value =
            serde_json::from_slice(&get(&app, "/api/v1/info", Some(&c)).body).unwrap();
        assert_eq!(
            (info["operator"].as_str(), info["role"].as_str()),
            (Some("iris-op"), Some("operator"))
        );
        assert_eq!(info["scope"], json!({"site": "izmir"}));
        // The record cannot sign in with a password.
        let u = app.store.read(|d| d.users["iris-op"].clone());
        assert!(u.sso.ends_with("|sub-Iris.Op") && u.password.is_empty());
        assert!(!crate::users::verify_password("", &u.password));
        // Moved to the admins' group: the role follows at the next sign-in.
        let r = sign_in(claims("Iris.Op", json!("fleet-admins")), false, true);
        assert_eq!(r.status, 200);
        assert_eq!(app.store.read(|d| d.users["iris-op"].role), Role::Admin);

        // Refusals: no mapped group, a forged signature, another nonce,
        // another audience, an expired token, a local user's name.
        assert_eq!(
            sign_in(claims("bob", json!(["staff"])), false, true).status,
            401
        );
        assert_eq!(
            sign_in(claims("bob", json!("izmir-ops")), true, true).status,
            401
        );
        assert_eq!(
            sign_in(claims("bob", json!("izmir-ops")), false, false).status,
            401
        );
        let mut c2 = claims("bob", json!("izmir-ops"));
        c2["aud"] = json!("other-app");
        assert_eq!(sign_in(c2, false, true).status, 401);
        let mut c3 = claims("bob", json!("izmir-ops"));
        c3["exp"] = json!(now - 120);
        assert_eq!(sign_in(c3, false, true).status, 401);
        let mut c4 = claims("ada", json!("fleet-admins"));
        c4["sub"] = json!("somebody-else");
        let r = sign_in(c4, false, true);
        assert_eq!(r.status, 401);
        assert!(String::from_utf8_lossy(&r.body).contains("another account"));
        assert!(!app.store.read(|d| d.users.contains_key("bob")));
        // A state used once, or never given.
        assert_eq!(
            get(&app, "/api/v1/oidc/callback?code=x&state=nope", None).status,
            400
        );
        let failed = app.store.all_events(|e| e.kind == "session.failed").len();
        assert_eq!(failed, 6);
        let why: Vec<String> = app
            .store
            .all_events(|e| e.kind == "session.failed")
            .into_iter()
            .map(|e| e.message)
            .collect();
        // The session lists as single sign-on and ends after 2 h, not 12.
        let list = app.sessions.of_user("iris-op", now);
        assert!(list
            .iter()
            .all(|x| x.via == "sso" && x.expires == x.opened + 7200));
        let at = |t: u64| {
            app.clock.store(t, std::sync::atomic::Ordering::Relaxed);
            get(&app, "/api/v1/info", Some(&c)).status
        };
        assert_eq!(at(now + 7199), 200);
        assert_eq!(at(now + 7200), 401);
        for (w, expect) in why.iter().zip([
            "has no groups",
            "signature",
            "nonce",
            "another client",
            "expired",
            "another account",
        ]) {
            assert!(w.contains(expect), "{w} / {expect}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn base64url_and_names() {
        for d in [&b""[..], b"f", b"fo", b"foo", b"foob", &[0xff, 0xfe, 0x00]] {
            assert_eq!(b64url(&b64url_encode(d)).unwrap(), d);
        }
        assert_eq!(b64url("AQAB").unwrap(), [1, 0, 1]);
        assert!(b64url("a$").is_none());
        assert_eq!(
            user_name(&json!({"email": "Ali.Veli@corp.example"}), None).as_deref(),
            Some("ali-veli")
        );
        assert_eq!(
            user_name(&json!({"upn": "x"}), Some("upn")).as_deref(),
            Some("x")
        );
        assert_eq!(user_name(&json!({}), None), None);
        assert!(Mapping::parse(
            r#"{"claim":"g","rules":[{"value":"a","role":"admin","scope":{"site":"x"}}]}"#
        )
        .is_err());
        assert!(Oidc::check_issuer("http://idp.example").is_err());
        assert!(Oidc::check_issuer("http://127.0.0.1:9000").is_ok());
        assert!(Oidc::check_issuer("https://login.example/tenant/v2.0").is_ok());
    }
}
