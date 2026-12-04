# Faz 3 devir notları (arşiv)

### faz-3/01-surum-derlemesi — tamam (b586b3f)
- Ne var: scripts/release.sh (`--key`, `--out`, `--targets`, `--repro`), check aşaması `release-dry`, README "Releases"
- Sonraki adımın kullanacağı: dist/ düzeni: `edgeslotd-<v>-<arch>`, `edgeslotd-<v>.slot`, `meter-<v>.slot`, `uplink-<v>.slot`, `modbus-sim-<v>-<arch>`, `<anahtar>.pub`, SHA256SUMS
- Çalıştır: `bash scripts/release.sh --key release.key [--repro]` (~3,5 dk, 4 mimari)
- Ölçüm: aynı makinede iki derleme 16/16 ikili bayt bayt aynı; edgeslotd 906–1039 KB, runtime .slot 3,9 MB, meter 1,7 MB, uplink 2,0 MB; ikililerde ev dizini yolu yok
- Karar: D-058; üçüncü taraf lisansları hepsi izin verici (MIT/Apache/Unicode-3.0), Apache-2.0 ile uyumlu
- Açık/sorun: Başka makinede tekrar üretilebilirlik sınanmadı
