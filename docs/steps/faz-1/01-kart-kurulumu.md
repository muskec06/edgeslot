# 01 — Kart kurulumu ve ilk koşu [KART]

**Amaç:** Aynı zinciri gerçek kartta çalıştırmak.

**Oku:** scripts/board_run.sh; results/ son x86 dosyası (özet).

**Yapılacaklar**
- `scripts/install.sh`: doğru mimarinin ikilisini indirir/kopyalar, systemd birimi kurar, kaldırma seçeneği.
- `scripts/board_run.sh <ad>`: kapı zincirini ve bench'i kartta koşturur, sonucu JSON yazar.
- Kullanıcıdan kartta koşu iste. DUR.
- Sonuç: bellek, açılış süresi, gecikme; x86 ile fark; cgroup/Landlock hangi kartta var.

**Bitti sayılır:** Kart sonucu repoda; desteklenmeyen özellikler belgelendi.

**Kapsam dışı:** Gerçek protokol (02).
