# Run from the repository root against a new, disposable installation.
$ErrorActionPreference = 'Stop'
$base = 'http://127.0.0.1:8787/api/v1'
$cli = (Resolve-Path 'target/debug/openlastro-cli.exe').Path
if (!$env:OL_TOKEN) { throw 'Missing OL_TOKEN' }
$headers = @{Authorization="Bearer $env:OL_TOKEN"}
function Invoke-LocalCall($Name,$Data) {
    $output = ($Data | ConvertTo-Json -Depth 32 -Compress) | & $cli call $Name
    if ($LASTEXITCODE -ne 0) { throw "CLI failed for $Name" }
    return ($output | ConvertFrom-Json)
}
function Start-LocalAdapter($Token) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $cli
    $info.Arguments = 'mcp'
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.EnvironmentVariables.Clear()
    $info.EnvironmentVariables['SystemRoot'] = $env:SystemRoot
    $info.EnvironmentVariables['OL_TOKEN'] = $Token
    $process = [System.Diagnostics.Process]::Start($info)
    return $process
}
function Invoke-Protocol($Process,$Method,$Params) {
    $msg = @{jsonrpc='2.0';id=1;method=$Method;params=$Params} | ConvertTo-Json -Depth 40 -Compress
    $Process.StandardInput.WriteLine($msg)
    $result = $Process.StandardOutput.ReadLine() | ConvertFrom-Json
    if (!$result -or $result.error) { throw "MCP error for $Method" }
    return $result.result
}
function Connect-Adapter($Process) {
    $session = Invoke-Protocol $Process initialize @{protocolVersion='2025-06-18';capabilities=@{};clientInfo=@{name='example';version='1'}}
    if (!$session.serverInfo) { throw 'Initialization failed' }
    $Process.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    $tools = Invoke-Protocol $Process tools/list @{}
    if ($tools.tools.name -notcontains 'query_records') { throw 'Tool discovery failed' }
}
function Invoke-Tool($Process,$Name,$Data,$ExpectedError='') {
    $result = Invoke-Protocol $Process tools/call @{name=$Name;arguments=$Data}
    $value = $result.content[0].text | ConvertFrom-Json
    if ([string]$value.error -ne $ExpectedError) { throw "Unexpected $Name result ($($value.error))" }
    return $value
}
function Stop-Adapter($Process) {
    if ($Process) {
        $Process.StandardInput.Close()
        if (!$Process.WaitForExit(5000)) { $Process.Kill() }
        $Process.Dispose()
    }
}
$admin = Start-LocalAdapter $env:OL_TOKEN
$reader = $null
try {
    Connect-Adapter $admin
    $me = Invoke-LocalCall get_identity @{}
    $who = Invoke-Tool $admin get_identity @{}
    if (!$me.client_id -or $me.client_id -ne $who.client_id) { throw 'Identity mismatch' }
    $caps = Invoke-Tool $admin get_capabilities @{}
    if (!$caps.grants) { throw 'Missing capabilities' }
    $sys = Invoke-Tool $admin create_system @{name='finance';destination='finance';grant_self='manage_system'}
    $id = $sys.id
    $model = Get-Content -Raw "$PSScriptRoot/finance.json" | ConvertFrom-Json
    $plan = Invoke-Tool $admin plan_schema_change @{system_id=$id;changes=$model.changes}
    if ($plan.status -ne 'ready') { throw 'Plan blocked' }
    $version = Invoke-Tool $admin apply_schema_change @{system_id=$id;plan_id=$plan.plan_id}
    if ($version.version -ne 1) { throw 'Deployment failed' }
    $grants = foreach ($op in $model.changes) {
        $t = $op.create_table
        @{name=$t.name;read=@($t.columns.name);write=@($t.columns.name);history=$true}
    }
    $null = Invoke-LocalCall grant_access @{system_id=$id;client_id=$me.client_id;tables=$grants}
    $batch = @(
        @{table='institutions';op='insert';values=@{code='bank';name='Example Bank'}}
        @{table='accounts';op='insert';values=@{code='account';institution='bank'}}
        @{table='categories';op='insert';values=@{code='other';label='Other'}}
        @{table='categories';op='insert';values=@{code='food';label='Food'}}
        @{table='transactions';op='insert';values=@{code='purchase';account='account';amount='14.70';date='2026-12-13'}}
        @{table='classifications';op='insert';values=@{code='choice';purchase='purchase';category='other'}}
    )
    $receipt = Invoke-Tool $admin write_batch @{system_id=$id;key='initial';operations=$batch}
    $record = $receipt.records[5].id
    $invalid = @{table='accounts';op='insert';values=@{code='invalid';institution='missing'}}
    $rejected = Invoke-Protocol $admin tools/call @{name='write_batch';arguments=@{system_id=$id;key='bad';operations=@($invalid)}}
    if (!$rejected.isError -or ($rejected.content[0].text | ConvertFrom-Json).error -ne 'invalid_input') { throw 'Invalid reference accepted' }
    $q = @{system_id=$id;table='transactions';columns=@('code','amount');filter=@{column='code';op='eq';value='purchase'}}
    $rows = Invoke-Tool $admin query_records $q
    if ($rows.rows[0].amount -ne '14.70') { throw 'Amount mismatch' }
    $second = Invoke-LocalCall plan_schema_change @{system_id=$id;changes=@(@{create_table=@{name='notes';columns=@(@{name='label';type='text'})}})}
    $null = Invoke-LocalCall apply_schema_change @{system_id=$id;plan_id=$second.plan_id}
    $update = @{table='classifications';op='update';id=$record;version=1;values=@{category='food'}}
    $null = Invoke-Tool $admin write_batch @{system_id=$id;key='correct';operations=@($update)}
    $history = Invoke-Tool $admin get_record_history @{system_id=$id;table='classifications';id=$record}
    if ($history.events.Count -ne 2 -or $history.events[1].before.category -ne 'other' -or
        $history.events[1].after.category -ne 'food' -or $history.events[1].client_id -ne $me.client_id -or
        $history.events[0].schema_version_id -eq $history.events[1].schema_version_id) { throw 'History mismatch' }
    $limited = Invoke-LocalCall create_client @{name='restricted'}
    $null = Invoke-LocalCall grant_access @{system_id=$id;client_id=$limited.client_id;tables=@(@{name='transactions';read=@('code')})}
    $reader = Start-LocalAdapter $limited.token
    Connect-Adapter $reader
    $null = Invoke-Tool $reader query_records $q not_found
    $null = Invoke-Tool $reader export_schema @{system_id=$id} not_found
    $visible = Invoke-Tool $reader describe_schema @{system_id=$id}
    if ($visible.tables.Count -ne 1 -or $visible.tables[0].columns.Count -ne 1 -or
        $visible.tables[0].columns[0].name -ne 'code') { throw 'Metadata disclosure' }
    $allowed = Invoke-Tool $reader query_records @{system_id=$id;table='transactions';columns=@('code')}
    if ($allowed.rows[0].code -ne 'purchase' -or $allowed.rows[0].amount) { throw 'Field scope mismatch' }
    $restrictedHeaders = @{Authorization="Bearer $($limited.token)"}
    try {
        $null = Invoke-RestMethod "$base/systems/$id/query" -Headers $restrictedHeaders -Method Post -ContentType application/json -Body '{"table":"transactions","columns":["amount"]}'
        throw 'Restricted REST access succeeded'
    } catch { if ([int]$_.Exception.Response.StatusCode -ne 404) { throw } }
    $export = Invoke-Tool $admin export_schema @{system_id=$id}
    $raw = $export | ConvertTo-Json -Depth 40 -Compress
    if ($raw -match '14\.70|Example Bank|credential_id|client_id|_ol_id|secret_hash|connection_ref|[a-f0-9]{8}-[a-f0-9]{4}-') { throw 'Export leaked private data' }
    if ($env:OPENLASTRO_VALIDATOR) {
        $raw | & $env:OPENLASTRO_VALIDATOR examples/validate.py
        if ($LASTEXITCODE -ne 0) { throw 'Contract validation failed' }
    }
    $tables = $export.'x-openlastro'.tables
    if ($tables.Count -ne 6 -or $tables[3].indexes[0].columns[1].direction -ne 'DESC' -or
        $tables[4].relationships[1].target_table -ne 'categories') { throw 'Export mismatch' }
    $resources = Invoke-Protocol $admin resources/list @{}
    $null = Invoke-Protocol $admin resources/read @{uri="openlastro://systems/$id"}
    $business = Invoke-LocalCall create_system @{name='contracts';destination='contracts';grant_self='manage_system'}
    $contractPlan = Invoke-LocalCall plan_schema_change @{system_id=$business.id;changes=@(@{create_table=@{name='contracts';columns=@(@{name='title';type='text'})}})}
    $null = Invoke-LocalCall apply_schema_change @{system_id=$business.id;plan_id=$contractPlan.plan_id}
    $systems = Invoke-Tool $reader list_systems @{}
    if ($systems.systems.Count -ne 1 -or $systems.systems[0].name -ne 'finance') { throw 'System scope mismatch' }
    "Demo passed. Finance $id. Contracts $($business.id). Two versions, two history events, six exported tables."
} finally {
    Stop-Adapter $reader
    Stop-Adapter $admin
}
