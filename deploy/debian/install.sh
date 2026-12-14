#!/bin/bash
# Fresh Debian 13 amd64 host. Never adopt an existing cluster.
set -euo pipefail
cd -- "$(dirname -- "$0")"
[[ $EUID == 0 && $(dpkg --print-architecture) == amd64 ]] || { echo 'Requires root on amd64' >&2; exit 1; }
for path in /etc/openlastro /etc/postgresql/17/openlastro /var/lib/postgresql/17/openlastro \
    /usr/local/bin/openlastro-{cli,server} /etc/systemd/system/openlastro.service; do
    [[ ! -e $path ]] || { echo "Refusing to replace $path" >&2; exit 1; }
done
if id openlastro >/dev/null 2>&1; then echo 'Account already exists' >&2; exit 1; fi
[[ -x /usr/lib/postgresql/17/bin/postgres ]] || { echo 'Install postgresql-17 first' >&2; exit 1; }
python3 - <<'PY'
import socket
for port in (8787, 56438):
    with socket.socket() as s:
        s.bind(("127.0.0.1", port))
PY
install -m 755 openlastro-cli openlastro-server /usr/local/bin/
useradd --system --user-group --no-create-home --shell /usr/sbin/nologin openlastro
install -d -m 700 /etc/openlastro
install -m 644 openlastro.service /etc/systemd/system/openlastro.service
pg_createcluster 17 openlastro -p 56438 --locale=C -e UTF8 -- --auth-host=scram-sha-256 --auth-local=peer
echo "listen_addresses = '127.0.0.1'" >> /etc/postgresql/17/openlastro/postgresql.conf
pg_ctlcluster 17 openlastro start
umask 077
catalog=$(openssl rand -hex 32)
runtime=$(openssl rand -hex 32)
ddl=$(openssl rand -hex 32)
data=$(openssl rand -hex 32)
cat > /etc/openlastro/server.env <<EOF
OL_RUNTIME_URL=postgresql://olruntime:$runtime@127.0.0.1:56438/catalog
OL_DEST_FINANCE=postgresql://olddl:$ddl@127.0.0.1:56438/finance
OL_DEST_CONTRACTS=postgresql://olddl:$ddl@127.0.0.1:56438/contracts
OL_DATA_FINANCE=postgresql://oldata:$data@127.0.0.1:56438/finance
OL_DATA_CONTRACTS=postgresql://oldata:$data@127.0.0.1:56438/contracts
EOF
runuser -u postgres -- psql -X -p 56438 -v ON_ERROR_STOP=1 -d postgres <<EOF
CREATE ROLE olowner LOGIN PASSWORD '$catalog';
CREATE ROLE olruntime LOGIN PASSWORD '$runtime';
CREATE ROLE olddl LOGIN PASSWORD '$ddl';
CREATE ROLE oldata LOGIN PASSWORD '$data';
CREATE DATABASE catalog OWNER olowner;
CREATE DATABASE finance OWNER olddl;
CREATE DATABASE contracts OWNER olddl;
REVOKE CONNECT ON DATABASE catalog,finance,contracts FROM PUBLIC;
GRANT CONNECT ON DATABASE catalog TO olowner,olruntime;
GRANT CONNECT ON DATABASE finance,contracts TO olddl,oldata;
EOF
OL_BOOTSTRAP_URL="postgresql://olowner:$catalog@127.0.0.1:56438/catalog" \
    /usr/local/bin/openlastro-cli init pilot owner > /etc/openlastro/owner.token
PGPASSWORD="$catalog" psql -X -h 127.0.0.1 -p 56438 -U olowner -d catalog -v runtime=olruntime -f runtime.sql
runuser -u postgres -- psql -X -p 56438 -d postgres -v ON_ERROR_STOP=1 -c 'ALTER ROLE olowner NOLOGIN'
if [[ -d /run/systemd/system ]]; then
    systemctl daemon-reload
    systemctl enable --now openlastro
    curl --retry 10 --retry-connrefused --retry-delay 1 -fsS http://127.0.0.1:8787/ready
fi
echo 'Installed. Protect /etc/openlastro/owner.token and /etc/openlastro/server.env.'
