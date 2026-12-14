# Block 11 local testing guide

Use synthetic data only. This is a development build. Start a fresh installation
for each walkthrough. Existing databases and services are unnecessary.
See [status](STATUS.md) for the tested revision and current limits.

## Start on Windows

Use Windows PowerShell in the workspace root. The tested machine has Git,
Rust 1.90.0 GNU, MinGW-w64 and PostgreSQL 17.6. The helper adds the current
user's Cargo bin directory and the PostgreSQL and MinGW bin directories
under %LOCALAPPDATA%\ol-dev to its process PATH. Other installations can
supply the same tools on PATH. Ports 56438 and 8787 must be free.
Use a fresh shell without PostgreSQL or OpenLastro environment variables.

From the repository root run the following. The second command starts the
demo in the new shell. The leading dot and space keep the stop function
available in that shell.

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -NoExit
. .\examples\local.ps1
```

The helper compiles the locked workspace, initializes a new loopback-only
PostgreSQL cluster in a unique temporary folder and provisions three databases.
It separates the catalog owner, runtime and data logins. It runs
`openlastro-cli init sample owner` once and captures the first bearer token in
OL_TOKEN. Keep it private. The server receives only its runtime and destination
settings. All business operations use public interfaces.

Expect **Demo passed** followed by finance and contracts system IDs,
two versions, two classification events and six exported finance tables.
The server stays available for hands-on use. To start empty instead, use
`. .\examples\local.ps1 -Empty` in a new shell, then run
`& .\examples\demo.ps1` once when ready. To run the checks and shut down
automatically in a separate process use the following.

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File examples/local.ps1 -VerifyOnly
```

## Explore the running installation

Run these commands in the shell that started the demo. The CLI accepts a
single JSON object on stdin. Operation names match [OpenAPI](openapi.json).
The live contract is at http://127.0.0.1:8787/openapi.json.

```powershell
$cli = '.\target\debug\openlastro-cli.exe'
'{}' | & $cli call get_identity
'{}' | & $cli call get_capabilities
$systems = '{}' | & $cli call list_systems | ConvertFrom-Json
$finance = ($systems.systems | Where-Object name -eq 'finance').id
$headers = @{ Authorization = "Bearer $env:OL_TOKEN" }
$base = "http://127.0.0.1:8787/api/v1/systems/$finance"
Invoke-RestMethod "$base/schema" -Headers $headers
$body = '{"table":"transactions","columns":["code","amount"]}'
(Invoke-RestMethod "$base/query" -Method Post -Headers $headers -ContentType application/json -Body $body).rows
$schema = Invoke-RestMethod "$base/schema/export" -Headers $headers
$schema.'x-openlastro'.tables.name
```

The purchase amount is the string `14.70`. The export lists institutions,
accounts, categories, transactions, classifications and notes. The contracts
system has its own table. The restricted client sees only the transaction code
and cannot export the model. The [demonstration](../examples/demo.ps1) also
tests a rejected reference, a versioned classification correction and history.
Use [finance.json](../examples/finance.json) as a template for a new system.
Model creation grants no record permissions. Use grant_access explicitly.

## MCP over stdio

Launch the absolute path to target/debug/openlastro-cli.exe with argument
`mcp` in a local MCP host. Pass OL_TOKEN via the host's private environment.
Do not pass database credentials or use a server shell. The adapter connects
only to http://127.0.0.1:8787, advertises protocol 2025-06-18 and sends one
JSON-RPC message per line. It reserves stdout for protocol traffic.
The demo uses separate adapter processes for the owner and reader.
For a minimal connection check run the following in the client shell.

```powershell
@(
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"local","version":"1"}}}'
  '{"jsonrpc":"2.0","method":"notifications/initialized"}'
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_systems","arguments":{}}}'
) | & $cli mcp
```

Expect two responses. Model resources use openlastro://systems/{system_id}.
Client creation, credential changes and grants are available from REST and CLI.

## Validation and shutdown

The portable document is a JSON Schema Draft 2020-12 object with arrays of
records by table. The x-openlastro annotation carries logical types, checks,
keys, relationships and index order. Database constraints still enforce
cross-row relationships. The schema alone cannot enforce those constraints.
To repeat independent validation, install jsonschema and openapi-spec-validator
in an isolated Python environment and set OPENLASTRO_VALIDATOR to its Python
executable before starting the walkthrough. The [validator](../examples/validate.py)
reads the export from stdin. No export is saved in the repository.

```powershell
Stop-OpenLastroDemo
```

Close the shell to discard any variables containing the token. The helper
prints the exact temporary folder. After verifying shutdown, delete only
that specific openlastro-<random ID> folder under your temporary directory.
Never remove a parent directory or a PostgreSQL installation. If the shell
exits early, use pg_ctl with the exact cluster directory under that folder
and `-m fast -w stop` before cleanup. Keep the test folder if investigating
a failure. A new run always creates a separate installation.

For a manual setup, see [development](DEVELOPMENT.md). The helper is
Windows-specific. The hosted checks and other native platforms are separate
from this local demonstration.
