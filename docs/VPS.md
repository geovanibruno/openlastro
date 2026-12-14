# OpenLastro 0.1.0 pilot on Debian 13

Use a fresh **Debian 13 x86-64 VM** with systemd, an SSH key and at least
2 GB RAM. Start with synthetic records. Keep all original files and an
independent encrypted backup before considering a real pilot. This build
has no upgrade wizard, browser interface, public HTTP listener or remote
MCP endpoint. No data migration is included.

## Home lab shortcut

Use the same package inside a Debian guest on Proxmox. Keep the hypervisor
separate from the application. A starting allocation is 2 virtual CPUs,
4 GB RAM and 32 GB disk. Use a stable private address on your home network.
Access the guest over SSH from your own LAN. No public IP, DNS, router
port forwarding or cloud account is required. Replace HOST in step 3 with
the private address. Keep an independent backup outside that guest.
The guest and host need to run only while the service is needed.
The installer was exercised in Debian CI. Proxmox itself was not tested.

## Optional Google Cloud Free Tier experiment

For a single-user pilot try a standard e2-micro in us-east1, 30 GB of
pd-standard including the boot disk, Debian 13 amd64 and PostgreSQL on
the same VM. Check the [monthly limits](https://cloud.google.com/free)
on your billing account. This smaller machine has 1 GB of memory and
shared CPU. Use the release binaries. Avoid running a second PostgreSQL
cluster if memory is tight. Monitor memory, disk space and network usage.
Do not retain multiple full backups on the boot disk.

Use [IAP SSH](https://docs.cloud.google.com/iap/docs/using-tcp-forwarding)
with a dedicated VPC rule allowing TCP 22 from 35.235.240.0/20 to this
VM only, and remove any broad SSH rule. Keep the API private. Grant only
the necessary IAP and SSH permissions. Use an ephemeral external IPv4 for
installation and maintenance if needed, then remove it after verifying IAP.
Without outbound internet access, package downloads and OS updates need
a separate maintenance plan. IAP handles inbound access only. Avoid
leaving Cloud NAT or external IPv4 enabled when targeting minimal cost.
Check [network pricing](https://cloud.google.com/vpc/network-pricing).
Use billing alerts. Alerts do not enforce a spending cap.

With gcloud and OpenSSH in a Linux client shell, replace the tunnel in
step 3 with the following, substituting the VM name, project and zone.

```bash
gcloud compute ssh VM --project PROJECT --zone us-east1-b --tunnel-through-iap -- -N -L 127.0.0.1:8787:127.0.0.1:8787
```

This is an alternative to a private home VM. The container test limits
the workload to 1 GiB RAM with no swap and 0.25 CPU. It does not model
the VM kernel, background agents, systemd, disk throughput or billing.

## 1. Provision and install

Allow inbound SSH only from trusted clients in the provider firewall.
Leave ports 8787, 5432 and 56438 closed to the internet on IPv4 and IPv6.
Verify the host key through the provider console. Connect using SSH. Run
the following in a root shell on the new host. Use a fresh directory.

```bash
set -e
apt-get update
apt-get install -y postgresql-17 python3 openssl curl ca-certificates
mkdir -m 700 /root/openlastro-0.1.0
cd /root/openlastro-0.1.0
base=https://github.com/geovanibruno/openlastro/releases/download/v0.1.0
file=openlastro-0.1.0-linux-x86_64.tar.gz
curl -fLO "$base/$file"
curl -fLO "$base/SHA256SUMS"
sha256sum --ignore-missing -c SHA256SUMS
tar -xzf "$file"
cd openlastro-0.1.0-linux-x86_64
bash install.sh
systemctl is-active openlastro
curl -fsS http://127.0.0.1:8787/ready
```

Expect active and a true readiness flag. The installer creates a dedicated
PostgreSQL 17 cluster named openlastro on 127.0.0.1 port 56438, separate
catalog, finance and contracts databases, separate database roles, a system
account and a boot-enabled service. Debian may also create its default main
cluster. The installer leaves it alone. Database passwords stay on the VPS.
The owner token is in /etc/openlastro/owner.token, readable by root. Keep
it private. A second install refuses to replace existing files. On failure
inspect the service and logs before retrying. Never initialize over data.

## 2. Verify and create your first system

In a root shell on the VPS run the following once. This creates an empty
finance system. No sample records or imported statements are added.

```bash
export OL_TOKEN=$(cat /etc/openlastro/owner.token)
echo '{}' | openlastro-cli call get_identity
echo '{"name":"finance","destination":"finance","grant_self":"manage_system"}' | openlastro-cli call create_system
echo '{}' | openlastro-cli call list_systems
unset OL_TOKEN
```

For a model example see [finance.json](../examples/finance.json). Pass
its changes and the returned system_id to plan_schema_change and then
system_id and plan_id to apply_schema_change. Use grant_access explicitly
for record operations. See [the public example](../examples/demo.ps1) for
payloads. Do not run the entire disposable demo on this persistent server.

## 3. Use your Windows client when needed

Keep the local demo stopped. In PowerShell replace USER and HOST with
your SSH login and server address. Leave this command running only while
you need access.

```powershell
ssh -N -o ExitOnForwardFailure=yes -L 127.0.0.1:8787:127.0.0.1:8787 USER@HOST
```

In a second window use the existing target/release/openlastro-cli.exe or
extract the Windows ZIP from the [release](https://github.com/geovanibruno/openlastro/releases/tag/v0.1.0).
Compare Get-FileHash -Algorithm SHA256 on the archive with SHA256SUMS.
For a root SSH login use the following from the executable directory.
With a different login use a private secret store or a narrowly authorized
read through sudo. Do not enable root SSH just for this command.

```powershell
Invoke-RestMethod http://127.0.0.1:8787/ready
$env:OL_TOKEN = (ssh root@HOST 'cat /etc/openlastro/owner.token')
'{}' | .\openlastro-cli.exe call list_systems
```

Use the owner only for administration. Create a separate client and grant
only the required access for routine use. Configure a local MCP host to
run the CLI with argument mcp and only its client token in OL_TOKEN.
No PostgreSQL credentials belong on the client. Clear the token with
`$env:OL_TOKEN = $null` and close the tunnel with Ctrl+C. The VPS keeps
running while the PC is off. Local agents stop with the PC.

## 4. Operations and recovery

Use systemctl status openlastro and journalctl -u openlastro on the VPS.
The API listens only on loopback. Inspect /openapi.json through the tunnel.
After credential rotation store the replacement immediately. Rotation
does not update the owner token file automatically.

As root run the following during a maintenance window. Allow space for a
full second copy. This stops the service and its cluster briefly.

```bash
cd /root/openlastro-0.1.0/openlastro-0.1.0-linux-x86_64
bash backup.sh
systemctl is-active openlastro
cd /var/backups/openlastro
sha256sum -c *.sha256
```

The archive includes the entire dedicated cluster and secrets. Encrypt
it before copying it off-host. Keep its checksum and encryption key safe.
Schedule and monitor backups separately. The pilot provides manual backup
only. Keep the original server until you verify recovery.

For a move to Proxmox use a fresh isolated Debian 13 amd64 VM with the
same PostgreSQL major version and compatible locale. Use the same package
and system user. Verify the decrypted archive checksum. Extract into an
empty staging directory and inspect the file list. Restore the dedicated
cluster, configuration and secrets to their original paths on the new VM
with services stopped, matching postgres ownership and restrictive modes.
Never overlay a live cluster. Restore the service unit and executables,
start PostgreSQL and the service privately, verify identity, schema, counts,
history and totals, then change the SSH target. Never accept writes on
both copies. The CI rehearsal exercises data recovery on a second path
inside a container. A full cross-host cutover remains untested.
