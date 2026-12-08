# Faz 16 — eski devir notları

### faz-16/01-kapsam — tamam (24e463f)
- Ne var: D-131 (kapı: devam, kapsam taslaktaki gibi); 03 güncellendi: `user` yalnız container yolunda (`--user`), yerel yolda not; Faz 15 tablosu ve notları docs/history/faz-15.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-16/02-gecici-klasor.md; testlerdeki `tmp(`/`scratch(` yardımcıları
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-16/02-gecici-klasor — tamam (019781b)
- Ne var: scripts/check.sh koşu başına `TMPDIR=/tmp/es.XXXX`, sonda "info tmp: N entries left…, M new /tmp/edgeslot-* outside" ve silme (başarısızlıkta/`EDGESLOT_KEEP_TMP=1` ile kalır)
- Sonraki adımın kullanacağı: check.sh son satırlarındaki tmp sayısı
- Çalıştır: `bash scripts/check.sh`
- Ölçüm (x86 kapsayıcı): bir check koşusu TMPDIR'de 202 girdi bıraktı, hepsi silindi; dışarıda yeni /tmp/edgeslot-* yok
- Karar: D-132 (Drop'lu yardımcılar yerine TMPDIR kapsamı)
- Açık/sorun: check dışında elle `cargo test` hâlâ /tmp'de klasör bırakır (pid'li adlar)

### faz-16/03-compose-env-file — tamam (8698d8c)
- Ne var: compose.rs `env_files()` (yol/liste/`{path, required}`, yorum, `export`, tırnak; `environment` üstün), `Service.user` + not; import.rs `Options.user` → container_package `--user`; container-run `--user` → create `"User"`; testler: compose birim, import `--user`, container-run `the_user_goes_to_the_container_config`
- Sonraki adımın kullanacağı: compose.rs `handled` listesi, `Options` alanı + container-run argümanı kalıbı (bellek için aynısı)
- Çalıştır: `cargo test -p edgeslot-tool --lib env_file`
- Ölçüm: yok (işlevsel test; x86)
- Açık/sorun: env_file'daki `${VAR}` açılımı yapılmıyor (Compose yapar); not düşülmüyor


## Faz 16

**Geçici klasör temizliği, compose `env_file`/`user`, compose bellek sınırı, ARM ölçümü (D-131). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-16/01-kapsam.md) | tamam | (24e463f) |
| [02-gecici-klasor](steps/faz-16/02-gecici-klasor.md) | tamam | (019781b) |
| [03-compose-env-file](steps/faz-16/03-compose-env-file.md) | tamam | (8698d8c) |
| [04-compose-kaynak-siniri](steps/faz-16/04-compose-kaynak-siniri.md) | tamam | (36f6960) |
| [05-arm-yerel-faz16](steps/faz-16/05-arm-yerel-faz16.md) | tamam | (173649a) |
| [06-faz16-kapisi](steps/faz-16/06-faz16-kapisi.md) | tamam | (bu commit) |

### faz-16/04-compose-kaynak-siniri — tamam (36f6960)
- Ne var: compose.rs `bytes()`, `scalar()`, `Service.memory/cpus` (`mem_limit`, `cpus`, `deploy.resources.limits`); import.rs `Options.memory/cpus`, `limits_section()` (yerel `[limits]`), container_package `--memory/--cpus`; container-run HostConfig `Memory`/`NanoCpus`; compose_survey.py servis başına `limits`; testler (compose birim, import iki yol, container-run gövdesi)
- Sonraki adımın kullanacağı: `mem_limit` içeren compose + survey `limits` alanı; container-run `--memory`
- Çalıştır: `cargo test -p edgeslot-tool --test import compose_limits`
- Ölçüm: yok (işlevsel test; x86)
- Karar: D-133
- Ara rapor: docs/reports/2026-12-08-faz-16-ara-1.md

### faz-16/05-arm-yerel-faz16 — tamam (173649a)
- Ne var: scripts/compose_limits_check.py (node-red, compose `env_file` + `environment` + `user` + `mem_limit 256m` + `cpus 0.5`, container yolu; podman inspect + cgroup v2/v1 sınırı); arm-native.yml "Faz 16 checks"
- Sonraki adımın kullanacağı: results/2026-12-08-compose-limits{,-aarch64-native}.json
- Çalıştır: `sudo python3 scripts/compose_limits_check.py --out results/<ad>.json` (podman API soketi)
- Ölçüm: x86 kapsayıcı: 1880 4,1 s, bellek 38,8 MB / 256 MB, cgroup v1 sınırı 268435456; aarch64 bulut VM: 1880 2,0 s, 38,8 MB / 256 MB, cgroup v2 memory.max 268435456, User 1000:1000, env_file değişkeni var, `environment` üstün. Kart: ölçülmedi
- Açık/sorun: yerel yolda `[limits]`'in kartta uygulanması ölçülmedi (Faz 1'den beri cgroup testi x86'da)

### faz-16/06-faz16-kapisi — tamam (0c1b78e)
- Ne var: scripts/gate_faz16.py (limits, device, serial, units, tmp, profile, arm) 7/7; results/2026-12-08-gate-faz16.json; docs/steps/faz-17/01..06 taslağı; faz raporu
- Sonraki adımın kullanacağı: kapı kararı "Devam (taslak)" (2026-12-08) → faz-17/01 DECISIONS'a D-134 olarak yazar
- Çalıştır: `sudo python3 scripts/gate_faz16.py --out results/<tarih>-gate-faz16.json` (podman)
- Ölçüm (x86 kapsayıcı): node-red compose sınırlı 1880 17,7 s (çekme dahil), 39,5 MB / 256 MB, cgroup sınırı 268435456; tmp: bir test ikilisi 12 klasörü koşu klasörüne bıraktı, dışarıda yeni yok. Kart: ölçülmedi

