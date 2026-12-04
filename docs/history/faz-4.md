# Faz 4 devir notları (arşiv)

### faz-4/01-kapsam — tamam (53bc021)
- Ne var: Faz 4 yeniden tanımlandı (D-065..D-068): sanal kart v2, paket deposu, OCI, çekmeyle güncelleme, Docker araştırma + import, kapı; adım dosyaları docs/steps/faz-4/; eski filo taslağı docs/history/faz-4-filo-taslak/
- Sonraki adımın kullanacağı: vm_run.sh (qemu UART → pty; Debian linux-image .deb'den i2c-stub/gpio-mockup)
- Karar: x86_64 ana platform (KVM yok, VM'siz); ağ işleri ayrı `edgeslot` aracında; Docker dönüşümü statik + musl-dinamik
- Açık/sorun: Debian 5.10 armmp çekirdeğinde gpio-mockup/i2c-stub modülü olup olmadığı 02'de doğrulanacak
