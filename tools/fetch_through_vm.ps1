# Fetch the crate files this machine's network refuses, in the owner's Hyper-V VM
# (CLAUDE.md section 3: "if cannot get a file due to organisation url block use
# hyper v vm"), then take the plan tools/update_crates.py --apply left.
#
# Run from the checkout's root; started without administrator rights it asks
# for them (UAC) itself:
#
#     powershell -ExecutionPolicy Bypass -File tools\fetch_through_vm.ps1
#
# It uses the VM's credentials saved encrypted in %USERPROFILE%\.katana\vm_credential.xml
# (asking for them when there is none), downloads
# each file of build\crates_to_fetch.json inside the VM, copies it back, checks
# its SHA-256 against Cargo.lock's checksum - a file that does not match is
# deleted, never used - and puts it in cargo's cache. Then
# `python tools/update_crates.py --finish` takes the planned Cargo.lock.
param(
    [string]$VMName = "Windows 11 dev environment"
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$log = Join-Path $root "build\fetch_through_vm.log"
# PowerShell Direct needs an administrator: started without one, the script
# runs itself again elevated (the UAC prompt is the owner's to accept) and
# waits, its lines in build\fetch_through_vm.log for whoever started it.
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    Remove-Item $log -ErrorAction SilentlyContinue
    $child = Start-Process powershell -Verb RunAs -Wait -PassThru -ArgumentList @(
        "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
        "& '$PSCommandPath' -VMName '$VMName' *>&1 | Tee-Object -FilePath '$log'; exit `$LASTEXITCODE")
    if (Test-Path $log) { Get-Content $log }
    exit $child.ExitCode
}
$list = Join-Path $root "build\crates_to_fetch.json"
if (-not (Test-Path $list)) {
    Write-Host "nothing to fetch: run python tools/update_crates.py --apply first"
    exit 1
}
$plan = Get-Content $list -Raw | ConvertFrom-Json
$files = @($plan.files)
Write-Host "== $($files.Count) file(s) to fetch in the VM '$VMName'"

# The VM's credentials as the owner saved them (2026-12-09), encrypted with
# Windows' DPAPI for this account on this machine, outside the repository:
#   Get-Credential | Export-Clixml $env:USERPROFILE\.katana\vm_credential.xml
# Without that file, the owner is asked.
$saved = Join-Path $env:USERPROFILE ".katana\vm_credential.xml"
if (Test-Path $saved) {
    $credential = Import-Clixml $saved
} else {
    $credential = Get-Credential -Message "The VM '$VMName'"
}
$session = New-PSSession -VMName $VMName -Credential $credential
try {
    $remote = Invoke-Command -Session $session -ScriptBlock {
        $folder = Join-Path $env:TEMP "katana_crates"
        New-Item -ItemType Directory -Force -Path $folder | Out-Null
        $folder
    }
    $bad = @()
    foreach ($entry in $files) {
        $inside = "$remote\$($entry.file)"
        Invoke-Command -Session $session -ArgumentList $entry.url, $inside -ScriptBlock {
            param($url, $out)
            [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
            Invoke-WebRequest -Uri $url -OutFile $out -UseBasicParsing -UserAgent "katana-build-update-crates"
        }
        $here = Join-Path $env:TEMP $entry.file
        Copy-Item -FromSession $session -Path $inside -Destination $here -Force
        $hash = (Get-FileHash -Algorithm SHA256 $here).Hash.ToLowerInvariant()
        if ($hash -ne $entry.sha256) {
            Remove-Item $here -Force
            $bad += $entry.file
            Write-Host "   refused $($entry.file): its SHA-256 is not Cargo.lock's"
            continue
        }
        Move-Item -Force $here (Join-Path $entry.destination $entry.file)
        Write-Host "   $($entry.file)"
    }
    Invoke-Command -Session $session -ArgumentList $remote -ScriptBlock {
        param($folder) Remove-Item -Recurse -Force $folder
    }
} finally {
    Remove-PSSession $session
}
if ($bad.Count -gt 0) {
    Write-Host "== $($bad.Count) file(s) did not match: Cargo.lock is left as it was"
    exit 1
}
python (Join-Path $root "tools\update_crates.py") --finish
exit $LASTEXITCODE
