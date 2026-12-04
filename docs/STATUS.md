# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-3/02-kurulum-betigi
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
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
| [02-kurulum-betigi](steps/faz-3/02-kurulum-betigi.md) | bekliyor | |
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

### faz-2/06-faz2-kapisi — tamam (c3f53a0)
- Ne var: crates/edgeslot-bench/src/bin/gate-faz2.rs (6 denetim; kendisi test eklentisi olarak `plugin <kip>`), scripts/gate_faz2.py, vm_run.sh VM içinde gate-faz2
- Sonraki adımın kullanacağı: gate-faz2 kalıbı ve vm_run, Faz 3 kapısı (temiz VM'de kurulum) için
- Çalıştır: `python3 scripts/gate_faz2.py [--skip-vm]` (~1 saat VM'lerle)
- Ölçüm: 5/5 geçti; daemon RSS x86_64 1044, i686 1064, armv7 VM 960, aarch64 VM 924 KB; güncelleme kesintisi x86 26–30 ms, VM 175–226 ms (emülasyon). Kart: ölçülmedi
- Karar: Faz 3 adımları sanal (D-049) yazıldı; kapı kararı kullanıcıda

### faz-3/01-surum-derlemesi — tamam (b586b3f)
- Ne var: scripts/release.sh (`--key`, `--out`, `--targets`, `--repro`), check aşaması `release-dry`, README "Releases"
- Sonraki adımın kullanacağı: dist/ düzeni: `edgeslotd-<v>-<arch>`, `edgeslotd-<v>.slot`, `meter-<v>.slot`, `uplink-<v>.slot`, `modbus-sim-<v>-<arch>`, `<anahtar>.pub`, SHA256SUMS
- Çalıştır: `bash scripts/release.sh --key release.key [--repro]` (~3,5 dk, 4 mimari)
- Ölçüm: aynı makinede iki derleme 16/16 ikili bayt bayt aynı; edgeslotd 906–1039 KB, runtime .slot 3,9 MB, meter 1,7 MB, uplink 2,0 MB; ikililerde ev dizini yolu yok
- Karar: D-058; üçüncü taraf lisansları hepsi izin verici (MIT/Apache/Unicode-3.0), Apache-2.0 ile uyumlu
- Açık/sorun: Başka makinede tekrar üretilebilirlik sınanmadı
