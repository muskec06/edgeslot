# 00b — Filo sunucusunu ayrı depoya taşıma

**Amaç:** 00a'da hazırlanan ağacı gizli depoya koymak ve açık depoyu filo sunucusundan arındırmak. Her iki depo yeşil.

**Ön koşul (kullanıcı):** depo adı (öneri `edgeslot-fleet`, D-222), gizli deponun açılması, süreç belgelerinin yeri (aşağıda).

**Oku:** docs/steps/faz-35/00a-filo-depo-hazirlik.md, scripts/split_fleet.py.

**Yapılacaklar — gizli depo**
- `python3 scripts/split_fleet.py --out <d>` (sabit commit = açık deponun push edilmiş HEAD'i); depo gizli açılır, `main` push edilir.
- CI: check.yml (fmt, clippy, test, musl çapraz derleme, scope-scan); ayrıca gece açık depo `main`'ine karşı ajan testi (`[patch]` ile), protokol kırılması erken görünsün.
- scripts/release_fleet.sh: release.sh'ın filo dilimi (imzalı `edgeslot-fleet-<sürüm>.slot`, install_fleet.sh, LICENSE).

**Yapılacaklar — açık depo**
- Sil: crates/edgeslot-fleet, Cargo.toml üyesi; edgeslot-tool `[dev-dependencies]` edgeslot-fleet ve tests/fleet.rs; split_fleet.py'nin SCRIPTS listesi; filo sonuçları.
- check.sh: build satırından `-p edgeslot-fleet`; release_dry'dan test_install_fleet; scope-scan, panel-xss, panel-qr aşamaları; boyut döngüsünden edgeslot-fleet. test_install_sh.sh'ın filo kısmı FLEET_BIN yokken zaten atlanır (kalır).
- release.sh: filo derlemesi, filo dilimi, install_fleet.sh ve LICENSE-edgeslot-fleet kopyası.
- doc_check.py: server_routes/check_refs filo kaynağına bakmaz; README "Fleet manager" bölümü cihaz tarafına (`install.sh --fleet`, `edgeslot agent --fleet`) ve ticari sunucuya bir bağlantıya iner.
- docs/FLEET.md → cihaz tarafı (kurulum, ajan, protokol) açıkta kalır; sunucu işletimi gizli depoya. SECURITY.md'nin sunucu bölümleri taşınır. NOTICE ve LICENSE: filo satırı çıkar.
- Ajanın filo istemcisi açıkta yalnız birim testleriyle kalır; sunucuyla uçtan uca test gizli depoda (yukarıdaki gece işi).

**Süreç belgeleri (karar gerekir):** STATUS, steps, DECISIONS, history, reports, plans, PROJECT.md iş planı ve yatırımcı içeriği taşıyor. Öneri: bunlar gizli depoya; açık depoda teknik belgeler ve kısa CONTRIBUTING kalır; oturumlar gizli depoda açılır, açık depo ikinci depo olarak eklenir.

**Geçmiş:** Filo kaynağı açık deponun 480 commit'lik geçmişinde kalır (14 günde 757 tekil klon). Geçmişi yeniden yazmak yıkıcıdır ve kopyaları geri almaz; o sürümler D-101 gereği zaten "tüm hakları saklı" yayımlandı. Öneri: yeniden yazma yok.

**Kapsam dışı:** Ürünü yeniden adlandırmak (ikili, birim, /var/lib yolu aynı kalır).

**Bitti sayılır:** iki depoda check temiz; açık depoda `edgeslot-fleet` adı yalnız belgelerde/bağlantıda geçer.
