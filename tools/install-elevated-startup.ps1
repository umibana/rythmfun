$ErrorActionPreference = 'Stop'
$taskName = 'RythmFun - Inicio elevado'
$exePath = 'C:\Users\Lost\Documents\rythmfun-main\target\release\rythmfunlauncher.exe'
$prefsPath = 'C:\Users\Lost\AppData\Roaming\com.hans.rythmfunlauncher\prefs.json'
$resultPath = 'C:\Users\Lost\Documents\rythmfun-main\tools\elevated-startup-result.json'
try {
    if (-not (Test-Path -LiteralPath $exePath)) { throw 'No se encontro el ejecutable de Rhythm Fun.' }
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principalCheck = [Security.Principal.WindowsPrincipal]::new($identity)
    if (-not $principalCheck.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'La instalacion requiere una consola elevada.' }
    $userId = 'Lost'
    $userSid = ([Security.Principal.NTAccount]::new($env:COMPUTERNAME, $userId)).Translate([Security.Principal.SecurityIdentifier]).Value
    $oldTask = Get-ScheduledTask -TaskName $taskName -ErrorAction SilentlyContinue
    if ($oldTask) { Export-ScheduledTask -TaskName $taskName | Set-Content -LiteralPath ($resultPath + '.task-backup.xml') -Encoding Unicode }
    $action = New-ScheduledTaskAction -Execute $exePath -WorkingDirectory (Split-Path $exePath)
    $trigger = New-ScheduledTaskTrigger -AtLogOn -User $userSid
    $trigger.Delay = 'PT10S'
    $principal = New-ScheduledTaskPrincipal -UserId $userSid -LogonType Interactive -RunLevel Highest
    $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew
    $task = New-ScheduledTask -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Description 'Inicia Rythm Fun al entrar Lost a Windows, con permisos elevados para lanzar y cerrar juegos desde el control.'
    $null = Register-ScheduledTask -TaskName $taskName -InputObject $task -Force
    Copy-Item -LiteralPath $prefsPath -Destination ($prefsPath + '.before-elevated-startup-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    $prefs = Get-Content -LiteralPath $prefsPath -Raw | ConvertFrom-Json
    $prefs.autostart = $false
    [IO.File]::WriteAllText($prefsPath, ($prefs | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    $runPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    $run = Get-ItemProperty -LiteralPath $runPath -ErrorAction SilentlyContinue
    if ($run) {
        foreach ($property in $run.PSObject.Properties) {
            if ($property.Name -notmatch '^PS' -and ($property.Name -match 'rythm|rhythm' -or [string]$property.Value -match 'rythmfunlauncher\.exe')) {
                @{name=$property.Name;value=$property.Value} | ConvertTo-Json | Add-Content -LiteralPath ($resultPath + '.run-backup.json')
                Remove-ItemProperty -LiteralPath $runPath -Name $property.Name
            }
        }
    }
    $verified = Get-ScheduledTask -TaskName $taskName
    if ($verified.Principal.RunLevel -ne 'Highest' -or $verified.Principal.LogonType -ne 'Interactive' -or $verified.Actions.Execute -ne $exePath -or $verified.State -eq 'Disabled') { throw 'La tarea no paso la verificacion.' }
    [ordered]@{success=$true;task=$taskName;state=[string]$verified.State;runLevel=[string]$verified.Principal.RunLevel;logonType=[string]$verified.Principal.LogonType;executable=$verified.Actions.Execute;delay=$verified.Triggers.Delay;normalAutostartDisabled=$true;loginExecutionTested=$false} | ConvertTo-Json | Set-Content -LiteralPath $resultPath -Encoding UTF8
} catch {
    @{success=$false;error=$_.Exception.Message} | ConvertTo-Json | Set-Content -LiteralPath $resultPath -Encoding UTF8
    throw
}
