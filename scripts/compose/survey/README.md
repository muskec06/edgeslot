# Field-style compose files (faz-12/04)

Written the way the stacks are usually shared (version key, container_name,
restart, custom networks, folder binds, TZ, devices), with the images'
Docker Hub names. `scripts/compose_survey.py` imports, installs and runs
each with `edgeslot import-compose --mounts` and reports per service.

- `nodered/`: Node-RED with a mosquitto broker.
- `grafana-influx/`: Grafana OSS with InfluxDB 2.7 (set up by its env).
- `zigbee/`: zigbee2mqtt with mosquitto (needs a Zigbee adapter on
  /dev/ttyUSB0, which a container has not).
