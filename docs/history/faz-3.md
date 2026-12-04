# Faz 3 devir notları (arşiv)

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

### faz-3/03-belgeler — tamam (ba8fd4c)
- Ne var: README (ne/ne değil, hızlı başlangıç: iki Python eklentisi, mimari çizimi, makine etiketli ölçüm tablosu + kaynak dosya), docs/MANIFEST.md, docs/PLUGINS.md (Rust/C/Python), scripts/doc_check.py (check aşaması `doc-check`)
- Sonraki adımın kullanacağı: belgelerde `<!-- doc-check [expect=REGEX] -->` + ```sh bloğu; geçici klasörde sdk/ examples/ scripts/ bağlı, PATH'te target/release
- Çalıştır: `python3 scripts/doc_check.py` (3 blok)
- Ölçüm: x86 geliştirme makinesi yeniden ölçüldü (results/2026-12-04-x86-bench.json, -x86-docker-compare.json): Docker 190 MB vs Edgeslot 2,5 MB RSS, ilk kayıt 740 vs 13 ms. Kart: ölçülmedi
- Karar: README'deki eski sayıların results/ dosyası yoktu (x86-faz0, docker) → yeniden ölçülüp yenileriyle değiştirildi; ikili boyut matrisi kaynaksız olduğu için çıkarıldı
- Açık/sorun: check'te test-armv7-qemu binfmt kaybolduğu için atlandı (yalnızca belge değişikliği)

## Faz 3

**Kart yok, tüm testler sanal (D-049). Faz 2 kapısı: Devam (D-057).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-surum-derlemesi](../steps/faz-3/01-surum-derlemesi.md) | tamam | b586b3f |
| [02-kurulum-betigi](../steps/faz-3/02-kurulum-betigi.md) | tamam | 17cb409 |
| [03-belgeler](../steps/faz-3/03-belgeler.md) | tamam | ba8fd4c |
| [04-sanal-saha-denemesi](../steps/faz-3/04-sanal-saha-denemesi.md) | tamam | 1290a57 |
| [05-yayin-karari](../steps/faz-3/05-yayin-karari.md) | tamam | 8ee557d |
| [06-faz3-kapisi](../steps/faz-3/06-faz3-kapisi.md) | tamam | 657e757 |

### faz-3/04-sanal-saha-denemesi — tamam (1290a57)
- Ne var: crates/edgeslot-bench/src/bin/field-trial.rs (10 olay türü: çökme, broker/cihaz kesintisi, iyi/kötü eklenti ve çalışma zamanı güncellemesi; sızıntı/kapsama denetimi, JSON), scripts/vm_run.sh `--trial S --every S`, docs/OLCUM.md bölümü
- Çalıştır: `bash scripts/vm_run.sh armv7 --mem 128 --trial 22000 --every 240 --out /tmp/t.json`
- Ölçüm: armv7 VM 128 MB (emülasyon) iki kesik koşu 4 sa + 2 sa: 87/87 olay tamam, her olaydan sonra veri yeniden akıyor, edgeslotd RSS 984–988 KB ve fd 15 düz (results/2026-12-04-qemu-system-armv7-128mb-vm-trial-*-partial*.json). x86 8 dk 20/20. Kart: ölçülmedi
- Karar: D-061 (bulut kapsayıcısı boşta yeniden başladığı için kesintisiz 6 sa yapılamadı; 4+2 sa yeterli sayıldı)
- Açık/sorun: misafir MemAvailable saatte ~430 KB düşüyor (edgeslotd değil; muhtemelen initramfs'e yazılan günlük/sayfa önbelleği); kesintisiz 6 sa koşu ve gerçek saha denemesi isteğe bağlı

### faz-3/05-yayin-karari — tamam (8ee557d)
- Ne var: kullanıcı kararı D-062 (ad Edgeslot, kanal GitHub Releases, şimdilik yayın yok); 06 adım dosyası buna göre güncellendi
- Sonraki adımın kullanacağı: gate_faz3 yalnızca yerel dist/ ile; hiçbir şey yayımlanmaz
- Karar: D-062. Lisans: Apache-2.0; derlenen 32 üçüncü taraf crate'in hepsi MIT/Apache-2.0/Unicode-3.0 (uyumlu)
- Açık/sorun: ad/marka çakışma araması (GitHub, crates.io, alan adı, marka) yapılmadı, kullanıcıda

### faz-3/06-faz3-kapisi — tamam (657e757)
- Ne var: scripts/gate_faz3.sh (yalnızca dist/: install.sh → örnek zincir → iyi/kötü eklenti güncellemesi → yerinde çalışma zamanı güncellemesi → kaldırma/temizleme; POSIX sh, awk'sız), scripts/gate_faz3.py, vm_run.sh `--gate3`, doc_check.py `--bin-dir`; docs/steps/faz-4/ taslağı
- Çalıştır: `python3 scripts/gate_faz3.py [--skip-vm]` (~35 dk VM'lerle)
- Ölçüm: 5/5 geçti (results/2026-12-04-gate-faz3.json); daemon RSS x86_64 1064, i686 1072, armv7 VM 956, aarch64 VM 932 KB; kurulum x86 0,1–0,2 s, VM 1,5–2 s (emülasyon). Kart: ölçülmedi
- Karar: README hızlı başlangıcı kurulu ikiliyle yalnızca x86_64/i686'da (VM'lerde Python yok)
- Açık/sorun: Faz 4 adımları 01 kararına bağlı taslak
