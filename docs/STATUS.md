# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-2/03b-canli-degisim
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-1-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | aktif |
| 3 | Yayın | — | bekliyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 2

**Kart yok, tüm testler sanal (D-049): x86_64, i686 yerel; armv7/aarch64 qemu-system VM.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-slot-paketi](steps/faz-2/01-slot-paketi.md) | tamam | 9749df0 |
| [02-imza](steps/faz-2/02-imza.md) | tamam | 0aa1595 |
| [03a-atomik-kurulum](steps/faz-2/03a-atomik-kurulum.md) | tamam | HASH |
| [03b-canli-degisim](steps/faz-2/03b-canli-degisim.md) | bekliyor | |
| [04-geri-alma](steps/faz-2/04-geri-alma.md) | bekliyor | |
| [05-calisma-zamani-guncelleme](steps/faz-2/05-calisma-zamani-guncelleme.md) | bekliyor | |
| [06-faz2-kapisi](steps/faz-2/06-faz2-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Yok (Faz 1 kapısı: Devam, D-050).
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-2/01-slot-paketi — tamam (9749df0)
- Ne var: edgeslotd/src/package.rs (`pack`, `inspect`, `extract`, `detect_arch`, `runnable_arches`), src/sha256.rs, CLI `pack/inspect/unpack`, docs/PACKAGE.md, tests/package.rs (saldırgan arşivler + bulandırma)
- Sonraki adımın kullanacağı: `Package.sums` (SHA256SUMS metni = imzalanacak içerik), `package::extract(path, dest, arch)`
- Çalıştır: `cargo test -p edgeslotd --test package`; check'te `package-4arch` (4 gerçek ikili)
- Ölçüm: VM'de (emülasyon) `unpack` armv7/aarch64'te kendi mimarisini seçti. aarch64 ikilisi 761→813 KB; VM daemon RSS ~840 KB (önce 728). Kart: ölçülmedi
- Karar: D-051
- Açık/sorun: VM'deki "okuyucu 4 KB" = eski çekirdekte VmRSS gecikmesi; smaps_rollup'a geçildi (çözüldü). Paket kodu daemon'u büyüttü → ayrı araç ikilisi 05'te değerlendirilecek

### faz-2/02-imza — tamam (0aa1595)
- Ne var: edgeslotd/src/sign.rs (`Signer`, `keygen`, `Trust::from_dir`, `verify`, `check_lines`), package.rs `SIGNATURE` üyesi, CLI `keygen`, `pack --sign`, `unpack --trust/--allow-unsigned`
- Sonraki adımın kullanacağı: `package::extract(path, dest, arch, &Trust) -> (Package, arch, imzalayan)`; doğrulama yazmadan önce
- Çalıştır: `cargo test -p edgeslotd --lib` + `--test package`; check'te `package-4arch` imzalı paketi doğrular
- Ölçüm: aarch64 ikilisi 813→850 KB (`opt_size`; özelliksiz 1047 KB). Kart: ölçülmedi
- Karar: D-052 (ed25519-compact, MIT, bağımlılıksız)
- Açık/sorun: Anahtar dağıtımı/iptali Faz 4
