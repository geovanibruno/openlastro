# Dot-source in a fresh Windows PowerShell session from the workspace root.
# Each run creates a private disposable cluster and binds only to loopback.
param([switch]$VerifyOnly, [switch]$Empty)
$ErrorActionPreference = 'Stop'
$tools = Join-Path $env:LOCALAPPDATA 'ol-dev'
$env:Path = "$HOME\.cargo\bin;$tools\pgsql\bin;$tools\mingw64\bin;$env:Path"
foreach ($program in 'cargo','initdb','pg_ctl','psql','createdb') {
    Get-Command $program -ErrorAction Stop | Out-Null
}
if (Test-Path Env:OL_TOKEN) { throw 'Use a new shell without OL_TOKEN.' }
if (Get-ChildItem Env: | Where-Object { $_.Name -match '^(OL_|PG)' }) {
    throw 'Use a clean shell without OL_ or PostgreSQL variables.'
}
cargo build --locked --workspace
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
$sessionName = 'openlastro-' + [guid]::NewGuid().ToString('N')
$demoDirectory = Join-Path ([IO.Path]::GetTempPath()) $sessionName
$null = New-Item -ItemType Directory -Path $demoDirectory
$cluster = Join-Path $demoDirectory 'cluster'
$secretFile = Join-Path $demoDirectory 'init-password'
$ownerPassword = [guid]::NewGuid().ToString('N')
$runtimePassword = [guid]::NewGuid().ToString('N')
$dataPassword = [guid]::NewGuid().ToString('N')
$env:PGPASSWORD = [guid]::NewGuid().ToString('N')
$env:PGHOST = '127.0.0.1'
$env:PGPORT = '56438'
$env:PGUSER = 'fixture'
$env:PGDATABASE = 'postgres'
$demoServer = $null
$started = $false
function Stop-OpenLastroDemo {
    if ($demoServer -and !$demoServer.HasExited) { Stop-Process -InputObject $demoServer }
    if ($started -and (Test-Path -LiteralPath (Join-Path $cluster 'postmaster.pid'))) {
        pg_ctl -D $cluster -m fast -w stop
        if ($LASTEXITCODE -ne 0) { throw 'Could not stop disposable PostgreSQL' }
    }
    $env:OL_TOKEN = $null
    "Stopped. Disposable files remain in $demoDirectory"
}
try {
    Set-Content -LiteralPath $secretFile -Value $env:PGPASSWORD -Encoding Ascii
    initdb -D $cluster -U fixture -A scram-sha-256 --pwfile=$secretFile --locale=C -E UTF8 | Out-Null
    $initStatus = $LASTEXITCODE
    Remove-Item -LiteralPath $secretFile
    if ($initStatus -ne 0) { throw 'initdb failed' }
    pg_ctl -D $cluster -l (Join-Path $demoDirectory 'postgres.log') -o '-h 127.0.0.1 -p 56438' -w start
    if ($LASTEXITCODE -ne 0) { throw 'Cannot start isolated PostgreSQL on 56438' }
    $started = $true
    @"
CREATE ROLE olowner LOGIN PASSWORD '$ownerPassword';
CREATE ROLE olruntime LOGIN PASSWORD '$runtimePassword';
CREATE ROLE oldata LOGIN PASSWORD '$dataPassword';
"@ | psql -X -q -v ON_ERROR_STOP=1
    if ($LASTEXITCODE -ne 0) { throw 'Role setup failed' }
    foreach ($database in 'catalog','finance','contracts') {
        createdb -O olowner $database
        if ($LASTEXITCODE -ne 0) { throw 'Database setup failed' }
    }
    $env:PGUSER = 'olowner'
    $env:PGDATABASE = 'catalog'
    $env:PGPASSWORD = $ownerPassword
    $env:OL_BOOTSTRAP_URL = "postgresql://olowner:${ownerPassword}@127.0.0.1:56438/catalog"
    $firstToken = & target/debug/openlastro-cli init sample owner
    if ($LASTEXITCODE -ne 0) { throw 'Bootstrap failed' }
    psql -X -q -v runtime=olruntime -f crates/postgres/runtime.sql
    if ($LASTEXITCODE -ne 0) { throw 'Runtime grants failed' }
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = (Resolve-Path 'target/debug/openlastro-server.exe').Path
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.EnvironmentVariables.Clear()
    $info.EnvironmentVariables['SystemRoot'] = $env:SystemRoot
    $info.EnvironmentVariables['OL_RUNTIME_URL'] = "postgresql://olruntime:${runtimePassword}@127.0.0.1:56438/catalog"
    foreach ($database in 'finance','contracts') {
        $alias = $database.ToUpperInvariant()
        $info.EnvironmentVariables["OL_DEST_$alias"] = "postgresql://olowner:${ownerPassword}@127.0.0.1:56438/$database"
        $info.EnvironmentVariables["OL_DATA_$alias"] = "postgresql://oldata:${dataPassword}@127.0.0.1:56438/$database"
    }
    $demoServer = [System.Diagnostics.Process]::Start($info)
    $info.EnvironmentVariables.Clear()
    Start-Sleep -Milliseconds 900
    if ($demoServer.HasExited -or !(Invoke-RestMethod http://127.0.0.1:8787/ready).ready) {
        throw 'Server startup failed. Check port 8787.'
    }
    $env:OL_TOKEN = $firstToken
} finally {
    foreach ($key in 'PGHOST','PGPORT','PGUSER','PGPASSWORD','PGDATABASE','OL_BOOTSTRAP_URL') {
        [Environment]::SetEnvironmentVariable($key,$null,'Process')
    }
    $ownerPassword = $runtimePassword = $dataPassword = $firstToken = $null
    if (!$env:OL_TOKEN) { Stop-OpenLastroDemo }
}
try {
    if (!$Empty) { & ./examples/demo.ps1 }
    if (!$VerifyOnly) { 'Ready on http://127.0.0.1:8787. Run Stop-OpenLastroDemo to stop.' }
} finally {
    if ($VerifyOnly) { Stop-OpenLastroDemo }
}
