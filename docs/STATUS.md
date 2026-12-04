# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-3/01-surum-derlemesi (kapı kararından sonra)
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-2-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | kapı kararı bekleniyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 3

**Kart yok, tüm testler sanal (D-049). Faz 3'e başlamak kullanıcının kapı kararını bekliyor.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-surum-derlemesi](steps/faz-3/01-surum-derlemesi.md) | bekliyor | |
| [02-kurulum-betigi](steps/faz-3/02-kurulum-betigi.md) | bekliyor | |
| [03-belgeler](steps/faz-3/03-belgeler.md) | bekliyor | |
| [04-sanal-saha-denemesi](steps/faz-3/04-sanal-saha-denemesi.md) | bekliyor | |
| [05-yayin-karari](steps/faz-3/05-yayin-karari.md) | bekliyor | |
| [06-faz3-kapisi](steps/faz-3/06-faz3-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Faz 2 kapı kararı: devam / yön değiştir / dur.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-2/05-calisma-zamani-guncelleme — tamam (188d71e)
- Ne var: edgeslotd/src/selfupdate.rs (`Runtime::start/poll/exec_failed`, `preflight`), `run --runtime-root`, `exec_runtime` (execve, aynı pid), packaging/edgeslotd.service, test kancası `EDGESLOT_TEST_ABORT_AFTER_MS`
- Sonraki adımın kullanacağı: kapıda aynı akış (bozuk → ret, iyi → exec + deneme, denemede ölen → previous)
- Çalıştır: `cargo test -p edgeslotd --test runtime_update`
- Ölçüm: eklenti kesintisi (eski eklenti sürecinin bitişi → yenisinin başlaması) x86 debug 27–34 ms; armv7 qemu-system VM 303 ms (emülasyon; results/2026-12-04-qemu-system-armv7-vm-faz2-05.json). aarch64 ikilisi 900 KB. Kart: ölçülmedi
- Karar: D-056 (eklenti fd devri yok; tek ikili korunur)
- Açık/sorun: Ön sınamayı geçip exec'ten hemen sonra ölen sürüm yalnız servis yöneticisi (Restart=always) varsa geri alınır

### faz-2/06-faz2-kapisi — tamam (c3f53a0)
- Ne var: crates/edgeslot-bench/src/bin/gate-faz2.rs (6 denetim; kendisi test eklentisi olarak `plugin <kip>`), scripts/gate_faz2.py, vm_run.sh VM içinde gate-faz2
- Sonraki adımın kullanacağı: gate-faz2 kalıbı ve vm_run, Faz 3 kapısı (temiz VM'de kurulum) için
- Çalıştır: `python3 scripts/gate_faz2.py [--skip-vm]` (~1 saat VM'lerle)
- Ölçüm: 5/5 geçti; daemon RSS x86_64 1044, i686 1064, armv7 VM 960, aarch64 VM 924 KB; güncelleme kesintisi x86 26–30 ms, VM 175–226 ms (emülasyon). Kart: ölçülmedi
- Karar: Faz 3 adımları sanal (D-049) yazıldı; kapı kararı kullanıcıda
