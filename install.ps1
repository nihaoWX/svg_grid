# install.ps1 - network installer for the prebuilt svg_grid.exe (Windows x86_64).
#
#   irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1 | iex
#   powershell -ExecutionPolicy Bypass -File install.ps1 [-Prefix <dir>] [-Version <vX.Y.Z>]
#
# Downloads the fixed-name release asset (svg_grid-x86_64-windows.zip), verifies its SHA256
# against SHA256SUMS, and installs the single svg_grid.exe. It also installs the two default
# style prompts (assembly and draw) into %USERPROFILE%\svg_grid\style\ (HOME first when
# set, like home.rs). It installs the binary and default styles ONLY: no fixtures, no fonts
# (Arial / Times New Roman are proprietary), and no agent skill (the skill lives in the
# repository at docs/general-figure-guide/). For fixtures and fonts install from source, or
# follow docs/install-windows.md.
[CmdletBinding()]
param(
    [string]$Prefix = "",
    [string]$Version = "",
    [switch]$DryRun,
    [switch]$Check,
    [switch]$Help
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$script:InvokedFromFile = -not [string]::IsNullOrEmpty($MyInvocation.MyCommand.Path)

function Finish([int]$Code) {
    if ($script:InvokedFromFile) { exit $Code }
    if ($Code -ne 0) { throw "svg_grid installer finished with exit code $Code" }
}

function Fail([string]$Message, [string]$Fix) {
    Write-Error ("install.ps1: {0}`nFix: {1}" -f $Message, $Fix) -ErrorAction Stop
}

function Show-Usage {
    @'
usage: install.ps1 [-Prefix <dir>] [-Version <vX.Y.Z>] [-DryRun] [-Check] [-Help]

Install the prebuilt svg_grid.exe from a GitHub release and the two default style prompts
(assembly and draw) from the main branch. The binary is copied into <Prefix> (default:
%LOCALAPPDATA%\Programs\svg_grid) and that directory is added to the user PATH. The styles
go to <home>\svg_grid\style\{assembly,draw}\default.md (<home> is $env:HOME when set,
else %USERPROFILE%). This installer installs the binary and default styles ONLY: it does
NOT install fixtures, fonts, or the agent skill.

  -Prefix <dir>   where svg_grid.exe goes (default: %LOCALAPPDATA%\Programs\svg_grid)
  -Version <tag>  install a specific release (vX.Y.Z; a missing leading v is added)
  -DryRun         print the download URLs and destinations; write and download nothing
  -Check          read-only: compare the installed binary with the latest release and
                  check that both default style files exist; exit 0 if current, 2 if
                  absent, stale or styles missing, 1 on a hard error
  -Help           print this text and exit 0

The agent skill is not shipped in the release. It lives in the repository at
docs/general-figure-guide/; see the "agent prompt" section of README.md.
'@
}

if ($Help) { Show-Usage; Finish 0; return }

$Repo = 'nihaoWX/svg_grid'
$Asset = 'svg_grid-x86_64-windows.zip'
$Api = "https://api.github.com/repos/$Repo/releases/latest"
$Raw = "https://raw.githubusercontent.com/$Repo/main"
$StyleAssemblyUrl = "$Raw/docs/plot-style-examples/style1/default-assembly.md"
$StyleDrawUrl = "$Raw/docs/plot-style-examples/style1/default-draw.md"

if ([string]::IsNullOrWhiteSpace($Prefix)) {
    $base = [Environment]::GetFolderPath('LocalApplicationData')
    if ([string]::IsNullOrWhiteSpace($base)) { $base = $env:LOCALAPPDATA }
    $Prefix = Join-Path $base 'Programs\svg_grid'
}
$Prefix = [System.IO.Path]::GetFullPath($Prefix)
if (-not [string]::IsNullOrWhiteSpace($Version) -and $Version -notmatch '^v') {
    $Version = "v$Version"
}

if (-not [string]::IsNullOrWhiteSpace($env:HOME)) {
    $HomeBase = $env:HOME
} else {
    $HomeBase = $env:USERPROFILE
}
if ([string]::IsNullOrWhiteSpace($HomeBase)) {
    Fail 'HOME and USERPROFILE are not set, so the default styles cannot be installed' 'set USERPROFILE (Windows normally sets it) or HOME, then re-run install.ps1'
}
$StyleRoot = Join-Path $HomeBase 'svg_grid\style'
$StyleAssemblyDst = Join-Path $StyleRoot 'assembly\default.md'
$StyleDrawDst = Join-Path $StyleRoot 'draw\default.md'

function Get-StyleProblem([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return 'missing' }
    $info = Get-Item -LiteralPath $Path
    if ($info.Length -eq 0) { return 'empty' }
    $lines = @(Get-Content -LiteralPath $Path)
    if ($lines.Count -eq 0 -or $lines[0].TrimEnd("`r") -ne '---') { return 'invalid frontmatter (first line must be ---)' }
    $name = $null
    $description = $null
    $closed = $false
    for ($i = 1; $i -lt $lines.Count; $i++) {
        $line = $lines[$i].TrimEnd("`r")
        if ($line -eq '---') { $closed = $true; break }
        $pos = $line.IndexOf(':')
        if ($pos -lt 0) { continue }
        $key = $line.Substring(0, $pos).Trim()
        $value = $line.Substring($pos + 1).Trim()
        if ($key -eq 'name') { $name = $value }
        if ($key -eq 'description') { $description = $value }
    }
    if (-not $closed) { return 'invalid frontmatter (no closing --- line)' }
    if ([string]::IsNullOrEmpty($name)) { return 'invalid frontmatter (missing or empty name:)' }
    if ([string]::IsNullOrEmpty($description)) { return 'invalid frontmatter (missing or empty description:)' }
    return ''
}

function Install-StyleFile([string]$Source, [string]$Destination) {
    $dir = Split-Path -Parent $Destination
    try {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    } catch {
        Fail "cannot create the style directory $dir ($($_.Exception.Message))" 'check that the data root is writable'
    }
    $tmp = "$Destination.tmp.$PID"
    try {
        Copy-Item -LiteralPath $Source -Destination $tmp -Force
        Move-Item -LiteralPath $tmp -Destination $Destination -Force
    } catch {
        Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        Fail "cannot install the default style into $Destination ($($_.Exception.Message))" 'check that the style directory is writable; existing style files are left intact'
    }
}

if ($env:OS -ne 'Windows_NT') {
    Fail "this installer targets Windows (detected '$($env:OS)')" 'on Linux or macOS use install.sh, or install from source'
}
if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    Fail "Windows $($env:PROCESSOR_ARCHITECTURE) is not yet supported (only x86_64 builds are published)" 'download the source and run scripts/install-from-source.sh, or use an x86_64 machine'
}

