# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-9/03-kok-olmayan-gorunum
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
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
| 9 | Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı | 6 | aktif (D-102) |

## Faz 9

**Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-9/01-kapsam.md) | tamam | d219fb1 |
| [02-paket-baglari](steps/faz-9/02-paket-baglari.md) | tamam | (bu commit) |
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

### faz-8/06-faz8-kapisi — tamam (d9febb9)
- Ne var: scripts/gate_faz8.py (mounts, pgmounts, try, pull, armv7, pgarmv7 + Faz 7 hızlı: oci, agent); faz raporu; docs/steps/faz-9/ taslağı
- Sonraki adımın kullanacağı: docs/steps/faz-9/01-kapsam.md (kullanıcı kararıyla güncellenir)
- Çalıştır: `python3 scripts/gate_faz8.py --out results/<ad>.json` (~17 dk; root + docker + qemu-user)
- Ölçüm: 8/8 geçti (results/2026-12-05-gate-faz8.json); x86 13/20, --try 4/7, armv7 öykünme 4/4. Kart: ölçülmedi
- Açık/sorun: kapı kararı: Devam (D-102); depo private yapılmalı

### faz-9/01-kapsam — tamam (d219fb1)
- Ne var: D-102 (kapı: devam, kapsam taslaktaki gibi); Faz 8 tablosu ve eski notlar docs/history/faz-8.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-9/02-paket-baglari.md; package.rs `extract_into`, import.rs `copy_tree`
- Karar: filo paneli, yayın, kart yine ertelendi (kullanıcı kararı)

### faz-9/02-paket-baglari — tamam (bu commit)
- Ne var: manifest.rs `Link`, `link_target_ok`; package.rs `check_links` (pack/inspect), bağlar `extract_into` sonunda; supervisor.rs çıkış borusu eklenti kullanıcısına `fchown`; import.rs `image_links` (--mounts: bağlı klasör salt okunur `source` + `[[link]]`); scripts/nginx_log_check.py
- Sonraki adımın kullanacağı: `[[link]]` (docs/MANIFEST.md), `ImgMount`, `image_mounts`
- Çalıştır: `python3 scripts/nginx_log_check.py --out results/<ad>.json` (root + ağ)
- Ölçüm (x86 konteyner): nginx erişim ve hata günlüğü plugin.log'da, iş klasöründe .log yok (results/2026-12-06-nginx-log-links.json). Kart: ölçülmedi
- Karar: D-103
- Açık/sorun: --mounts ile nginx `root` yolu `.slot/files/...` göreli yazılıyor, nginx bunu /etc/nginx önekine göre çözüp 404 veriyor (05-config-yardimi'nde ele alınmalı); /etc/nginx/modules bağı klasör dışına çıktığı için taşınmıyor
