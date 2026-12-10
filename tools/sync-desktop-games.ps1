$ErrorActionPreference='Stop'
$root='C:\Users\Lost\Documents\rythmfun-main'
$config=Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'com.hans.rythmfunlauncher'
$path=Join-Path $config 'games.json'
New-Item -ItemType Directory -Path $config -Force | Out-Null
$games=@()
if(Test-Path -LiteralPath $path) {
    Copy-Item -LiteralPath $path -Destination ($path+'.before-yuancon-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))
    foreach($item in (Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json)) { $games += $item }
}
$specs=@(
    @('CHUNITHM MATE','C:\Users\Lost\Documents\Games\CHUNITHM Mate\bin\launch.bat',120,0),
    @('Maimai Circle Plus','C:\Users\Lost\Documents\Games\MAIMAI CIRCLE+\start.bat',60,270),
    @('MajdataPlay','C:\Users\Lost\Documents\Games\MajdataPlay\MajdataPlay.exe',60,270),
    @('SOUND VOLTEX NABLA','C:\Users\Lost\Documents\KFC-2026071400\SOUND VOLTEX NABLA\Jugar-NABLA.cmd',120,90)
)
foreach($spec in $specs) {
    $existing=$games | Where-Object { $_.name -eq $spec[0] -or $_.path -eq $spec[1] -or ($spec[0] -eq 'SOUND VOLTEX NABLA' -and $_.path -like '*KFC-2026071400*') } | Select-Object -First 1
    if($existing) {
        $existing.path=$spec[1]
        $existing.name=$spec[0]
        if($spec[0] -eq 'SOUND VOLTEX NABLA') { $existing.display=[pscustomobject]@{width=1920;height=1080;hz=120;rotation=90} }
    } else {
        $games += [pscustomobject]@{name=$spec[0];path=$spec[1];image='';pre='';post='';aime_path='';display=[pscustomobject]@{width=1920;height=1080;hz=$spec[2];rotation=$spec[3]};controller=$null}
    }
}
[IO.File]::WriteAllText($path, (ConvertTo-Json -InputObject $games -Depth 20), [Text.UTF8Encoding]::new($false))
$prefsPath=Join-Path $config 'prefs.json'
if(Test-Path -LiteralPath $prefsPath) {
    $prefs=Get-Content -LiteralPath $prefsPath -Raw -Encoding UTF8 | ConvertFrom-Json
    $prefs.autostart=$false
    [IO.File]::WriteAllText($prefsPath, ($prefs|ConvertTo-Json -Depth 20), [Text.UTF8Encoding]::new($false))
}
@{configPath=$path;games=@($games|Select-Object name,path);missingExecutables=@($games|Where-Object {-not(Test-Path -LiteralPath $_.path)}|ForEach-Object name)} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $root 'tools\desktop-config-verification.json') -Encoding UTF8
