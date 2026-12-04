# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-4/05-cekme-guncelleme
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-4-ara-1.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 8 | aktif (D-065) |

## Faz 4

**Depo, sanal kart v2, Docker içe aktarma (D-065). Ana platform x86_64, ARM VM'leri kapıda (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-4/01-kapsam.md) | tamam | 53bc021 |
| [02-sanal-kart-v2](steps/faz-4/02-sanal-kart-v2.md) | tamam | 02c9eff |
| [03-paket-deposu](steps/faz-4/03-paket-deposu.md) | tamam | 75ae908 |
| [04-oci](steps/faz-4/04-oci.md) | tamam | edbf096 |
| [05-cekme-guncelleme](steps/faz-4/05-cekme-guncelleme.md) | bekliyor |  |
| [06-docker-arastirma](steps/faz-4/06-docker-arastirma.md) | bekliyor |  |
| [07-docker-import](steps/faz-4/07-docker-import.md) | bekliyor |  |
| [08-faz4-kapisi](steps/faz-4/08-faz4-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-4/02-sanal-kart-v2 — tamam (02c9eff)
- Ne var: scripts/vm_devices.sh (Debian 5.10 çekirdek paketi; virt: PCI 16550 + PL061; vexpress-a15: ikinci PL011 + i2c-versatile/i2c-dev; ana makine pty'sinde modbus-sim rtu), crates/edgeslot-bench/src/bin/devcheck.rs (gpio / i2c [nack] / stats)
- Sonraki adımın kullanacağı: devcheck eklentisi; VM'de modül yükleme (kmod insmod initrd'den)
- Çalıştır: `bash scripts/vm_devices.sh armv7 --out f.json` (~3 dk; aarch64 ~2 dk)
- Ölçüm: armv7 2 makine + aarch64 1 makine, 7/7 denetim geçti (results/2026-12-04-qemu-system-*-vm-devices.json; emülasyon). Kart: ölçülmedi
- Karar: i2c-stub/gpio-mockup Debian çekirdeğinde yok → qemu'nun gerçek denetleyicileri (PL061, Versatile I2C + SiI9022, 16550/PL011) kullanıldı; check'e girmez, kapıda koşar
- Açık/sorun: Landlock 5.10'da yok (uyarı); vexpress'te GPIO denetlenmedi (serbest denetleyici yok)

### faz-4/03-paket-deposu — tamam (75ae908)
- Ne var: crates/edgeslot-tool (`edgeslot` ikilisi): index.rs (Index, Entry, resolve, version_cmp), http.rs (std HTTP/1.1 GET: aralık, chunked, yönlendirme), fetch.rs (Source http/klasör, read_index + seri denetimi, fetch: önbellek/sürdürme/doğrulama), repo.rs (add, promote); sign.rs: `Signer::sign_index`, `verify_index` (ayrı alan); docs/REPO.md (doc-check'li)
- Sonraki adımın kullanacağı: `fetch::Source`, `fetch::read_index`, `fetch::fetch`, `repo::add/promote`; OCI aynı Entry/doğrulama zincirine bağlanmalı
- Çalıştır: `cargo test -p edgeslot-tool` (14 test: HTTP üzerinden kurulum/yükseltme, kesilen indirmenin sürdürülmesi, değiştirilmiş paket, sahte/eski dizin, değişmez sürüm, güvenilmeyen paket anahtarı, kanallar, CLI)
- Karar: D-069 (yalnız http:// + klasör), D-070 (metin dizin + seri + ayrı imza alanı)
- Açık/sorun: `edgeslot` ikilisi henüz release.sh/install.sh'e girmedi (05'te ajanla birlikte); https yok

### faz-4/04-oci — tamam (edbf096)
- Ne var: crates/edgeslot-tool/src/oci.rs (Reference, Client::push/resolve/pull; token akışı, EDGESLOT_REGISTRY_AUTH), http.rs `request()` + https için sistem curl, fetch.rs `commit()`; CLI `edgeslot push|pull [--install]`; docs/REPO.md OCI bölümü
- Sonraki adımın kullanacağı: `fetch::read_index/fetch`, `oci::Client::pull`, `install::install`; ajan kaynağı depo URL'i veya OCI referansı olabilir
- Çalıştır: `cargo test -p edgeslot-tool` (6+3 birim, 8 depo + 3 OCI tümleşik)
- Ölçüm: registry:2 kapsayıcısıyla push → pull --install çalıştı; Docker Hub alpine (https+token) "not an Edgeslot package (image index)" ile reddedildi (x86)
- Karar: D-071 (https curl ile; D-069'u değiştirdi), D-072 (serde_json yalnız araçta), D-073 (tek katmanlı OCI artifact)
- Açık/sorun: etiketlerde serial yok (eski etiket geri oynatılabilir; @sha256 önerilir); DECISIONS.md aktif kararlarla 79 satır (değişmişler arşivde)
