# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-3/03-belgeler
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-2-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | aktif |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 3

**Kart yok, tüm testler sanal (D-049). Faz 2 kapısı: Devam (D-057).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-surum-derlemesi](steps/faz-3/01-surum-derlemesi.md) | tamam | b586b3f |
| [02-kurulum-betigi](steps/faz-3/02-kurulum-betigi.md) | tamam | 17cb409 |
| [03-belgeler](steps/faz-3/03-belgeler.md) | bekliyor | |
| [04-sanal-saha-denemesi](steps/faz-3/04-sanal-saha-denemesi.md) | bekliyor | |
| [05-yayin-karari](steps/faz-3/05-yayin-karari.md) | bekliyor | |
| [06-faz3-kapisi](steps/faz-3/06-faz3-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Yok şimdilik (Faz 2 kapısı: Devam, D-057). Faz 3/05'te ad ve yayın kanalı sorulacak.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-3/01-surum-derlemesi — tamam (b586b3f)
- Ne var: scripts/release.sh (`--key`, `--out`, `--targets`, `--repro`), check aşaması `release-dry`, README "Releases"
- Sonraki adımın kullanacağı: dist/ düzeni: `edgeslotd-<v>-<arch>`, `edgeslotd-<v>.slot`, `meter-<v>.slot`, `uplink-<v>.slot`, `modbus-sim-<v>-<arch>`, `<anahtar>.pub`, SHA256SUMS
- Çalıştır: `bash scripts/release.sh --key release.key [--repro]` (~3,5 dk, 4 mimari)
- Ölçüm: aynı makinede iki derleme 16/16 ikili bayt bayt aynı; edgeslotd 906–1039 KB, runtime .slot 3,9 MB, meter 1,7 MB, uplink 2,0 MB; ikililerde ev dizini yolu yok
- Karar: D-058; üçüncü taraf lisansları hepsi izin verici (MIT/Apache/Unicode-3.0), Apache-2.0 ile uyumlu
- Açık/sorun: Başka makinede tekrar üretilebilirlik sınanmadı

### faz-3/02-kurulum-betigi — tamam (17cb409)
- Ne var: scripts/install.sh (`--from`, `--key`, `--prefix`, `--no-service`, `--with-examples`, `--uninstall [--purge]`), scripts/test_install_sh.sh (9 denetim), check `release-dry` içinde, vm_run VM içinde (`installsh_exit`)
- Sonraki adımın kullanacağı: README "Install" bölümü; hızlı başlangıç bu betikle yazılacak
- Çalıştır: `sh scripts/test_install_sh.sh <dist>`
- Ölçüm: x86_64, armv7 VM 128 MB ve aarch64 VM 512 MB'da 9/9 (emülasyon; results/2026-12-04-qemu-system-*-installsh.json). systemd/OpenRC yolu gerçek servis yöneticisinde sınanmadı. Kart: ölçülmedi
- Karar: D-059; install yeniden kurulumda "previous" artık aynı sürümü göstermiyor
- Açık/sorun: aarch64 VM 128 MB ile açılmıyor (kapılarda zaten 512 MB); busybox'ta `install` yok → cp+chmod
