# Faz 5 devir notları (arşiv)

### faz-5/01-kapsam — tamam (bf62a22)
- Ne var: D-077 (kapı: devam), D-078 (Faz 5 kapsamı); docs/steps/faz-5/ 02–06; Faz 4 tablosu docs/history/faz-4.md'de
- Sonraki adımın kullanacağı: docs/steps/faz-5/02-glibc-import.md; import.rs `musl_libs`, `Kind::Glibc`
- Karar: filo paneli yine ertelendi (ürün kararı kullanıcıda)

### faz-5/02-glibc-import — tamam (cf618ee)
- Ne var: import.rs glibc yolu (`needed_libs`, `glibc_has_argv0`, exec `ld-linux`), multiarch kütüphane klasörleri, `--net`, sürüm etiketten değilse tag'den (`default_version`); paket sınırı üye 256 MiB / toplam 1 GiB (D-079); import_compare.py `--only`, fluent-bit + promtail
- Sonraki adımın kullanacağı: `edgeslot import ... --net open`; yorumlanan imajda hata mesajı D-080'i adlandırır (03 burada `--podman` ekler)
- Çalıştır: `python3 scripts/import_compare.py --only fluent-bit,promtail` (docker gerekir)
- Ölçüm (x86 kapsayıcı): fluent-bit başlama 22 / Docker 329 ms, disk 70,3 / 131,6 MB; promtail 53 / 477 ms, 111,8 / 276,5 MB, bellek 113 / 74 MB (edgeslotd altında makinenin /var/log'unu tarıyor, Landlock yok) (results/2026-12-05-x86-import-vs-docker.json). Kart: ölçülmedi
- Karar: D-079 (paket sınırları), D-080 (glibc ≥2.33 dönüşür; D-068'in yerine)
- Açık/sorun: promtail 3.0.0 glibc <2.33 → reddedildi; çalışma anında dlopen edilen kütüphaneler (NSS) taranmıyor; env içindeki imaj yolları (SSL_CERT_FILE) taşınmıyor
