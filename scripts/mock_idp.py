#!/usr/bin/env python3
"""A fake OpenID Connect provider for tests and demos (faz-30/04b).

Serves discovery, JWKS, an authorize page (pick a user, no password), and
a token endpoint that checks the PKCE verifier and the client secret,
then hands out an RS256 ID token signed with the fleet's *test* key
(read from crates/edgeslot-fleet/src/rsa.rs). Never use it for anything
real: the key is public.

    python3 scripts/mock_idp.py --port 9440 [--client-id fleet] [--client-secret s3cret]

Then: edgeslot-fleet serve --public-url http://127.0.0.1:8640 \\
        --oidc-issuer http://127.0.0.1:9440 --oidc-client-id fleet \\
        --oidc-secret-file <file with s3cret> --oidc-map <map.json> --oidc-label "Mock IdP"
"""
import argparse
import base64
import hashlib
import html
import json
import os
import re
import secrets
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIGEST_INFO = bytes.fromhex("3031300d060960864801650304020105000420")

# Who can sign in, and the groups the token says they are in.
USERS = {
    "iris.op": {"name": "Iris Op", "email": "iris.op@corp.example", "groups": ["staff", "izmir-ops"]},
    "ada.admin": {"name": "Ada Admin", "email": "ada.admin@corp.example", "groups": ["fleet-admins"]},
    "bob": {"name": "Bob", "email": "bob@corp.example", "groups": ["staff"]},
}


def test_key():
    src = open(os.path.join(ROOT, "crates/edgeslot-fleet/src/rsa.rs")).read()
    n = int(re.search(r'pub const N: &str = "([0-9a-f]+)"', src).group(1), 16)
    d = int(re.search(r'pub const D: &str = "([0-9a-f]+)"', src).group(1), 16)
    return n, d


def b64u(b):
    return base64.urlsafe_b64encode(b).rstrip(b"=").decode()


def sign(claims, n, d):
    h = b64u(json.dumps({"alg": "RS256", "kid": "mock-1", "typ": "JWT"}).encode())
    p = b64u(json.dumps(claims).encode())
    k = (n.bit_length() + 7) // 8
    t = DIGEST_INFO + hashlib.sha256(f"{h}.{p}".encode()).digest()
    em = b"\x00\x01" + b"\xff" * (k - len(t) - 3) + b"\x00" + t
    s = pow(int.from_bytes(em, "big"), d, n).to_bytes(k, "big")
    return f"{h}.{p}.{b64u(s)}"


class Idp(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def send(self, status, body, ctype="application/json", headers=()):
        b = body.encode() if isinstance(body, str) else body
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(b)))
        self.send_header("Cache-Control", "no-store")
        for k, v in headers:
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(b)

    def base(self):
        return f"http://{self.headers.get('Host')}"

    def do_GET(self):
        u = urllib.parse.urlparse(self.path)
        q = dict(urllib.parse.parse_qsl(u.query))
        srv = self.server
        if u.path == "/.well-known/openid-configuration":
            b = self.base()
            return self.send(200, json.dumps({
                "issuer": b, "authorization_endpoint": b + "/authorize",
                "token_endpoint": b + "/token", "jwks_uri": b + "/jwks",
                "response_types_supported": ["code"], "id_token_signing_alg_values_supported": ["RS256"],
                "code_challenge_methods_supported": ["S256"]}))
        if u.path == "/jwks":
            n = srv.key[0]
            return self.send(200, json.dumps({"keys": [{
                "kty": "RSA", "kid": "mock-1", "use": "sig", "alg": "RS256",
                "n": b64u(n.to_bytes((n.bit_length() + 7) // 8, "big")), "e": "AQAB"}]}))
        if u.path == "/authorize":
            if q.get("client_id") != srv.client_id or q.get("code_challenge_method") != "S256":
                return self.send(400, "unknown client or no PKCE", "text/plain")
            keep = {k: q.get(k, "") for k in ("redirect_uri", "state", "nonce", "code_challenge")}
            hidden = "".join(f'<input type="hidden" name="{k}" value="{html.escape(v)}">' for k, v in keep.items())
            buttons = "".join(
                f'<button name="user" value="{k}" id="as-{k}">{html.escape(v["name"])}'
                f' <small>{", ".join(v["groups"])}</small></button>' for k, v in USERS.items())
            return self.send(200, f"""<!doctype html><title>Mock IdP</title>
<style>body{{font:15px system-ui;background:#f3f4f6;display:grid;place-items:center;height:100vh;margin:0}}
form{{background:#fff;padding:28px;border-radius:12px;box-shadow:0 2px 12px #0002;width:320px}}
button{{display:block;width:100%;margin-top:10px;padding:10px;border:1px solid #ccd;border-radius:8px;background:#fafafa;text-align:left;cursor:pointer}}
small{{color:#667}}</style>
<form action="/approve" method="get"><h2>Mock IdP</h2><p>Test provider: choose who signs in.</p>{hidden}{buttons}</form>""",
                             "text/html; charset=utf-8")
        if u.path == "/approve":
            user = USERS.get(q.get("user", ""))
            if not user:
                return self.send(400, "no such user", "text/plain")
            code = secrets.token_urlsafe(16)
            srv.codes[code] = (q["code_challenge"], q["user"], q["nonce"], q["redirect_uri"], time.time())
            sep = "&" if "?" in q["redirect_uri"] else "?"
            loc = q["redirect_uri"] + sep + urllib.parse.urlencode({"code": code, "state": q["state"]})
            return self.send(302, "", "text/plain", [("Location", loc)])
        return self.send(404, "{}")

    def do_POST(self):
        srv = self.server
        if self.path != "/token":
            return self.send(404, "{}")
        f = dict(urllib.parse.parse_qsl(self.rfile.read(int(self.headers.get("Content-Length", 0))).decode()))
        entry = srv.codes.pop(f.get("code", ""), None)
        bad = lambda why: self.send(400, json.dumps({"error": "invalid_grant", "error_description": why}))
        if not entry or time.time() - entry[4] > 60:
            return bad("unknown or used code")
        challenge, uid, nonce, redirect, _ = entry
        if b64u(hashlib.sha256(f.get("code_verifier", "").encode()).digest()) != challenge:
            return bad("PKCE verifier does not match")
        if f.get("client_id") != srv.client_id or f.get("client_secret") != srv.client_secret:
            return bad("client authentication failed")
        if f.get("redirect_uri") != redirect:
            return bad("redirect_uri differs")
        u, now = USERS[uid], int(time.time())
        claims = {"iss": self.base(), "aud": srv.client_id, "sub": "mock|" + uid, "iat": now, "exp": now + 300,
                  "nonce": nonce, "preferred_username": uid, "name": u["name"], "email": u["email"],
                  "groups": u["groups"]}
        return self.send(200, json.dumps({"id_token": sign(claims, *srv.key), "token_type": "Bearer",
                                          "access_token": secrets.token_urlsafe(16), "expires_in": 300}))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=9440)
    ap.add_argument("--client-id", default="fleet")
    ap.add_argument("--client-secret", default="s3cret")
    a = ap.parse_args()
    srv = ThreadingHTTPServer(("127.0.0.1", a.port), Idp)
    srv.key, srv.codes = test_key(), {}
    srv.client_id, srv.client_secret = a.client_id, a.client_secret
    print(f"mock idp on http://127.0.0.1:{a.port}", flush=True)
    srv.serve_forever()


if __name__ == "__main__":
    main()
