#!/bin/bash
# Only run inside a disposable Debian container.
set -euo pipefail
[[ -f /.dockerenv && ! -d /run/systemd/system ]]
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y --no-install-recommends postgresql-17 python3 openssl curl systemd >/dev/null
cd /tmp/pilot
bash install.sh
start() {
    set -a
    source /etc/openlastro/server.env
    set +a
    runuser -u openlastro -- /usr/local/bin/openlastro-server &
    server=$!
    unset OL_RUNTIME_URL OL_DEST_FINANCE OL_DEST_CONTRACTS OL_DATA_FINANCE OL_DATA_CONTRACTS
    curl --retry 10 --retry-connrefused --retry-delay 1 -fsS http://127.0.0.1:8787/ready
    export OL_TOKEN=$(cat /etc/openlastro/owner.token)
}
stop() {
    kill "$server"
    wait "$server" || true
    unset OL_TOKEN
}
start
python3 test.py create
stop
bash backup.sh
pg_ctlcluster 17 openlastro stop
cd /var/backups/openlastro
sha256sum -c *.sha256
mkdir /restore
tar -xzf pilot-*.tar.gz -C /restore
# Never overwrite the original data. Start the recovered copy on the vacated port.
runuser -u postgres -- /usr/lib/postgresql/17/bin/pg_ctl -D /restore/var/lib/postgresql/17/openlastro \
    -o "-c config_file=/restore/etc/postgresql/17/openlastro/postgresql.conf -c data_directory=/restore/var/lib/postgresql/17/openlastro -c hba_file=/restore/etc/postgresql/17/openlastro/pg_hba.conf" \
    -l /restore/var/lib/postgresql/17/openlastro/test.log -w start
cd /tmp/pilot
start
python3 test.py verify
if [[ -r /sys/fs/cgroup/memory.peak ]]; then
    echo "Container memory peak in bytes (includes apt, cache and restore)"
    cat /sys/fs/cgroup/memory.peak
    cat /sys/fs/cgroup/memory.events
fi
stop
runuser -u postgres -- /usr/lib/postgresql/17/bin/pg_ctl -D /restore/var/lib/postgresql/17/openlastro -m fast -w stop
