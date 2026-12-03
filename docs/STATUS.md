# Durum

Her oturum aşağıdaki tabloda ilk "bekliyor" veya "yarım" adımı uygular.
Kurallar: CLAUDE.md → "Oturum düzeni". Faz bitince sonraki fazın tablosu buraya
docs/steps/<faz>/ dosya adlarından kurulur.

**Sıradaki adım:** faz-0/01-iskelet
**Rapor sayacı:** 0/4 tamamlanan adım (4'te ara rapor; faz sonunda faz raporu)
**Son rapor:** yok
**Tamamlanan fazlar:** yok

## Fazlar

| Faz | Ad | Adım | Durum |
| --- | --- | --- | --- |
| 0 | Çekirdek kanıtı | 7 | aktif |
| 1 | Gerçek kart, gerçek protokol | 7 | bekliyor |
| 2 | Paket ve güncelleme | — | adımlar Faz 1 kapısında yazılır |
| 3 | Yayın | — | bekliyor |
| 4 | Filo yönetimi | — | bekliyor |

## Faz 0

**Faz 0 tümüyle x86 Linux'ta ve sahte aygıtlarla yürür; gerçek kart Faz 1'de gerekir (CLAUDE.md "Donanım kuralı").**

| Adım | Durum | Commit |
| --- | --- | --- |
| [01-iskelet](steps/faz-0/01-iskelet.md) | bekliyor | |
| [02-manifest](steps/faz-0/02-manifest.md) | bekliyor | |
| [03-surec-yoneticisi](steps/faz-0/03-surec-yoneticisi.md) | bekliyor | |
| [04-veri-yolu](steps/faz-0/04-veri-yolu.md) | bekliyor | |
| [05-yetki-fd](steps/faz-0/05-yetki-fd.md) | bekliyor | |
| [06-ayak-izi](steps/faz-0/06-ayak-izi.md) | bekliyor | |
| [07-faz0-kapisi](steps/faz-0/07-faz0-kapisi.md) | bekliyor | |

Durum değerleri: bekliyor · yarım · tamam · atlandı · ertelendi

## Kullanıcıdan beklenen
- Faz 1 başlamadan: hangi kart(lar) elde var (Raspberry Pi modeli / BeagleBone)?

## Denenip alınmayanlar (en fazla 5 satır; eskiler history'ye)

## Devir notları (son 3)
