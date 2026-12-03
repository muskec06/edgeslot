# 06 — Ayak izi ölçümü

**Amaç:** "Hafif" iddiasını sayıya dökmek ve ölçüm aracını kalıcı kılmak.

**Oku:** crates/edgeslot-bench mevcut içeriği.

**Yapılacaklar**
- `edgeslot-bench`: çalışma zamanı boşta RSS/PSS, eklenti başına ek bellek (1, 10, 50 eklenti), açılış süresi, ikili boyutu (x86 ve aarch64), mesaj gecikmesi.
- Çıktı: tablo + `results/<tarih>-<ad>.json`; `--quick` kipi check'e girer (regresyon eşiği).
- İkili boyutu için derleme ayarları (LTO, panic=abort, strip) ve etkisi.
- Docker karşılaştırması için ölçüm yöntemi notu (Faz 1/06'da kartta uygulanacak).

**Bitti sayılır:** check temiz; x86 sayıları results/ altında ve README'de "x86, kart değil" notuyla; push.

**Kapsam dışı:** Kartta ölçüm (Faz 1), Docker tabanı (Faz 1/06).
