# 04 — Elle `cargo test` geçici klasörleri

**Amaç:** D-132 check.sh içinde çözdü; elle `cargo test` hâlâ pid'li klasör bırakır (faz-16/02 açığı).

**Oku:** testlerdeki `tmp(`/`scratch(` yardımcıları (rg).

**Yapılacaklar**
- Ortak küçük test yardımcı crate'i (`edgeslot-testutil`, dev-dependency) ya da her yardımcıda: başarılı testte klasörü silen guard; `EDGESLOT_KEEP_TMP=1` ile kalır.
- Yeni bağımlılık eklenmez.

**Bitti sayılır:** `cargo test --workspace` sonrası /tmp'de yeni `edgeslot-*`/`es-*` yok (sayım çıktısı).

**Kapsam dışı:** Ölçüm betiklerinin klasörleri.
