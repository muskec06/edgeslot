# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-18/02-filo-sunucusu
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-08-faz-17-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | tamam (sanal; kart ölçülmedi) |
| 3 | Yayın | 6 | tamam (sanal; yayın yapılmadı, D-062) |
| 4 | Depo, sanal kart v2, Docker içe aktarma | 9 | tamam (sanal; kart ölçülmedi) |
| 5 | glibc/podman imajları, ajan belleği, gerçek init | 6 | tamam (sanal; kart ölçülmedi) |
| 6 | Fark güncellemesi, OCI ajanı, durum raporu, import eksikleri | 7 | tamam (sanal; kart ölçülmedi) |
| 7 | İmaj düzeni, düşük port, OCI farkı | 9 | tamam (sanal; kart ölçülmedi) |
| 8 | İmaj görünümü, import denemesi, pull farkı, ARM öykünmesi | 6 | tamam (sanal + ARM öykünme/VM; kart ölçülmedi) |
| 9 | Paket bağları, kök olmayan görünüm, yerel ARM ölçümü, config yardımı | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 10 | Başlatma sırası, compose, ayrı kullanıcı, veri bağlama | 6 | tamam (x86; kart ölçülmedi) |
| 11 | Compose adları, kök olmayan /dev, giriş betiği env, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 12 | Hazır işareti, AppArmor profili, gerçek compose, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 13 | Compose podman yolu, giriş betiği kurulumu, devices, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 14 | Container soket izni, bağlı dosyalar, imaj çekme sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 15 | Container yolunda aygıt, motor soketi grubu, önbellek budama, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 16 | Geçici klasörler, compose env_file/user, bellek sınırı, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 17 | Compose değişkenleri, secrets/configs, yerel sınır cgroup v2, ARM ölçümü | 6 | tamam (x86 + aarch64 VM; kart ölçülmedi) |
| 18 | Filo sunucusu, cihaz kaydı, web paneli | 6 | aktif (yön değişimi, D-137) |

## Faz 18

**Ürün yönü (D-137): filo yönetimi. Bu faz: `edgeslot-fleet` sunucusu (D-138), Ed25519 cihaz kaydı + imzalı nabız, ajanın sunucuya bağlanması, gömülü web paneli. Sonra Faz 19 OTA + uzaktan config, Faz 20 ürün cilası + demo. Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kapsam](steps/faz-18/01-kapsam.md) | tamam | (bu commit) |
| [02-filo-sunucusu](steps/faz-18/02-filo-sunucusu.md) | bekliyor |  |
| [03-cihaz-kaydi](steps/faz-18/03-cihaz-kaydi.md) | bekliyor |  |
| [04-ajan-filo](steps/faz-18/04-ajan-filo.md) | bekliyor |  |
| [05-panel](steps/faz-18/05-panel.md) | bekliyor |  |
| [06-faz18-kapisi](steps/faz-18/06-faz18-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-17/05-arm-yerel-faz17 — tamam (f1a7e9d)
- Ne var: arm-native.yml "Faz 17 checks" (cgroup bilgisi, native_limits_check, compose değişken/secrets/env_file/sınır birim testleri); results/2026-12-08-{native-limits,compose-vars,cgroup}-aarch64-native.*
- Sonraki adımın kullanacağı: results/2026-12-08-native-limits-aarch64-native.json (measured, passed)
- Çalıştır: arm-native iş akışı (workflow_dispatch)
- Ölçüm (aarch64 bulut VM, systemd 255 scope Delegate=yes, cgroup v2): mosquitto memory.max 67108864, cpu.max "50000 100000", memory.current 2,2 MB, RSS 1,3 MB; hog memory.max 16777216, oom_kill 5, last_exit "oom", 4 yeniden başlatmadan sonra failed; birim testleri 4/4. Kart: ölçülmedi
- Açık/sorun: yerel sınır kök olmayan çalışma zamanında / systemd'siz kartta denenmedi (install.sh servis birimi Delegate=yes mi, 06'da bakılacak)

### faz-17/06-faz17-kapisi — tamam (4cd8a09)
- Ne var: scripts/gate_faz17.py (native, limits, serial, units, tmp, profile, arm) 7/7; results/2026-12-08-gate-faz17.json; docs/steps/faz-18/01..06 taslağı; faz raporu
- Sonraki adımın kullanacağı: kapı kararı "Devam (taslak)" (2026-12-08) → faz-18/01 DECISIONS'a D-137 olarak yazar
- Çalıştır: `sudo python3 scripts/gate_faz17.py --out results/<tarih>-gate-faz17.json` (podman)
- Ölçüm (x86 kapsayıcı): yerel sınır ölçülmedi (memory devredilmemiş; RLIMIT yedeği: hog code 1, 4 yeniden başlatma, mosquitto RSS 1,5 MB); node-red sınırlı 1880 17,2 s, 39,5 MB / 256 MB. ARM: VM sonuçları. Kart: ölçülmedi
- Açık/sorun: install.sh birimi `Delegate=` vermiyor (faz-18/02)

### faz-18/01-kapsam — tamam (bu commit)
- Ne var: yön değişimi D-137 (ürün = filo yönetimi: kayıt, izleme, OTA, uzaktan config, panel, demo), D-138 (edgeslot-fleet teknik seçimleri); PROJECT §8 "Ürün yönü" (Faz 18–20); docs/steps/faz-18/02..06 yeniden yazıldı (eski Docker/sınır taslağı silindi, Delegate düzeltmesi Faz 20 kurulum adımına)
- Sonraki adımın kullanacağı: D-138 (std HTTP, JSON deposu, gömülü panel, Ed25519 cihaz anahtarı)
- Karar: D-137, D-138
- Açık/sorun: install.sh birimi `Delegate=` vermiyor (Faz 20 tek satır kurulum adımı)
