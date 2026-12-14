#!/bin/bash
# Consistent offline copy of the dedicated cluster. Run as root.
set -euo pipefail
[[ $EUID == 0 && -s /etc/openlastro/server.env && -f /var/lib/postgresql/17/openlastro/PG_VERSION ]]
umask 077
install -d -m 700 /var/backups/openlastro
cd /var/backups/openlastro
out="pilot-$(date -u +%Y%m%dT%H%M%SZ).tar.gz"
[[ ! -e $out && ! -e $out.partial ]]
managed=false
if [[ -d /run/systemd/system ]]; then
    systemctl is-active --quiet openlastro
    systemctl stop openlastro
    managed=true
fi
restart() {
    if ! pg_ctlcluster 17 openlastro status >/dev/null; then pg_ctlcluster 17 openlastro start; fi
    if $managed; then systemctl start openlastro; fi
}
trap restart EXIT
pg_ctlcluster 17 openlastro stop
tar -czf "$out.partial" -C / etc/openlastro etc/postgresql/17/openlastro var/lib/postgresql/17/openlastro
mv "$out.partial" "$out"
sha256sum "$out" > "$out.sha256"
echo "$PWD/$out"
