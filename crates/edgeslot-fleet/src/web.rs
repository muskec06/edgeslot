//! The web panel: static files built into the binary (D-138: no build
//! step, no CDN). The page talks to `/api/v1` with the session cookie.

use crate::http::Response;

const INDEX: &str = include_str!("../web/index.html");
const APP_JS: &str = include_str!("../web/app.js");
/// The QR encoder of the two-factor setup (faz-24/02).
const QR_JS: &str = include_str!("../web/qr.js");
const APP_CSS: &str = include_str!("../web/app.css");
const FAVICON: &str = include_str!("../web/favicon.svg");

/// Everything from this server only; no inline scripts or styles.
pub(crate) const CSP: &str =
    "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                   connect-src 'self'; font-src 'self'; base-uri 'none'; form-action 'self'; \
                   frame-ancestors 'none'";

/// A short tag of the built-in files for cache busting.
fn etag() -> String {
    let mut h = edgeslotd::sha256::Sha256::default();
    for f in [INDEX, APP_JS, QR_JS, APP_CSS, FAVICON] {
        h.update(f.as_bytes());
    }
    format!("\"{}\"", &edgeslotd::sha256::hex(&h.finish())[..16])
}

pub fn page(path: &str) -> Response {
    let (ctype, body) = match path {
        "/" | "/index.html" => ("text/html; charset=utf-8", INDEX),
        "/app.js" => ("text/javascript; charset=utf-8", APP_JS),
        "/qr.js" => ("text/javascript; charset=utf-8", QR_JS),
        "/app.css" => ("text/css; charset=utf-8", APP_CSS),
        "/favicon.svg" => ("image/svg+xml", FAVICON),
        _ => return Response::error(404, "not_found", "no such page"),
    };
    Response::new(200, ctype, body)
        .with_header("Content-Security-Policy", CSP)
        .with_header("X-Frame-Options", "DENY")
        .with_header("Cache-Control", "no-cache")
        .with_header("ETag", &etag())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_files_are_served_with_a_strict_policy() {
        let r = page("/");
        assert_eq!(r.status, 200);
        let html = String::from_utf8(r.body).unwrap();
        assert!(html.contains("app.js") && html.contains("app.css"));
        // The policy allows no inline script or style: none in the page.
        assert!(!html.contains("<script>") && !html.contains("style="));
        assert!(r
            .headers
            .iter()
            .any(|(k, v)| k == "Content-Security-Policy" && v.contains("script-src 'self'")));
        assert_eq!(page("/app.js").status, 200);
        assert!(html.contains("qr.js"));
        assert_eq!(page("/qr.js").status, 200);
        assert_eq!(page("/../etc/passwd").status, 404);
    }
}
