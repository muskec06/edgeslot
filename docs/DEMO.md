# Edgeslot fleet — investor demo

A six-minute, repeatable story in the fleet panel. Every action in it goes
through the same API an operator uses; only the devices are simulated
(48 of them, on four sites). The panel's banner shows the chapter and what
comes next, so the presenter never has to guess.

## Start

```bash
cargo build -p edgeslot-fleet --release
d=$(mktemp -d)
target/release/edgeslot-fleet admin token --data "$d"          # copy the esf_… token
target/release/edgeslot-fleet serve --data "$d" --demo 48 --story
```

Open http://127.0.0.1:8640, choose "Use an API token", paste it. The story
starts when the server starts: open the panel within the first ten
seconds, or restart with a fresh data folder (the story runs once per data
folder; a second run on the same folder repeats the actions on devices
that already went through them). Recording: `node scripts/demo_video.js
<url> <token> <out-dir>`.

## Timeline

| Time | Chapter | Show | Say (EN) | Söyle (TR) |
|---|---|---|---|---|
| 0:00 | A quiet fleet | Overview: tiles, online chart, health bar, "Last 24 hours" | Forty-eight gateways on four plants, one screen. Each runs its plugins in separate processes, each plugin sees only the hardware its manifest names. | Dört fabrikada 48 ağ geçidi, tek ekran. Her eklenti ayrı süreçte, yalnızca manifestindeki donanımı görüyor. |
| 0:10 | Routine update | Rollouts → mqtt-bridge 2.2.0: canaries, then 50 %, then 100 % | Updates go out in waves. Two canaries first; the next wave only starts when they are healthy. | Güncelleme dalga dalga gider: önce iki kanarya, sağlıklıysa sonraki dalga. |
| 1:40 | A bad release | Rollouts → modbus-reader 1.5.0: canaries crash-loop, rollout halts | The new reader crashes on the canaries. The fleet stops by itself and puts the old version back. 46 devices never saw it. | Yeni sürüm kanaryalarda çöküyor. Filo kendiliğinden duruyor, eski sürüme dönüyor; 46 cihaz hiç görmedi. |
| 1:50 | Kocaeli loses its network | Overview: offline count rises, Needs attention list; then Alerts | A site's network drops. Devices keep running their plugins locally; the panel opens one alert per device after a minute. | Bir sahanın ağı gidiyor. Cihazlar yerelde çalışmaya devam ediyor; panel bir dakika sonra alarm açıyor. |
| 2:40 | A wrong setting | Configuration → Modbus polling: revision 2, devices "failed" | Someone pushes poll_ms = 0. Every device refuses the file and keeps the one that works. Signed configs, per-device result. | Biri poll_ms = 0 gönderiyor. Her cihaz dosyayı reddediyor, çalışan dosyada kalıyor. İmzalı config, cihaz başına sonuç. |
| 3:10 | One click back | Same page: revision 3 "rollback to rev 1", devices applied | One click returns to the last good revision; history keeps all three. | Tek tıkla son iyi revizyona dönüş; geçmişte üçü de duruyor. |
| 3:40 | Kocaeli is back | Overview: online back to normal | The site returns; devices catch up on whatever changed while they were away. | Saha geri geliyor; cihazlar yokken değişeni yakalıyor. |
| 5:50 | Recovered | Alerts: offline and config alerts closed by themselves; silence the halted rollout | Alerts close on their own when the cause is gone. A halted rollout needs a human: silence it here. Webhooks reach Slack, Teams or any HTTP endpoint. | Alarmlar sebep kalkınca kendiliğinden kapanıyor. Duran dağıtım insan ister: buradan susturulur. Webhook ile Slack/Teams'e gider. |

Between chapters (the gaps are long on purpose): open a degraded device and
start its live log; show Users & access (viewer, operator, admin); show the
enrollment page with the one-line install command.

## Likely questions

- **Why not Docker / balena / AWS IoT Greengrass?** Docker is heavy for a
  512 MB board and gives no per-device hardware permissions. Edgeslot is
  one static binary, plugins in any language, hardware by file descriptor
  only. Board numbers: see results/ (x86 numbers are labelled as such;
  board memory is measured on the board).
- **What does the device need?** Linux, systemd or OpenRC, armv7 / aarch64
  / x86-64. One command installs and enrolls it (Enrollment page).
- **What if the server is down?** Devices keep running their last state;
  the server is only the place changes come from.
- **Security?** Every device request is signed with the device's own key;
  packages and configuration files are signed with the release/server key
  and checked on the device. Roles in the panel: viewer, operator, admin.
- **How many devices per server?** Measured on x86 only so far (see the
  latest gate result); not measured on production hardware.
- **Pricing / hosting?** Open question, not part of this demo.

What is simulated: the 48 devices, their history and their log lines. What
is real: the server, the API, rollouts, configuration signing, alerts, the
panel.