if ($Version) {
    $DownloadBase = "https://github.com/$Repo/releases/download/$Version"
} else {
    $DownloadBase = "https://github.com/$Repo/releases/latest/download"
}

if ($DryRun) {
    Write-Host 'dry-run: no files will be written'
    Write-Host "dry-run: asset      $DownloadBase/$Asset"
    Write-Host "dry-run: checksums  $DownloadBase/SHA256SUMS"
    Write-Host "dry-run: binary     $(Join-Path $Prefix 'svg_grid.exe')"
    Write-Host "dry-run: style      $StyleAssemblyDst <- $StyleAssemblyUrl"
    Write-Host "dry-run: style      $StyleDrawDst <- $StyleDrawUrl"
    Write-Host 'dry-run: note       binary + default styles only; fixtures, fonts and the skill are not installed'
    Finish 0
    return
}

[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

function Get-LatestTag {
    try {
        $release = Invoke-RestMethod -Uri $Api -Headers @{ 'User-Agent' = 'svg_grid-installer' }
    } catch {
        Fail "cannot determine the latest release from GitHub ($($_.Exception.Message))" 'check your network connection, then re-run: install.ps1 -Check'
    }
    if ([string]::IsNullOrWhiteSpace($release.tag_name)) {
        Fail 'GitHub returned no tag for the latest release' 'try again later, or pass -Version <vX.Y.Z>'
    }
    return [string]$release.tag_name
}

function Get-InstalledVersion([string]$Exe) {
    try {
        $line = (& $Exe --version 2>$null | Out-String).Trim()
    } catch {
        Fail "the installed binary does not run: $Exe" 'delete it and re-run the installer'
    }
    if ($line -match '^svg_grid\s+(\S+)$') { return $Matches[1] }
    Fail "the installed binary printed an unexpected version line: '$line'" 'delete it and re-run the installer'
}

function Get-UserPathRaw {
    # Read the registry value as-is. Registry.GetValue and Get-ItemProperty expand
    # REG_EXPAND_SZ by default, and writing that expanded string back would freeze
    # other installers' %USERPROFILE%/%LOCALAPPDATA% entries into absolute paths.
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
    if ($null -eq $key) { return '' }
    try {
        $value = $key.GetValue('Path', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    } finally {
        $key.Dispose()
    }
    if ($null -eq $value) { return '' }
    return [string]$value
}

function Get-UserPathKind {
    # Preserve REG_SZ vs REG_EXPAND_SZ. SetEnvironmentVariable always writes REG_SZ,
    # silently breaking expansion of %VAR% in the rest of the user's PATH.
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
    if ($null -eq $key) { return [Microsoft.Win32.RegistryValueKind]::ExpandString }
    try {
        return $key.GetValueKind('Path')
    } catch {
        return [Microsoft.Win32.RegistryValueKind]::ExpandString
    } finally {
        $key.Dispose()
    }
}

function Test-OnPath([string]$Dir) {
    $want = $Dir.TrimEnd('\')
    # Check the live process PATH and the persistent user PATH: right after an install
    # the current process still has the old PATH, but a new terminal would see the new one.
    foreach ($pathList in @($env:PATH, (Get-UserPathRaw))) {
        foreach ($entry in ($pathList -split ';')) {
            if ([string]::IsNullOrWhiteSpace($entry)) { continue }
            $expanded = [Environment]::ExpandEnvironmentVariables($entry).TrimEnd('\')
            if ($expanded -ieq $want) { return $true }
        }
    }
    return $false
}

# --- --check: compare the installed binary with the latest release ------------------
if ($Check) {
    $stylesOk = $true
    foreach ($pair in @(@('assembly', $StyleAssemblyDst), @('draw', $StyleDrawDst))) {
        $issue = Get-StyleProblem $pair[1]
        if ($issue) {
            $stylesOk = $false
            Write-Host "styles:    default $($pair[0]) style $issue at $($pair[1])"
        }
    }
    if ($stylesOk) {
        Write-Host "styles:    default styles present ($StyleAssemblyDst, $StyleDrawDst)"
    }
    $exe = Join-Path $Prefix 'svg_grid.exe'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
        Write-Host "binary: absent ($exe)"
        Write-Host 'latest: not checked (no installed binary)'
        Write-Host 'Fix: install it with: irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1 | iex' -ForegroundColor Yellow
        Finish 2
        return
    }
    $installed = Get-InstalledVersion $exe
    $latestTag = Get-LatestTag
    $latest = $latestTag -replace '^v', ''
    Write-Host "installed: svg_grid $installed ($exe)"
    Write-Host "latest:    $latestTag"
    if (Test-OnPath $Prefix) {
        Write-Host "PATH:      $Prefix is on PATH"
    } else {
        Write-Host "PATH:      $Prefix is not on PATH (informational; open a new terminal or add it manually)"
    }
    if ($installed -eq $latest -and $stylesOk) {
        Write-Host 'status:    up to date'
        Finish 0
        return
    }
    if ($installed -eq $latest) {
        Write-Host 'status:    binary up to date, but default styles are missing or invalid'
    } else {
        Write-Host "status:    not up to date ($installed installed, $latest available)"
    }
    Write-Host 'Fix: re-run the installer: irm https://raw.githubusercontent.com/nihaoWX/svg_grid/main/install.ps1 | iex' -ForegroundColor Yellow
    Finish 2
    return
}

# --- download, verify, extract, install ----------------------------------------------
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("svg_grid-install-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null
try {
    $zip = Join-Path $tmp $Asset
    $sums = Join-Path $tmp 'SHA256SUMS'
    foreach ($pair in @(@($Asset, $zip), @('SHA256SUMS', $sums))) {
        $url = "$DownloadBase/$($pair[0])"
        try {
            Invoke-WebRequest -Uri $url -OutFile $pair[1] -UseBasicParsing
        } catch {
            Fail "download failed: $url ($($_.Exception.Message))" 'check your network connection, then re-run (or pass -Version <vX.Y.Z>)'
        }
    }

    $expected = $null
    foreach ($line in Get-Content -LiteralPath $sums) {
        $parts = $line.Trim() -split '\s+'
        if ($parts.Count -ge 2 -and $parts[1].TrimStart('*') -eq $Asset) {
            $expected = $parts[0].ToLowerInvariant()
            break
        }
    }
    if (-not $expected) {
        Fail "SHA256SUMS has no entry for $Asset" "the release is incomplete; download the asset manually from https://github.com/$Repo/releases"
    }
    $actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        Fail "SHA256 mismatch for $Asset (expected $expected, got $actual) - nothing was installed" 're-download; if it persists the release asset itself is corrupt'
    }

    $extract = Join-Path $tmp 'extract'
    try {
        Expand-Archive -LiteralPath $zip -DestinationPath $extract -Force
    } catch {
        Fail "cannot extract $Asset ($($_.Exception.Message))" 're-download the asset; if it persists the release zip is corrupt'
    }
    $staged = Join-Path $extract 'svg_grid.exe'
    if (-not (Test-Path -LiteralPath $staged -PathType Leaf)) {
        Fail "the archive has no svg_grid.exe" "download the asset manually from https://github.com/$Repo/releases and inspect it"
    }

    $styleStageAssembly = Join-Path $tmp 'default-assembly.md'
    $styleStageDraw = Join-Path $tmp 'default-draw.md'
    foreach ($pair in @(@($StyleAssemblyUrl, $styleStageAssembly), @($StyleDrawUrl, $styleStageDraw))) {
        try {
            Invoke-WebRequest -Uri $pair[0] -OutFile $pair[1] -UseBasicParsing
        } catch {
            Fail "download failed: $($pair[0]) ($($_.Exception.Message))" 'check your network connection, then re-run the installer (nothing was installed)'
        }
    }
    foreach ($pair in @(@('assembly', $styleStageAssembly), @('draw', $styleStageDraw))) {
        $issue = Get-StyleProblem $pair[1]
        if ($issue) {
            Fail "downloaded default $($pair[0]) style is $issue" 'check your network connection, then re-run the installer (nothing was installed)'
        }
    }

    try {
        New-Item -ItemType Directory -Path $Prefix -Force | Out-Null
        Copy-Item -LiteralPath $staged -Destination (Join-Path $Prefix 'svg_grid.exe') -Force
    } catch {
        Fail "cannot install svg_grid.exe into $Prefix ($($_.Exception.Message))" 'check that the directory is writable and that no svg_grid.exe is running'
    }
    Install-StyleFile $styleStageAssembly $StyleAssemblyDst
    Install-StyleFile $styleStageDraw $StyleDrawDst
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

$exe = Join-Path $Prefix 'svg_grid.exe'
try {
    $installedLine = (& $exe --version | Out-String).Trim()
} catch {
    Fail "the installed binary does not run: $exe" "check it with: & '$exe' --version"
}
if ($LASTEXITCODE -ne 0 -or -not $installedLine) {
    Fail "the installed binary does not run: $exe" "check it with: & '$exe' --version"
}

$userPath = Get-UserPathRaw
$entries = @($userPath -split ';' | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
$onPath = $false
foreach ($entry in $entries) {
    # Expand %VAR% so a PATH entry written as %LOCALAPPDATA%\... still counts as this
    # directory; otherwise every re-run would append a duplicate expanded entry.
    $expanded = [Environment]::ExpandEnvironmentVariables($entry).TrimEnd('\')
    if ($expanded -ieq $Prefix.TrimEnd('\')) { $onPath = $true; break }
}
if (-not $onPath) {
    $newPath = (@($entries) + $Prefix) -join ';'
    try {
        $kind = Get-UserPathKind
        [Microsoft.Win32.Registry]::SetValue('HKEY_CURRENT_USER\Environment', 'Path', $newPath, $kind)
        Write-Host "PATH: added $Prefix to the user PATH (open a new terminal to use it)"
    } catch {
        Write-Warning "could not update the user PATH; add $Prefix manually"
    }
} else {
    Write-Host "PATH: $Prefix is already on the user PATH"
}

Write-Host $installedLine
Write-Host "installed: $exe"
Write-Host "styles: $StyleAssemblyDst and $StyleDrawDst"
Write-Host 'note: this installer installs the svg_grid binary and the two default styles only.'
Write-Host 'note: the agent skill is NOT in the release; it lives at docs/general-figure-guide/ in the repository.'
Write-Host 'note: see the "agent prompt" section of README.md before producing figures.'
Write-Host 'note: fixtures and fonts are NOT installed (Arial / Times New Roman are proprietary).'
Write-Host 'note: for fixtures and fonts, see docs/install-windows.md.'
Finish 0
