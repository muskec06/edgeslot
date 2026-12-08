# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-20/02-uyarilar
**Rapor sayacı:** 1/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-08-faz-19-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049), Faz 2 (2026-12-04, sanal donanım), Faz 3 (2026-12-04, sanal donanım; yayın yok, D-062), Faz 4 (2026-12-05, sanal donanım), Faz 5 (2026-12-05, sanal donanım), Faz 6 (2026-12-05, x86 + registry:2), Faz 7 (2026-12-05, x86 + registry:2), Faz 8 (2026-12-05, sanal + ARM öykünme/bulut VM), Faz 9 (2026-12-06, x86 + aarch64 bulut VM), Faz 10 (2026-12-06, x86), Faz 11 (2026-12-06, x86 + aarch64 bulut VM), Faz 12 (2026-12-07, x86 + aarch64 bulut VM), Faz 13 (2026-12-07, x86 + aarch64 bulut VM), Faz 14 (2026-12-07, x86 + aarch64 bulut VM), Faz 15 (2026-12-08, x86 + aarch64 bulut VM), Faz 16 (2026-12-08, x86 + aarch64 bulut VM), Faz 17 (2026-12-08, x86 + aarch64 bulut VM), Faz 18 (2026-12-08, x86), Faz 19 (2026-12-08, x86)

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
| 20 | Ürünleşme: roller, uyarılar, günlük, kurulum, demo | 6 | aktif (kapı: devam, D-141) |

## Faz 20

**Ürünleşme: kullanıcılar/roller, uyarılar, canlı günlük, tek satır kurulum, yatırımcı demosu (kapı kararı: devam, D-141). Kart yok (D-049). Lisans tescilli (D-101).**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-kullanicilar-roller](steps/faz-20/01-kullanicilar-roller.md) | tamam | (bu commit) |
| [02-uyarilar](steps/faz-20/02-uyarilar.md) | bekliyor |  |
| [03-canli-gunluk](steps/faz-20/03-canli-gunluk.md) | bekliyor |  |
| [04-kurulum](steps/faz-20/04-kurulum.md) | bekliyor |  |
| [05-yatirimci-demo](steps/faz-20/05-yatirimci-demo.md) | bekliyor |  |
| [06-faz20-kapisi](steps/faz-20/06-faz20-kapisi.md) | bekliyor |  |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Depo şu an public (yalnız ARM CI için, D-101); işiniz bitince Settings → General → Danger Zone → Change visibility ile private yapın. Lisans: tüm hakları saklı.
- Marka/alan adı araması. Hostslot ayrı repo ve bağımsız (D-065).
- Yayın şimdilik yok (D-062); ad/marka çakışma araması kullanıcıda.
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-19/05-denetim-gruplar — tamam (1d6a75d)
- Ne var: edgeslot-fleet groups.rs (Filter, csv, utc, events_api, group_api: `GET /groups?by=`, `POST /devices/bulk`); store.rs olay günlüğü döndürme (8 MiB, 4 dosya; event_files, all_events); panel Groups sayfası + toplu değişiklik, Activity filtreleri ve CSV/JSON dışa aktarma; cihaz araması `site=izmir` etiketini de eşler
- Sonraki adımın kullanacağı: `GET /api/v1/events?kind=&device=&actor=&since=&until=&q=&format=csv|json`
- Çalıştır: `cargo test -p edgeslot-fleet --lib groups`
- Ölçüm: yok (işlevsel); panel görüntüleri results/panel/2026-12-08-dark-{groups,activity}.png, konsol hatası yok, CSV başlığı tarayıcıdan doğrulandı
- Karar: CSV'de `= + - @` ile başlayan değere `'` eklenir (tablolarda formül enjeksiyonu)

### faz-19/06-faz19-kapisi — tamam (b1f9a84)
- Ne var: scripts/gate_faz19.py (20 sanal kart, her biri gerçek edgeslotd + ajan; kayıt, iyi/kötü dağıtım, config rev/geri alma, denetim dışa aktarma, panel, birim testleri), results/2026-12-08-gate-faz19.json, Faz 20 adım dosyaları
- Sonraki adımın kullanacağı: `GATE_QUICK=1 python3 scripts/gate_faz19.py` (panel/birim atlanır, ~1,5 dk)
- Çalıştır: `python3 scripts/gate_faz19.py --out results/<tarih>-gate-faz19.json`
- Ölçüm (x86): 20 kart 2,4 s'de kayıtlı; iyi dağıtım 4 dalgada 43 s; kötü sürüm 6 s'de durdu (yalnız 2 kanarya kurdu, edgeslotd ikisinde de geri aldı); config rev 20 kartta ~5 s; kart ölçülmedi
- Karar: D-141 (kapı: devam, Faz 20)

### faz-20/01-kullanicilar-roller — tamam (bu commit)
- Ne var: edgeslot-fleet users.rs (Role, User, pbkdf2/hash_password/verify_password, Sessions, Limiter, required(), users_api), api.rs Caller{token,name,role} + rol denetimi (403 + access.denied), Token.role; `admin user NAME --role`; panelde kullanıcı adı/parola girişi, "Users & access" (kullanıcılar + API jetonları), "Your account" (parola), izleyicide değiştirme denetimleri gizli
- Sonraki adımın kullanacağı: `crate::users::required(m, rest)`, `Caller.role`; uyarı kuralları operator, hedefler admin olabilir
- Çalıştır: `cargo test -p edgeslot-fleet --lib users`; `echo 'parola12345' | edgeslot-fleet admin user ayse --data D`
- Ölçüm: yok (işlevsel); panel görüntüleri results/panel/2026-12-08-dark-{users,login,viewer,account}.png, konsol hatası yok
- Karar: D-142
- Açık/sorun: oturumlar bellekte (çok örnekli sunucuda paylaşılmaz); CLI ile çalışırken rolü değişen kullanıcıyı sunucu yeniden başlatmadan görmez
