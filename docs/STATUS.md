# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-4/03-paket-deposu
**Rapor sayacı:** 2/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-3-faz-sonu.md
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
| [02-sanal-kart-v2](steps/faz-4/02-sanal-kart-v2.md) | bekliyor |  |
| [03-paket-deposu](steps/faz-4/03-paket-deposu.md) | bekliyor |  |
| [04-oci](steps/faz-4/04-oci.md) | bekliyor |  |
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

### faz-3/06-faz3-kapisi — tamam (657e757)
- Ne var: scripts/gate_faz3.sh (yalnızca dist/: install.sh → örnek zincir → iyi/kötü eklenti güncellemesi → yerinde çalışma zamanı güncellemesi → kaldırma/temizleme; POSIX sh, awk'sız), scripts/gate_faz3.py, vm_run.sh `--gate3`, doc_check.py `--bin-dir`; docs/steps/faz-4/ taslağı
- Çalıştır: `python3 scripts/gate_faz3.py [--skip-vm]` (~35 dk VM'lerle)
- Ölçüm: 5/5 geçti (results/2026-12-04-gate-faz3.json); daemon RSS x86_64 1064, i686 1072, armv7 VM 956, aarch64 VM 932 KB; kurulum x86 0,1–0,2 s, VM 1,5–2 s (emülasyon). Kart: ölçülmedi
- Karar: README hızlı başlangıcı kurulu ikiliyle yalnızca x86_64/i686'da (VM'lerde Python yok)
- Açık/sorun: Faz 4 adımları 01 kararına bağlı taslak

### faz-4/01-kapsam — tamam (53bc021)
- Ne var: Faz 4 yeniden tanımlandı (D-065..D-068): sanal kart v2, paket deposu, OCI, çekmeyle güncelleme, Docker araştırma + import, kapı; adım dosyaları docs/steps/faz-4/; eski filo taslağı docs/history/faz-4-filo-taslak/
- Sonraki adımın kullanacağı: vm_run.sh (qemu UART → pty; Debian linux-image .deb'den i2c-stub/gpio-mockup)
- Karar: x86_64 ana platform (KVM yok, VM'siz); ağ işleri ayrı `edgeslot` aracında; Docker dönüşümü statik + musl-dinamik
- Açık/sorun: Debian 5.10 armmp çekirdeğinde gpio-mockup/i2c-stub modülü olup olmadığı 02'de doğrulanacak

### faz-4/02-sanal-kart-v2 — tamam (02c9eff)
- Ne var: scripts/vm_devices.sh (Debian 5.10 çekirdek paketi; virt: PCI 16550 + PL061; vexpress-a15: ikinci PL011 + i2c-versatile/i2c-dev; ana makine pty'sinde modbus-sim rtu), crates/edgeslot-bench/src/bin/devcheck.rs (gpio / i2c [nack] / stats)
- Sonraki adımın kullanacağı: devcheck eklentisi; VM'de modül yükleme (kmod insmod initrd'den)
- Çalıştır: `bash scripts/vm_devices.sh armv7 --out f.json` (~3 dk; aarch64 ~2 dk)
- Ölçüm: armv7 2 makine + aarch64 1 makine, 7/7 denetim geçti (results/2026-12-04-qemu-system-*-vm-devices.json; emülasyon). Kart: ölçülmedi
- Karar: i2c-stub/gpio-mockup Debian çekirdeğinde yok → qemu'nun gerçek denetleyicileri (PL061, Versatile I2C + SiI9022, 16550/PL011) kullanıldı; check'e girmez, kapıda koşar
- Açık/sorun: Landlock 5.10'da yok (uyarı); vexpress'te GPIO denetlenmedi (serbest denetleyici yok)
