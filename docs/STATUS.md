# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-22/05-yedekleme
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-09-faz-22-ara.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86), Faz 20 (2026-12-09, x86), Faz 21 (2026-12-09, x86)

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
| 18 | Filo sunucusu, cihaz kaydı, web paneli | 6 | tamam (x86; kart ölçülmedi) |
| 19 | OTA ve uzaktan yapılandırma | 7 | tamam (x86; kart ölçülmedi) |
| 20 | Ürünleşme: roller, uyarılar, günlük, kurulum, demo | 6 | tamam (x86; kart ölçülmedi) |
| 21 | Operasyon derinliği ve ölçek | 6 | tamam (x86; kart ölçülmedi) |
| 22 | Anlık kanal ve büyük filo | 8 | aktif (kapı: devam, D-153) |

## Faz 22

**Anlık kanal ve büyük filo: cihaza saniyeler içinde ulaşan istekler, yeni konulu eklentinin yeniden başlatmasız kurulumu, 10 000 cihazda hafif panel, saha verisi geçmişi, yedekleme (kapı kararı: devam, D-153). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-anlik-kanal](steps/faz-22/01-anlik-kanal.md) | tamam | (7556314) |
| [02-canli-konu](steps/faz-22/02-canli-konu.md) | tamam | (68b3e8b) |
| [03-buyuk-filo-paneli](steps/faz-22/03-buyuk-filo-paneli.md) | tamam | (1354400) |
| [04-saha-verisi-gecmisi](steps/faz-22/04-saha-verisi-gecmisi.md) | tamam | (816c2ba) |
| [05-yedekleme](steps/faz-22/05-yedekleme.md) | bekliyor |  |
| [06-guvenlik-calisma-zamani](steps/faz-22/06-guvenlik-calisma-zamani.md) | bekliyor |  |
| [07-guvenlik-filo](steps/faz-22/07-guvenlik-filo.md) | bekliyor |  |
| [08-faz22-kapisi](steps/faz-22/08-faz22-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-22/02-canli-konu — tamam (68b3e8b)
- Ne var: edgeslotd bus.rs (`Bus` artık `RwLock<BTreeMap<String, Arc<Topic>>>`; `check`, `add_manifest`, `get` → `Option<Arc<Topic>>`); supervisor `replace`/`add` yeni konunun halkasını uygularken yaratır
- Var olan konunun `record_size` değişikliği eski gibi reddedilir ("not applied"); konu silinmez (kullanılmayan halka edgeslotd yeniden başlayana dek kalır)
- Testler: tests/bus.rs `a_topic_added_while_running_reaches_its_subscriber`; live_update/rollback yeni davranışa çevrildi (yeni konu uygulanır, boyut değişikliği reddedilir)
- Çalıştır: `python3 scripts/gate_faz21.py --quick` (gw-2'de edgeslotd yeniden başlatması kaldırıldı; saha verisi ilk turda geldi, x86)
- Karar: D-155
- Açık/sorun: `sdks` testi (rust_publisher_c_and_python_subscribers) check yükünde 2 kez 60 s'de takıldı (c-sub hazır, kayıt yok); tek başına ve 8 paralel×3 koşuda geçiyor. Zaman aşımı artık tüm eklenti loglarını basıyor; tekrarında kök neden oradan.

### faz-22/03-buyuk-filo-paneli — tamam (1354400)
- Ne var: fleet devices.rs `list()` (q etiket eşleşmesi, `selector`, `state=healthy|degraded|attention|active`, `sort=status|name`, `counts=1`), `GET /device-names`; özet `degraded`, `plugins_online`, `top_labels`; olay ve uyarılarda `device_name`
- Panel (app.js): cihaz sayfası sunucuda sayfalı (100, `PAGE`, `STATE_Q`), genel bakış yalnız dikkat isteyen 5 cihaz; seçici sayımları sunucuda; hiçbir sayfa tam listeyi çekmiyor (`S.devices` kalktı, `S.names` önbelleği)
- Test: devices.rs `the_list_sorts_by_status_counts_and_matches_selectors`; panel_shots (240 demo cihaz) hatasız
- Çalıştır: `python3 scripts/fleet_scale.py --devices 10000 --seconds 60 [--panel-full]`
- Ölçüm (x86, 10 000 cihaz, 30 s nabız, panel 5 s): panel turu 32 KB (eski 3,0 MB), nabız p99 7,3 ms (eski 21,8 ms), liste isteği p50 24 ms (eski 129 ms); results/2026-12-09-fleet-panel.json
- Karar: D-156

### faz-22/04-saha-verisi-gecmisi — tamam (816c2ba)
- Ne var: fleet metrics.rs (`Ring`: 288 × f32, 5 dk, zaman örtük; `record_preview`, `preview_view`, `preview_keys`, `PREVIEW_KEYS` = 8); `GET /devices/<id>/preview?plugin=&key=&span=`; cihaz görünümünde `preview_history`; demo 24 sa doldurur
- Panel: Live data hücresine tıklayınca grafik (`liveChart`, `liveLabel`; seriesChart'a `fit`, `gap`, `tick`, `empty` seçenekleri)
- Yalnız eklentinin yeniden yazdığı değer kaydedilir (`time` değişmezse nokta yok)
- Test: metrics `field_data_keeps_new_values_five_minutes_apart`, `field_data_keys_are_bounded`; devices `a_heartbeat_preview_is_kept_cleaned` genişledi; görüntü results/panel/2026-12-09-dark-device-history.png
- Ölçüm (x86 musl, 10 000 cihaz): önizlemesiz 62 MB; 8 anahtar geçmişi 211 MB (+149 MB); 16 anahtar 350 MB idi → 8'e indirildi; nabız p99 8,2 ms. results/2026-12-09-fleet-field-history.json
- Karar: D-157
