# 01 — Çalışma zamanının filodan güncellenmesi (cihaz tarafı)

**Amaç:** Sahadaki kartlarda `edgeslot` (ajan) ve `edgeslotd` ikilisi filodan, imzalı ve geri alınabilir biçimde güncellensin.

**Not (uygulamada):** edgeslotd bunu D-056'dan beri yapıyor (`--runtime-root`, deneme, geri dönüş; ajan pin'leri de uygular). Eksik olan ajan ikilisiydi: adım ajanın kendi slotuna ve "sunucuya ulaşamayan yeni ajan geri döner" kuralına daraltıldı.

**Oku:** crates/edgeslot-fleet/src/dist.rs (kurulum betiği, ikili dağıtımı), crates/edgeslot-tool/src/fleet.rs (nabız yanıtı), docs/FLEET.md "Install".

**Yapılacaklar**
- Sunucu nabız yanıtında istenen çalışma zamanı sürümü (imzalı sürüm kaydı, mimariye göre ikili + sha256).
- Ajan: indir → imza/sha256 doğrula → yanına yaz → atomik değiştir → yeniden başlat (init betiği/systemd); yeni sürüm N s içinde sağlıklı nabız vermezse eski ikiliye dön (bekçi dosyası, bir sonraki açılışta karar).
- edgeslotd güncellemesi çalışan eklentileri yalnız bir kez yeniden başlatır; sonuç `run.json` ve nabızda.
- Test: sahte sunucu + gerçek ajan; bozuk imza reddi, açılmayan yeni ikilide geri dönüş.

**Kapsam dışı:** Kademeli yayın ve panel görünümü (02), işletim sistemi/çekirdek güncellemesi, A/B bölüm.

**Bitti sayılır:** x86'da gerçek ajan kendi ikilisini günceller ve bozuk sürümde kendiliğinden geri döner (test); armv7/aarch64 çapraz derleme.
