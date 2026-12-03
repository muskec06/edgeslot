# Kalıcı kararlar

Her oturum okur. Tek satır: `D-NNN | tarih | adım | karar | gerekçe`.
Değişen karar silinmez, sonuna "→ D-MMM ile değişti" eklenir.

| No | Tarih | Adım | Karar | Gerekçe |
| --- | --- | --- | --- | --- |
| D-001 | 2026-12-03 | planlama | Niş: endüstriyel ağ geçitleri için donanım farkında native eklenti çalışma zamanı | Ocre/Atym (Wasm) ve balena (Docker) ile doğrudan yarışmamak |
| D-002 | 2026-12-03 | planlama | Çekirdek Rust, tek statik ikili (musl) | Küçük ayak izi iddiası; çapraz derleme kolaylığı |
| D-003 | 2026-12-03 | planlama | Eklenti = herhangi bir çalıştırılabilir; Unix soketi protokolü | Dil bağımsızlığı |
| D-004 | 2026-12-03 | planlama | Yetki modeli: aygıtı çalışma zamanı açar, fd geçirir | Dar ve denetlenebilir donanım erişimi |
| D-005 | 2026-12-03 | planlama | Wasm çalıştırma kapsam dışı | Fark native hız; Wasm alanı dolu |
| D-006 | 2026-12-03 | planlama | Lisans Apache-2.0; ücretli katman filo yönetimi (Faz 4) | Bu pazarda para yönetim paneline ödeniyor |
| D-007 | 2026-12-03 | planlama | Faz 0 yalnız x86 + sahte aygıt; gerçek kart Faz 1 | Bulut oturumunda kart yok |
| D-008 | 2026-12-03 | faz-0/01 | ARM çapraz bağlama: rustup'ın rust-lld'si (musl hedefleri), cargo-zigbuild/cross yok | Ek araç/Docker gerektirmiyor; bulutta ve CI'da doğrudan çalışıyor |
| D-009 | 2026-12-03 | faz-0/01 | check.sh aarch64+armv7 için qemu-user `--version` duman testi koşar; qemu yoksa atlar | ARM ikilisinin gerçekten çalıştığını kartsız doğrulamak |
