# 02 — Paket imzası ve doğrulama

**Amaç:** Yalnız güvenilen anahtarla imzalanmış paket kurulsun.

**Oku:** 01'in docs/PACKAGE.md'si.

**Yapılacaklar**
- Ed25519 imza (özet listesinin imzası). Kripto std'de yok: küçük, denetlenmiş crate seçilir
  (lisans MIT/Apache); seçim DECISIONS'a.
- `edgeslotd keygen`, `pack --sign <anahtar>`, kurulumda `/etc/edgeslot/trusted/*.pub` ile doğrulama.
- Testler: imzasız, yanlış anahtar, değiştirilmiş dosya, değiştirilmiş manifest → ret.

**Bitti sayılır:** Doğrulama zorunlu (açıkça kapatılmadıkça); testler yeşil.

**Kapsam dışı:** Anahtar dağıtımı/iptali (Faz 4).
