param(
    [ValidateSet('original', 'reduced', 'off')][string]$Mode,
    [string]$GameRoot = 'C:\Users\Lost\Documents\Games\CHUNITHM Mate',
    [string]$PythonPath,
    [switch]$PrepareOnly,
    [switch]$Install,
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'
if (!$PythonPath) {
    $bundled = Join-Path $env:USERPROFILE '.cache/codex-runtimes/codex-primary-runtime/dependencies/python/python.exe'
    if (Test-Path -LiteralPath $bundled) { $PythonPath = $bundled }
    else {
        $pythonCommand = Get-Command python -ErrorAction SilentlyContinue
        if ($pythonCommand) { $PythonPath = $pythonCommand.Source }
    }
}
if (!$PythonPath) { throw 'Python 3 is required; pass -PythonPath.' }
if (($PrepareOnly -and ($Install -or $Uninstall -or $Mode)) -or ($Install -and ($Uninstall -or $Mode)) -or ($Uninstall -and $Mode)) {
    throw 'Choose only one action: -PrepareOnly, -Install, -Uninstall, -Mode, or none (apply INI).'
}
$script = Join-Path $PSScriptRoot 'effect_profile.py'
$package = Join-Path $PSScriptRoot 'build/profiles'
if (!(Test-Path -LiteralPath $package) -and !$Uninstall) {
    & $PythonPath $script prepare --game-root $GameRoot --output $package
    if ($LASTEXITCODE -ne 0) { throw 'Could not prepare the particle profiles.' }
}
if (!$PrepareOnly) {
    if ($Install) {
        & $PythonPath $script install --game-root $GameRoot --package $package
    } elseif ($Uninstall) {
        $installedPackage = Join-Path $GameRoot 'bin/chuni-particles/profiles'
        & $PythonPath $script uninstall --game-root $GameRoot --package $installedPackage
    } elseif ($Mode) {
        # A one-time override; the INI is the persistent preference at startup.
        & $PythonPath $script apply --game-root $GameRoot --package $package --mode $Mode
    } else {
        $config = Join-Path $GameRoot 'bin/chuni-particles.ini'
        & $PythonPath $script apply-config --game-root $GameRoot --package $package --config $config
    }
    if ($LASTEXITCODE -ne 0) { throw 'Profile was not applied. Inspect the refusal above.' }
}
