# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-9/01-kapsam (kapı kararıyla)
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-8-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri | 7 | tamam (sanal; kart ölçülmedi) |
| 7 | İmaj düzeni, düşük port, OCI farkı | 9 | tamam (sanal; kart ölçülmedi) |
| 8 | İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi | 6 | tamam (sanal + ARM öykünme/VM; kart ölçülmedi) |
| 9 | Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı | 6 | taslak |

## Faz 9 (taslak — kapı kararı bekleniyor)

**Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-9/01-kapsam.md) | bekliyor |  |
| [02-paket-baglari](steps/faz-9/02-paket-baglari.md) | bekliyor |  |
| [03-kok-olmayan-gorunum](steps/faz-9/03-kok-olmayan-gorunum.md) | bekliyor |  |
| [04-arm-yerel-olcum](steps/faz-9/04-arm-yerel-olcum.md) | bekliyor |  |
| [05-config-yardimi](steps/faz-9/05-config-yardimi.md) | bekliyor |  |
| [06-faz9-kapisi](steps/faz-9/06-faz9-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-8/04-pull-fark — tamam (28e1676)
- Ne var: fetch.rs `fetch_via` (klasör ya da `Remote`), `fetch_oci`; oci.rs `Client::pull` artık bu yolu kullanır (fark + `.part` devamı); CLI çıktısı `(delta)`/`(resumed)`; scripts/delta_measure.py `--pull`
- Sonraki adımın kullanacağı: `fetch::fetch_oci(Client, &Entry, cache, trust)`
- Çalıştır: `python3 scripts/delta_measure.py --split --pull --out results/<ad>.json` (docker)
- Ölçüm (x86, registry:2, bayt makineden bağımsız): pull = depo indirmesi ±1,2 KB; config-only %98,9, fluent-bit %39,9 tasarruf (results/2026-12-05-delta-pull.json)
- Açık/sorun: yok

### faz-8/05-arm-oykunme — tamam (bu commit)
- Ne var: import_batch.py `--arch armv7|aarch64` (`binfmt()`, `TRIPLES`, ARM edgeslotd qemu-user altında), postgres_check.py `--arch`; .github/workflows/arm-native.yml (elle, ubuntu-24.04-arm); ara rapor docs/reports/2026-12-05-faz-8-ara-1.md
- Çalıştır: `python3 scripts/import_batch.py --arch armv7 --import-arg=--mounts --out results/<ad>.json` (root)
- Ölçüm (öykünme, kart değil): armv7 15/20 (3'ünün armv7 imajı yok), postgres `--init` ile sorgu 42; aarch64 nats/mosquitto/nginx çalışıyor, redis qemu altında ARM64-COW denetimine takılıyor (results/2026-12-05-*-emu.json)
- Karar: D-100
- Açık/sorun: qemu-user Landlock/seccomp yok → node-exporter/promtail öykünmede yalnız bu yüzden geçti
- Ek (yerel aarch64, GitHub arm64 koşucusu, bulut VM): tüm testler + root sandbox/mount testleri yeşil; nats/mosquitto/redis/nginx çalışıyor, postgres 1,0 s; Landlock ABI 8 + seccomp etkin (results/2026-12-05-*-aarch64-native*.json); lisans tescilliye çevrildi (D-101)

### faz-8/06-faz8-kapisi — tamam (kapı commit'i)
- Ne var: scripts/gate_faz8.py (mounts, pgmounts, try, pull, armv7, pgarmv7 + Faz 7 hızlı: oci, agent); faz raporu; docs/steps/faz-9/ taslağı
- Sonraki adımın kullanacağı: docs/steps/faz-9/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz8.py --out results/<ad>.json` (~17 dk; root + docker + qemu-user)
- Ölçüm: 8/8 geçti (results/2026-12-05-gate-faz8.json); x86 13/20, --try 4/7, armv7 öykünme 4/4. Kart: ölçülmedi
- Açık/sorun: kapı kararı kullanıcıda; depo private yapılmalı
