# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-2/04-geri-alma
**Rapor sayacı:** 4/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** docs/reports/2026-12-04-faz-1-faz-sonu.md
**Tamamlanan fazlar:** Faz 0 (2026-12-03, x86), Faz 1 (2026-12-04, sanal donanım, D-049)

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | tamam |
| 1 | Gerçek kart, gerçek protokol | 11 | tamam (sanal; kart ölçülmedi) |
| 2 | Paket ve güncelleme | 7 | aktif |
| 3 | Yayın | — | bekliyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 2

**Kart yok, tüm testler sanal (D-049): x86_64, i686 yerel; armv7/aarch64 qemu-system VM.**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-slot-paketi](steps/faz-2/01-slot-paketi.md) | tamam | 9749df0 |
| [02-imza](steps/faz-2/02-imza.md) | tamam | 0aa1595 |
| [03a-atomik-kurulum](steps/faz-2/03a-atomik-kurulum.md) | tamam | d54d44c |
| [03b-canli-degisim](steps/faz-2/03b-canli-degisim.md) | tamam | 7dec8d5 |
| [04-geri-alma](steps/faz-2/04-geri-alma.md) | bekliyor | |
| [05-calisma-zamani-guncelleme](steps/faz-2/05-calisma-zamani-guncelleme.md) | bekliyor | |
| [06-faz2-kapisi](steps/faz-2/06-faz2-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Yok (Faz 1 kapısı: Devam, D-050).
- Kart elde olursa (isteğe bağlı ek kanıt): `bash scripts/board_run.sh faz0|sandbox|soak|docker-karsilastirma`.

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)

### faz-2/03a-atomik-kurulum — tamam (d54d44c)
- Ne var: edgeslotd/src/install.rs (`install`, `recover`, `current_dir`, `crash_point`), `manifest::discover` current bağını çözer, CLI `install --root`, `run` açılışta `recover`
- Sonraki adımın kullanacağı: `<kök>/<ad>/{current,previous}` bağları, `install::current_dir(slot)`; Loaded.file kanonik (sürüm klasörü)
- Çalıştır: `cargo test -p edgeslotd --test install` (5 adımda SIGKILL)
- Ölçüm: aarch64 ikilisi 850→866 KB. Kart: ölçülmedi
- Karar: D-053; adım 03a/03b diye bölündü (canlı değişim 03b)
- Açık/sorun: SIGKILL güç kesintisini tam taklit etmez (sayfa önbelleği); fsync sırası belgelendi

### faz-2/03b-canli-degisim — tamam (7dec8d5)
- Ne var: supervisor.rs (`replace`, `add`, `stop`, `compatible`, `sync_installed`), `manifest::load`, main döngüsü saniyede bir `sync_installed`
- Sonraki adımın kullanacağı: `Supervisor::replace(Loaded)`, `install::{CURRENT,PREVIOUS}`; reddedilen sürüm `rejected` listesinde (disk current'ı yeni sürümü gösterir, daemon eskiyi çalıştırır → 04 geri alma bunu düzeltmeli)
- Çalıştır: `cargo test -p edgeslotd --test live_update`
- Ölçüm: aarch64 ikilisi 866→874 KB. Test x86 15 sn, armv7 qemu-user 133 sn (emülasyon, debug SHA-256). Kart: ölçülmedi
- Karar: D-054
- Açık/sorun: DECISIONS 61 satır, değişmiş karar yok (arşivlenecek satır yok)
