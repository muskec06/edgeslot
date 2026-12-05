# 02 — glibc imajları için `edgeslot import`

**Amaç:** 06 araştırmasında reddedilen glibc-dinamik imajları (fluent-bit, promtail) musl yoluyla aynı
biçimde paketlemek: imajın kendi `ld-linux-*.so` yükleyicisi + gereken kütüphaneler `data/arch/<arch>/`.

**Oku:** docs/DOCKER.md; crates/edgeslot-tool/src/import.rs (`musl_libs`, `Kind::Glibc`).

**Yapılacaklar**
- DT_NEEDED özyinelemeli çözümü glibc dizinlerine (`/lib/<triplet>`, `/usr/lib/<triplet>`) genişlet;
  yükleyici `--library-path`, `--argv0` ile çalışır (glibc ≥2.33); eski glibc'de açık hata.
- NSS/`dlopen` ile yüklenen kütüphaneler (libnss_*, libgcc_s) için not ve `--lib` seçeneği.
- Ölçüm: fluent-bit + promtail dönüştürülüp çalışır; disk/bellek Docker'la kıyas (x86).

**Bitti sayılır:** iki glibc imajı paket olarak çalışıyor, sonuç results/'ta; D-068 güncellendi.

**Kapsam dışı:** Yorumlanan imajlar (03).
