# 02 — Compose'ta yorumlanan imajlar podman yoluna

**Amaç:** Faz 12/04 taramasında 6 servisin 3'ü yorumlanan imaj (node-red, zigbee2mqtt, grafana) olduğu için
paket olmadı. `edgeslot import --container` (D-060) bu imajları podman eklentisi olarak paketleyebiliyor.

**Oku:** compose.rs `import_each`; import.rs `--container` yolu; D-060, D-080, D-118.

**Yapılacaklar**
- `import-compose --container-fallback`: yorumlanan hata veren servis container paketi olur (not düşülür).
- Port, env, volume, `depends_on` container paketine de geçer; compose_survey'de podman varsa ölçülür.

**Bitti sayılır:** Taramada node-red ve grafana podman'la servis veriyor ya da nedeni ölçülü yazılı (x86).

**Kapsam dışı:** Yorumlayıcı ağacını yerel pakete taşımak (ayrı karar).
