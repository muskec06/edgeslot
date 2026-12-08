# 02 — Compose değişkenleri (`.env`, `${VAR}`)

**Amaç:** Saha compose dosyaları sürüm, port, parola gibi değerleri `${VAR}` ile `.env`'den alır; şimdi metin olduğu gibi kalıyor.

**Oku:** crates/edgeslot-tool/src/compose.rs (`read`, `env_files`); crates/edgeslot-tool/src/yaml.rs.

**Yapılacaklar**
- Compose klasöründeki `.env` + süreç ortamı (süreç üstün); `${VAR}`, `$VAR`, `${VAR:-x}`, `${VAR-x}`, `${VAR:?msg}` (hata), `$$` → `$`; YAML okunmadan önce metinde açılır.
- `env_file` satırlarında da aynı açılım (faz-16/03 açığı).
- Tanımsız değişken: boş + not (Compose gibi uyarı).
- Test: her biçim; `.env` ile süreç ortamı önceliği; `:?` hatası.

**Bitti sayılır:** Testler geçiyor; DOCKER.md'de anlatılı.

**Kapsam dışı:** `--env-file` CLI seçeneği, profiller.
