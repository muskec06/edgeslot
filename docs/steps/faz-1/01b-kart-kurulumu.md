# 01b — Kart kurulumu ve ilk koşu [KART]

**Amaç:** Aynı zinciri gerçek kartta çalıştırmak.

**Oku:** scripts/board_run.sh; results/ son x86 dosyası (özet).

**Kart:** BeagleBone (armv7, tek çekirdek Cortex-A8, ~512 MB RAM varsayımı; model
`/proc/device-tree/model` ile kayda girer). Kartta derleme yapılmaz (yavaş, LTO'da bellek
yetmeyebilir): armv7 musl ikilileri x86'da üretilir, karta taşınır; taşıma yolu bu adımda
seçilir (CI artifact / sürüm eki / scp) → DECISIONS.

**Yapılacaklar**
- `scripts/board_run.sh` ve `gate_faz0.py`'ye hazır ikili dizini seçeneği (`--prebuilt <dizin>`),
  kartta `cargo` gerekmesin; bench de armv7 için çapraz derlenir.
- `scripts/install.sh`: doğru mimarinin ikilisini indirir/kopyalar, systemd birimi kurar, kaldırma seçeneği.
- `scripts/board_run.sh <ad>`: kapı zincirini ve bench'i kartta koşturur, sonucu JSON yazar.
- Kullanıcıdan kartta koşu iste. DUR.
- Sonuç: bellek, açılış süresi, gecikme; x86 ile fark; çekirdek sürümü, cgroup v2 + bellek
  denetleyicisi, mount ad alanı, Landlock (5.13+; BeagleBone Debian 5.10 çekirdeğinde yok) var mı.

**Bitti sayılır:** Kart sonucu repoda; desteklenmeyen özellikler belgelendi.

**Kapsam dışı:** Gerçek protokol (02).
