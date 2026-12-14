# 01 — Filo sunucusunun dağıtımı

**Amaç:** Yayına hazırlık (D-215). Çalışma zamanı imzalı dist/ ve install.sh ile kuruluyor; filo sunucusu ise yalnız kaynaktan derleniyor. Bir müşteri sunucuyu tek komutla kurabilmeli.

**Oku:** scripts/release.sh, scripts/install.sh (başlık), packaging/edgeslot-fleet.service, docs/FLEET.md "Running".

**Yapılacaklar**
- scripts/release.sh: edgeslot-fleet statik ikilileri (x86_64 ve aarch64 musl) dist/'e, aynı imza ve SHA256SUMS ile.
- `edgeslot-fleet --version` (sürüm + commit) ve `/info` içinde aynı değer.
- scripts/install_fleet.sh: imza/özet doğrulama, kendi kullanıcısı, veri klasörü, systemd birimi, ilk yönetici belirteci; yeniden çalıştırınca bozmaz (idempotent).
- Test: kapsayıcıda dist/'ten kurulum, servis yerine doğrudan `serve` ile `/healthz` ve panel; bozuk imzada ret.

**Kapsam dışı:** Paket yöneticisi paketleri (deb/rpm), Docker imajı, otomatik güncelleme.

**Bitti sayılır:** check.sh yeşil; kurulum testi results/'a.
