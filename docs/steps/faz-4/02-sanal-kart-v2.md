# 02 — Sanal kart v2: gerçek çekirdek sürücüleri

**Amaç:** Bellek içi sahte aygıtların yanında, aygıt yolunu VM'de gerçek çekirdek sürücülerinden geçirmek.

**Oku:** scripts/vm_run.sh, crates/edgeslotd/src/devices.rs, plugins/modbus-reader (RTU), D-049.

**Yapılacaklar**
- Seri: qemu sanal UART'ı (virt: pl011 / ek UART) ana makinede pty'ye bağlanır; ana makinede `modbus-sim rtu`
  pty'de, VM'de meter eklentisi `/dev/ttyAMA*` üzerinden okur (gerçek tty sürücüsü, termios, baud).
- I2C/GPIO: Debian 5.10 çekirdek paketinden (linux-image .deb) `i2c-stub` ve `gpio-mockup` modülleri initramfs'e;
  çalışma zamanı `/dev/i2c-N` ve `/dev/gpiochipN` açar, eklenti fd ile okur/yazar. Modül yoksa "yok" yazılır,
  yerine ne yapıldığı devir notuna.
- `vm_run.sh --devices` kipi ve sonuçlar results/'a (emülasyon etiketiyle).

**Bitti sayılır:** VM'de en az seri yol gerçek sürücüyle uçtan uca; I2C/GPIO modülle ya da gerekçeli "yok".

**Kapsam dışı:** Gerçek kart ölçümü (ölçülmedi kalır), gerçek sahadaki cihaza yazma.
