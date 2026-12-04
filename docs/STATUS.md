# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-4/01-filo-karari (önce Faz 3 kapı kararı: devam / yön değiştir / dur)
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-3-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Filo yönetimi | 7 | bekliyor (kapı kararı) |

## Faz 4

**Kart yok, testler sanal (D-049). Faz 3 kapısı: karar bekleniyor. Adım dosyaları taslak; 01 kullanıcı kararıdır, 02–07 ona göre güncellenir.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-filo-karari](steps/faz-4/01-filo-karari.md) | bekliyor | |
| [02-cihaz-kimligi](steps/faz-4/02-cihaz-kimligi.md) | bekliyor | |
| [03-guncelleme-dagitimi](steps/faz-4/03-guncelleme-dagitimi.md) | bekliyor | |
| [04-izleme](steps/faz-4/04-izleme.md) | bekliyor | |
| [05-anahtar-yonetimi](steps/faz-4/05-anahtar-yonetimi.md) | bekliyor | |
| [06-panel](steps/faz-4/06-panel.md) | bekliyor | |
| [07-faz4-kapisi](steps/faz-4/07-faz4-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Faz 3 kapısı: devam / yön değiştir / dur. Devamda faz-4/01: filo yönetimi kapsamı (açık kaynak sunucu / barındırılan panel / yalnızca protokol).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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
