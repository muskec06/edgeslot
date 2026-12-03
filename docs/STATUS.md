# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-1/06-docker-karsilastirma
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-03-faz-1-ara.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 7 | aktif |
| 2 | Paket ve güncelleme | — | adımlar Faz 1 kapısında yazılır |
| 3 | Yayın | — | bekliyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 1

**Kart: BeagleBone (armv7, D-029). [KART] adımlarında oturum kurulumu hazırlar, push eder ve durur; koşuyu kullanıcı yapar.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01a-emulator-kosusu](steps/faz-1/01a-emulator-kosusu.md) | tamam | 313967d |
| [01b-kart-kurulumu](steps/faz-1/01b-kart-kurulumu.md) | ertelendi (kart yok) | |
| [02-modbus-eklentisi](steps/faz-1/02-modbus-eklentisi.md) | tamam | 1ac2174 |
| [03-mqtt-koprusu](steps/faz-1/03-mqtt-koprusu.md) | tamam | 0c4f160 |
| [04-kisit-katmani](steps/faz-1/04-kisit-katmani.md) | tamam | 059ad5e |
| [05-c-ve-python-sdk](steps/faz-1/05-c-ve-python-sdk.md) | tamam | 8ba947b |
| [06-docker-karsilastirma](steps/faz-1/06-docker-karsilastirma.md) | yarım (x86 tamam, kart koşusu bekliyor) | |
| [07-faz1-kapisi](steps/faz-1/07-faz1-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- faz-1/06: kartta `EDGESLOT_BIN=<armv7 statik ikililer> bash scripts/board_run.sh docker-karsilastirma` (docker.io kurulu); x86 sonucu: results/2026-12-03-x86-docker-compare.json.
- faz-1/01b: BeagleBone elde olunca tek komutluk koşu (D-031: şimdilik ertelendi). Kart modeli (Black/Green/AI…) ve işletim sistemi sürümü bilinirse STATUS'a yazılsın.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-1/03-mqtt-koprusu — tamam (0c4f160)
- Ne var: plugins/mqtt-bridge (mqtt: asgari 3.1.1 QoS1; outbox: `Outbox`, `Spool`; format: `--json` alanları; broker: test aracı); `needs.connect` + `Client::connect` (protokol v3, control.rs `connect`); `Topic::publisher()`; exec yolu mutlak (göreli klasör hatası düzeltildi)
- Sonraki adımın kullanacağı: ağ = `needs.connect` üzerinden fd (D-034); 04'te eklenti ağ ad alanı kapalı olabilir
- Çalıştır: `cargo test -p mqtt-bridge`; örnek: examples/modbus-mqtt (modbus-sim + mosquitto)
- Ölçüm: kesinti testi 1200 kayıt, kayıp 0, sıra korunur (x86); aarch64 edgeslotd 701→737 KB (connect/çözümleyici)
- Karar: D-034, D-035 (TLS yok), D-036 (bellek→disk tampon)
- Açık/sorun: TLS yok; köprü çökerse bellek kuyruğu kaybolur (disk kısmı kalır); mosquitto testi yalnız kuruluysa koşar (CI kurar)


### faz-1/04-kisit-katmani — tamam (059ad5e)
- Ne var: edgeslotd/src/sandbox.rs (`probe`, `landlock_ruleset`, `seccomp_filter`, `Prepared::apply`), supervisor.rs (`sandbox_for`, `probe_net_namespace`, `features_json`), manifest `strict`, `needs.read/write`; tests/sandbox.rs; `edgeslotd features`
- Sonraki adımın kullanacağı: eklenti varsayılanı ağsız + yalnız iş dizini (TMPDIR); C/Python SDK örnekleri buna uymalı (yorumlayıcı /usr altında, okunur)
- Çalıştır: `cargo test -p edgeslotd --test sandbox`; kart: `bash scripts/board_run.sh sandbox`
- Ölçüm: x86 bulut: Landlock ABI 7, seccomp var; qemu-user'da ikisi de yok (testler SKIP). Kart: ölçülmedi
- Karar: D-038…D-041
- Açık/sorun: `net="local"` = open; kart çekirdeği (5.10?) Landlock'suz olabilir → zayıf kip; aarch64 ikili 737→759 KB

### faz-1/05-c-ve-python-sdk — tamam (8ba947b)
- Ne var: sdk/c/edgeslot.h (`es_init`, `es_publish/subscribe`, `es_send/recv`, `es_device_fd`, `es_connect`), sdk/python/edgeslot.py (`Client`, `Topic.send/recv`), examples/c/counter.c, examples/python/counter.py, docs/PROTOCOL.md (64 satır); tests/sdks.rs
- Sonraki adımın kullanacağı: C eklentisi `cc -I sdk/c`; Python dosyaları eklenti klasöründe olmalı (Landlock)
- Çalıştır: `cargo test -p edgeslotd --test sdks` (cc/python3 yoksa SKIP)
- Ölçüm: 1500 kayıt @2 kHz, üç yönde boşluk 0, kayıp 0 (x86)
- Karar: D-042, D-043
- Açık/sorun: Python bekleyen sayacı atomik değil (en çok 50 ms gecikme); C SDK armv7'de derlenmedi (kartta/çapraz C derleyicisi yok)
