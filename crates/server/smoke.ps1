# Requires fresh disposable catalog URLs and a pre-created restricted login.
$ErrorActionPreference = 'Stop'
$token = & target/debug/openlastro-cli init sample owner
if ($LASTEXITCODE -ne 0) { throw 'Bootstrap failed' }
& psql -X -v "runtime=$env:OL_RUNTIME_ROLE" -f crates/postgres/runtime.sql
if ($LASTEXITCODE -ne 0) { throw 'Runtime grants failed' }
$base = 'http://127.0.0.1:8787'
$server = Start-Process target/debug/openlastro-server.exe -WindowStyle Hidden -PassThru
try {
    Start-Sleep -Milliseconds 800
    if ($server.HasExited) { throw 'Server exited' }
    if (!(Invoke-RestMethod "$base/health").ok -or !(Invoke-RestMethod "$base/ready").ready) { throw 'Not ready' }
    $me = "$base/api/v1/me"
    $headers = @{Authorization="Bearer $token"}
    $identity = Invoke-RestMethod $me -Headers $headers
    $caps = Invoke-RestMethod "$me/capabilities" -Headers $headers
    if ($caps.grants[0][1] -ne 'administer') { throw 'Missing grant' }
    $next = (Invoke-RestMethod "$me/rotate" -Method Post -Headers $headers).token
    function Assert-Unauthorized($auth) {
        try { Invoke-RestMethod $me -Headers $auth | Out-Null }
        catch { if ([int]$_.Exception.Response.StatusCode -eq 401) { return }; throw }
        throw 'Unexpected access'
    }
    Assert-Unauthorized $headers
    Assert-Unauthorized @{}
    $headers.Authorization = "Bearer $next"
    if ((Invoke-RestMethod $me -Headers $headers).client_id -ne $identity.client_id) { throw 'Identity changed' }
    if (!(Invoke-RestMethod "$me/revoke" -Method Post -Headers $headers).revoked) { throw 'Revoke failed' }
    Assert-Unauthorized $headers
    'REST smoke passed'
} finally {
    if (!$server.HasExited) { Stop-Process -InputObject $server }
}
