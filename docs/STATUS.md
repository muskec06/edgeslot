# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-5/04-ajan-bellek
**Rapor sayacı:** 3/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-05-faz-4-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | aktif (D-077, D-078) |

## Faz 5

**glibc/podman imajları, ajan belleği, gerçek init (D-077, D-078). Ana platform x86_64, ARM VM'leri kapıda (D-066). Kart yok (D-049).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-5/01-kapsam.md) | tamam | bf62a22 |
| [02-glibc-import](steps/faz-5/02-glibc-import.md) | tamam | cf618ee |
| [03-podman-eklenti](steps/faz-5/03-podman-eklenti.md) | tamam | 6d5fd81 |
| [04-ajan-bellek](steps/faz-5/04-ajan-bellek.md) | bekliyor |  |
| [05-init-dogrulama](steps/faz-5/05-init-dogrulama.md) | bekliyor |  |
| [06-faz5-kapisi](steps/faz-5/06-faz5-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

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

### faz-5/03-podman-eklenti — tamam (6d5fd81)
- Ne var: plugins/container-run (Docker uyumlu API istemcisi, std + signal-hook: chunked okuma, çoklanmış log aktarımı, wait/stop/delete, eski konteyneri değiştirir); `edgeslot import --container BIN [--engine-socket P]`; release.sh `container-run-<sürüm>-<arch>`; scripts/container_plugin.py
- Sonraki adımın kullanacağı: `container-run --image REF [--socket] [--name] [--env] [--network] [--pull] [-- cmd]`
- Çalıştır: `python3 scripts/container_plugin.py --out results/<ad>.json` (podman servisi gerekir)
- Ölçüm (x86 kapsayıcı, podman 4.9.3): node-red 1,1 s'de 1880'de; `podman kill` sonrası yalnız node-red yeniden başladı (nats pid aynı), 1,5 s; durdurunca konteyner silindi; container-run 2,3 MB + edgeslotd 3,0 MB, conmon 2,4 MB, podman servisi 59 MB, konteyner 60 MB (results/2026-12-05-x86-container-plugin.json). Kart: ölçülmedi
- Karar: D-081
- Açık/sorun: soket erişimi = motor erişimi (testte chmod 666; cihazda grup); konteyner host ağında; podman bulut kapsayıcısına apt ile kuruldu (check'te yok, testler sahte motorla)
