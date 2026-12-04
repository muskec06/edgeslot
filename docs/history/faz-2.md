# Faz 2 — eski devir notları

### faz-2/01-slot-paketi — tamam (9749df0)
- Ne var: edgeslotd/src/package.rs (`pack`, `inspect`, `extract`, `detect_arch`, `runnable_arches`), src/sha256.rs, CLI `pack/inspect/unpack`, docs/PACKAGE.md, tests/package.rs (saldırgan arşivler + bulandırma)
- Sonraki adımın kullanacağı: `Package.sums` (SHA256SUMS metni = imzalanacak içerik), `package::extract(path, dest, arch)`
- Çalıştır: `cargo test -p edgeslotd --test package`; check'te `package-4arch` (4 gerçek ikili)
- Ölçüm: VM'de (emülasyon) `unpack` armv7/aarch64'te kendi mimarisini seçti. aarch64 ikilisi 761→813 KB; VM daemon RSS ~840 KB (önce 728). Kart: ölçülmedi
- Karar: D-051
- Açık/sorun: VM'deki "okuyucu 4 KB" = eski çekirdekte VmRSS gecikmesi; smaps_rollup'a geçildi (çözüldü). Paket kodu daemon'u büyüttü → ayrı araç ikilisi 05'te değerlendirilecek

### faz-2/02-imza — tamam (0aa1595)
- Ne var: edgeslotd/src/sign.rs (`Signer`, `keygen`, `Trust::from_dir`, `verify`, `check_lines`), package.rs `SIGNATURE` üyesi, CLI `keygen`, `pack --sign`, `unpack --trust/--allow-unsigned`
- Sonraki adımın kullanacağı: `package::extract(path, dest, arch, &Trust) -> (Package, arch, imzalayan)`; doğrulama yazmadan önce
- Çalıştır: `cargo test -p edgeslotd --lib` + `--test package`; check'te `package-4arch` imzalı paketi doğrular
- Ölçüm: aarch64 ikilisi 813→850 KB (`opt_size`; özelliksiz 1047 KB). Kart: ölçülmedi
- Karar: D-052 (ed25519-compact, MIT, bağımlılıksız)
- Açık/sorun: Anahtar dağıtımı/iptali Faz 4
