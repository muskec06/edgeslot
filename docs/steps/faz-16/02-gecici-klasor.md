# 02 — Testlerin geçici klasörleri

**Amaç:** Testler /tmp'de klasör bırakıyor (faz-15/05'te ~23 bin klasör oturum diskini doldurdu).

**Oku:** testlerdeki `tmp(`/`scratch(` yardımcıları (rg); scripts/check.sh.

**Yapılacaklar**
- Test yardımcıları klasörü düşünce (Drop) siler; başarısız testte `EDGESLOT_KEEP_TMP=1` ile bırakılır.
- check.sh sonunda koşu öncesine göre /tmp'de kalan `edgeslot-*` sayısını yazar; artış varsa uyarı.

**Bitti sayılır:** İki check koşusu arasında /tmp'de `edgeslot-*` artmıyor (ya da artış listeli).

**Kapsam dışı:** Ölçüm betiklerinin kendi çıktı klasörleri.
