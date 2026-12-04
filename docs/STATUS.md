# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-3/05-yayin-karari
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-3-ara-1.md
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
| [03-belgeler](steps/faz-3/03-belgeler.md) | tamam | ba8fd4c |
| [04-sanal-saha-denemesi](steps/faz-3/04-sanal-saha-denemesi.md) | tamam | 1290a57 |
| [05-yayin-karari](steps/faz-3/05-yayin-karari.md) | bekliyor | |
| [06-faz3-kapisi](steps/faz-3/06-faz3-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Yok şimdilik (Faz 2 kapısı: Devam, D-057). Faz 3/05'te ad ve yayın kanalı sorulacak.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-3/02-kurulum-betigi — tamam (17cb409)
- Ne var: scripts/install.sh (`--from`, `--key`, `--prefix`, `--no-service`, `--with-examples`, `--uninstall [--purge]`), scripts/test_install_sh.sh (9 denetim), check `release-dry` içinde, vm_run VM içinde (`installsh_exit`)
- Sonraki adımın kullanacağı: README "Install" bölümü; hızlı başlangıç bu betikle yazılacak
- Çalıştır: `sh scripts/test_install_sh.sh <dist>`
- Ölçüm: x86_64, armv7 VM 128 MB ve aarch64 VM 512 MB'da 9/9 (emülasyon; results/2026-12-04-qemu-system-*-installsh.json). systemd/OpenRC yolu gerçek servis yöneticisinde sınanmadı. Kart: ölçülmedi
- Karar: D-059; install yeniden kurulumda "previous" artık aynı sürümü göstermiyor
- Açık/sorun: aarch64 VM 128 MB ile açılmıyor (kapılarda zaten 512 MB); busybox'ta `install` yok → cp+chmod

### faz-3/03-belgeler — tamam (ba8fd4c)
- Ne var: README (ne/ne değil, hızlı başlangıç: iki Python eklentisi, mimari çizimi, makine etiketli ölçüm tablosu + kaynak dosya), docs/MANIFEST.md, docs/PLUGINS.md (Rust/C/Python), scripts/doc_check.py (check aşaması `doc-check`)
- Sonraki adımın kullanacağı: belgelerde `<!-- doc-check [expect=REGEX] -->` + ```sh bloğu; geçici klasörde sdk/ examples/ scripts/ bağlı, PATH'te target/release
- Çalıştır: `python3 scripts/doc_check.py` (3 blok)
- Ölçüm: x86 geliştirme makinesi yeniden ölçüldü (results/2026-12-04-x86-bench.json, -x86-docker-compare.json): Docker 190 MB vs Edgeslot 2,5 MB RSS, ilk kayıt 740 vs 13 ms. Kart: ölçülmedi
- Karar: README'deki eski sayıların results/ dosyası yoktu (x86-faz0, docker) → yeniden ölçülüp yenileriyle değiştirildi; ikili boyut matrisi kaynaksız olduğu için çıkarıldı
- Açık/sorun: check'te test-armv7-qemu binfmt kaybolduğu için atlandı (yalnızca belge değişikliği)

### faz-3/04-sanal-saha-denemesi — tamam (1290a57)
- Ne var: crates/edgeslot-bench/src/bin/field-trial.rs (10 olay türü: çökme, broker/cihaz kesintisi, iyi/kötü eklenti ve çalışma zamanı güncellemesi; sızıntı/kapsama denetimi, JSON), scripts/vm_run.sh `--trial S --every S`, docs/OLCUM.md bölümü
- Çalıştır: `bash scripts/vm_run.sh armv7 --mem 128 --trial 22000 --every 240 --out /tmp/t.json`
- Ölçüm: armv7 VM 128 MB (emülasyon) iki kesik koşu 4 sa + 2 sa: 87/87 olay tamam, her olaydan sonra veri yeniden akıyor, edgeslotd RSS 984–988 KB ve fd 15 düz (results/2026-12-04-qemu-system-armv7-128mb-vm-trial-*-partial*.json). x86 8 dk 20/20. Kart: ölçülmedi
- Karar: D-061 (bulut kapsayıcısı boşta yeniden başladığı için kesintisiz 6 sa yapılamadı; 4+2 sa yeterli sayıldı)
- Açık/sorun: misafir MemAvailable saatte ~430 KB düşüyor (edgeslotd değil; muhtemelen initramfs'e yazılan günlük/sayfa önbelleği); kesintisiz 6 sa koşu ve gerçek saha denemesi isteğe bağlı
