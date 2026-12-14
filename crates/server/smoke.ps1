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
    if ($env:OL_DEST_FINANCE -and $env:OL_DEST_CONTRACTS) {
        $systems = "$base/api/v1/systems"
        foreach ($name in 'finance','contracts') {
            $body = @{name=$name;destination=$name;grant_self='manage_system'} | ConvertTo-Json
            $item = Invoke-RestMethod $systems -Method Post -ContentType application/json -Body $body -Headers $headers
            if ((Invoke-RestMethod "$systems/$($item.id)" -Headers $headers).name -ne $name) { throw 'System mismatch' }
        }
        if ((Invoke-RestMethod $systems -Headers $headers).systems.Count -ne 2) { throw 'Missing systems' }
        $plan = Invoke-RestMethod "$systems/$($item.id)/schema/plans" -Method Post -ContentType application/json -Headers $headers -Body '{"changes":[{"create_table":{"name":"contracts","columns":[{"name":"label","type":"text"}]}}]}'
        if ($plan.status -ne 'ready' -or !$plan.plan_id) { throw 'Missing plan' }
        $applied = Invoke-RestMethod "$systems/$($item.id)/schema/plans/$($plan.plan_id)/apply" -Method Post -Headers $headers
        if ($applied.version -ne 1) { throw 'Deployment failed' }
        'System registration passed'
    }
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
