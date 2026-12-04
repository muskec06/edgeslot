# 07 — `edgeslot import`: Docker/OCI imajından .slot

**Amaç:** 06'da "dönüşür" çıkan imajları tek komutla imzalı .slot'a çevirmek.

**Oku:** 06'nın sonucu ve eşleme tablosu; crates/edgeslotd/src/package.rs.

**Yapılacaklar**
- `edgeslot import <imaj-ref | docker-save.tar> -o x.slot --sign k.key`: çok mimarili manifestten her mimarinin
  giriş ikilisi; statik imajda yalnız ikili, musl-dinamikte kütüphaneler + yükleyici; config → slot.toml taslağı.
- Manifest değişikliği gerekiyorsa (ör. `env`) DECISIONS'a, MANIFEST.md ve testlerle.
- Lisans uyarısı: paket içine imajdaki lisans dosyaları taşınır, araç uyarı basar.
- Ölçüm: en az 3 gerçek imaj dönüştürülüp edgeslotd altında çalıştırılır; aynı servis Docker'da: bellek, açılış, disk.

**Bitti sayılır:** 3 imaj dönüşüp çalışıyor, kıyas results/'ta; desteklenmeyen imaj açık hata veriyor.

**Kapsam dışı:** Yorumlanan/çok süreçli imajlar (podman eklentisi yolu, ayrı aday).
