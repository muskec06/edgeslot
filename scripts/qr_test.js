// Checks the panel's QR encoder (crates/edgeslot-fleet/web/qr.js,
// faz-24/02): every version 1-10 against matrix digests that a QR reader
// (zbarimg) decoded back to the same text when they were recorded; with
// zbarimg here, it decodes them again. Run: node scripts/qr_test.js [--record]
"use strict";
const crypto = require("crypto");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { execFileSync } = require("child_process");
const QR = require("../crates/edgeslot-fleet/web/qr.js");

// One text per version (its length just fits), plus an otpauth URI.
const texts = [];
for (let v = 1; v <= QR.MAX_VERSION; v++) {
  const n = QR.capacity(v);
  texts.push(Array.from({ length: n }, (_, i) => "edgeslot-QR/ÿ"[i % 12]).join("").slice(0, n));
}
texts.push("Kullanıcı: ayşe@örnek — şifre ğüç");
texts.push("otpauth://totp/Edgeslot%20Fleet:ana?secret=JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP&issuer=Edgeslot%20Fleet&algorithm=SHA1&digits=6&period=30");

const digest = (m) => crypto.createHash("sha256").update(m.map((r) => r.map((v) => (v ? 1 : 0)).join("")).join("\n")).digest("hex").slice(0, 16);

// Recorded with --record after zbarimg read each one back.
const KNOWN = {
  "14:1": "73a6374747af1d89",
  "26:2": "e04bda39f355076c",
  "42:3": "f9f39ca2eaaaa2bd",
  "62:4": "8ccef60c3b661b06",
  "84:5": "ad9fc05820456f8f",
  "106:6": "6264b258a0cf9648",
  "122:7": "cc735d0520edd3e4",
  "152:8": "cf433e74b49d9026",
  "180:9": "7efd02104e73a5d9",
  "213:10": "aabd9c9780d41e81",
  "43:4": "2dc05e7c0dce94bb",
  "133:8": "84c65b033eba205b",
};

let zbar = true;
try {
  execFileSync("zbarimg", ["--version"], { stdio: "ignore" });
} catch {
  zbar = false;
}
const record = process.argv.includes("--record");
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "qr-test-"));
let bad = 0;
const out = {};
texts.forEach((t, i) => {
  const m = QR.encode(t);
  const ver = (m.length - 17) / 4;
  const d = digest(m);
  out[Buffer.byteLength(t) + ":" + ver] = d;
  let read = null;
  if (zbar) {
    // A PGM, 6 pixels a module, 4 modules of quiet zone.
    const s = 6;
    const n = (m.length + 8) * s;
    const px = Buffer.alloc(n * n, 255);
    m.forEach((row, y) => row.forEach((dark, x) => {
      if (!dark) return;
      for (let a = 0; a < s; a++) for (let b = 0; b < s; b++) px[((y + 4) * s + a) * n + (x + 4) * s + b] = 0;
    }));
    const f = path.join(tmp, `v${i}.pgm`);
    fs.writeFileSync(f, Buffer.concat([Buffer.from(`P5 ${n} ${n} 255\n`), px]));
    try {
      read = execFileSync("zbarimg", ["-q", "--raw", "-Sbinary", f], { stdio: ["ignore", "pipe", "ignore"] }).toString("binary").replace(/\n$/, "");
    } catch {
      read = "";
    }
    if (Buffer.from(read, "binary").toString("utf8") !== t && read !== t) {
      console.log(`FAIL version ${ver}: zbarimg read ${JSON.stringify(read.slice(0, 40))}`);
      bad++;
    }
  }
  const key = Buffer.byteLength(t) + ":" + ver;
  if (!record && KNOWN[key] !== d) {
    console.log(`FAIL version ${ver} (${t.length} bytes): digest ${d}, recorded ${KNOWN[key]}`);
    bad++;
  }
});
fs.rmSync(tmp, { recursive: true, force: true });
if (record) console.log(JSON.stringify(out, null, 2));
// Too long for version 10: refused.
try {
  QR.encode("x".repeat(QR.capacity(QR.MAX_VERSION) + 1));
  console.log("FAIL: an oversized text was encoded");
  bad++;
} catch {}
console.log(`qr: ${texts.length} symbols, ${bad} failures${zbar ? " (zbarimg decoded each)" : " (no zbarimg: digests only)"}`);
process.exit(bad ? 1 : 0);
