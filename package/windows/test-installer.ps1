# Installs, updates and removes kTool silently, and checks what each step leaves behind.
# Needs an administrator, and a machine that can be thrown away, such as a CI runner.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'

$first = "$env:ProgramFiles\kTool"
$second = 'C:\kTool moved'
$classes = 'HKLM:\SOFTWARE\Classes'
$desktopLink = "$env:PUBLIC\Desktop\kTool.lnk"
$programs = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs"

function Check([bool]$Condition, [string]$What) {
    if (-not $Condition) { throw "Failed: $What" }
    Write-Host "ok: $What"
}
function Run([string]$File, [string]$Arguments) {
    (Start-Process $File -ArgumentList $Arguments -Wait -PassThru).ExitCode
}
function Wait-FileUnlocked([string]$Path, [int]$TimeoutSeconds = 30) {
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        Get-Process -Name ktool, ktool-cli -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        if (-not (Test-Path $Path)) { return $true }
        try {
            $fs = [IO.File]::Open($Path, 'Open', 'ReadWrite', 'None')
            $fs.Close()
            return $true
        } catch {
            Start-Sleep -Milliseconds 500
        }
    }
    return $false
}
function Stop-AppAndWait([string]$Dir) {
    # Wait briefly for explorer.exe to finish spawning ktool.exe after /S /UPDATE.
    $spawnDeadline = (Get-Date).AddSeconds(12)
    $sawProcess = $false
    while ((Get-Date) -lt $spawnDeadline) {
        $procs = Get-Process -Name ktool, ktool-cli -ErrorAction SilentlyContinue
        if ($procs) {
            $sawProcess = $true
            $procs | Stop-Process -Force -ErrorAction SilentlyContinue
            break
        }
        Start-Sleep -Milliseconds 500
    }
    $exeOk = Wait-FileUnlocked "$Dir\ktool.exe" 30
    $cliOk = Wait-FileUnlocked "$Dir\ktool-cli.exe" 30
    Write-Host "info: stopped app in '$Dir' (sawProcess=$sawProcess, exeUnlocked=$exeOk, cliUnlocked=$cliOk)"
    if (-not ($exeOk -and $cliOk)) {
        $left = (Get-Process -Name ktool, ktool-cli -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name):$($_.Id)" }) -join ','
        throw "Failed: files in '$Dir' stayed locked (exeUnlocked=$exeOk, cliUnlocked=$cliOk, running=[$left])"
    }
}
function Check-Exit([string]$File, [string]$Arguments, [int]$Expected, [string]$What) {
    $code = Run $File $Arguments
    Check ($code -eq $Expected) "$What (exit=$code, expected=$Expected)"
}
function RawPath {
    $key = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
    (Get-Item $key).GetValue('Path', '', 'DoNotExpandEnvironmentNames')
}
function UninstallKey {
    # The installer is a 32-bit program.
    Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\kTool' -ErrorAction SilentlyContinue
}
function OpensIpa { (Get-Item "$classes\.ipa" -ErrorAction SilentlyContinue).GetValue('') }

$originalPath = RawPath
New-Item "$classes\.ipa" -Force -Value 'Other.App' | Out-Null

Check ((Run $Setup '/S /PATH=1 /IPA=1') -eq 0) 'installs'
Check (Test-Path "$first\ktool.exe") 'the app is installed'
Check (Test-Path "$first\ktool-cli.exe") 'the command line tool is installed'
Check (Test-Path $desktopLink) 'the desktop shortcut exists by default'
Check (Test-Path "$programs\kTool\kTool.lnk") 'the Start menu shortcut exists'
Check ((RawPath) -eq "$($originalPath.TrimEnd(';'));$first") 'the PATH only gained the folder'
Check ((OpensIpa) -eq 'kTool.ipa') '.ipa files open with the app'
$command = (Get-Item "$classes\kTool.ipa\shell\open\command").GetValue('')
Check ($command -eq "`"$first\ktool.exe`" `"%1`"") 'the open command is quoted'
Check ((UninstallKey).InstallLocation -eq $first) 'the app is listed for removal'

$lock = [IO.File]::Open("$first\ktool.exe", 'Open', 'Read', 'Read')
Check ((Run $Setup '/S') -eq 2) 'refuses to update a running app'
$lock.Close()
Check (Test-Path $desktopLink) 'a refused update changes nothing'

$lock = [IO.File]::Open("$first\ktool.exe", 'Open', 'Read', 'Read')
$update = Start-Process $Setup -ArgumentList '/S /UPDATE' -PassThru
$null = $update.Handle # Without it, the exit code is not available later.
Start-Sleep 5
Check (-not $update.HasExited) 'an update from the app waits until it has quit'
$lock.Close()
Check ($update.WaitForExit(60000) -and $update.ExitCode -eq 0) 'and then continues'
Check (Test-Path $desktopLink) 'and keeps the shortcuts'
# Stop the newly started ktool process and wait until its binaries are unlocked.
Stop-AppAndWait $first

# As if the user had chosen another Start menu folder in the wizard.
Set-ItemProperty (UninstallKey).PSPath StartMenuFolder 'My Tools'
Rename-Item "$programs\kTool" 'My Tools'
Check-Exit $Setup "/S /DESKTOP=0 /D=$second" 0 'updates into another folder'
Check (-not (Test-Path $first)) 'the previous folder is gone'
Check (Test-Path "$second\ktool.exe") 'the app is in the new folder'
Check (-not (Test-Path $desktopLink)) 'the desktop shortcut was turned off'
Check (Test-Path "$programs\My Tools\kTool.lnk") 'the Start menu folder is remembered'
Check (-not (Test-Path "$programs\kTool")) 'there is no second Start menu folder'
Check ((RawPath) -eq "$($originalPath.TrimEnd(';'));$second") 'the PATH choice is remembered and points to the new folder'
Check ((OpensIpa) -eq 'kTool.ipa') 'the association is remembered'

# Ensure ktool is not running and binaries are unlocked before silent uninstall.
Stop-AppAndWait $second

# "_?=" keeps the uninstaller from continuing in a copy of itself.
Check-Exit "$second\Uninstall.exe" "/S _?=$second" 0 'uninstalls'
Check (-not (Test-Path "$second\ktool.exe")) 'the app is gone'
Check (-not (Test-Path "$programs\My Tools")) 'the Start menu folder is gone'
Check ((RawPath) -eq $originalPath.TrimEnd(';')) 'the PATH is as before'
Check ((OpensIpa) -eq 'Other.App') '.ipa files open with the earlier app again'
Check ($null -eq (UninstallKey)) 'the app is no longer listed'
