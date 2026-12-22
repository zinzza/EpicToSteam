#requires -Version 7.3
[CmdletBinding()]
param(
    [switch]$Publish,
    [switch]$IncludeVideo
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$repo = 'zinzza/EpicToSteam'
$target = 'x86_64-pc-windows-msvc'
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
$oldTarget = $env:CARGO_TARGET_DIR
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $package = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages[0]
    $version = [version]$package.version
    $tag = if ($version.Build -eq 0) { "v$($version.Major).$($version.Minor)" } else { "v$version" }
    $dest = Join-Path $PWD 'dist'
    $exe = Join-Path $dest 'EpicToSteam.exe'
    $sums = Join-Path $dest 'SHA256SUMS.txt'
    $assets = @($exe)
    if ($IncludeVideo) {
        $video = Join-Path $dest 'EpicToSteam-15s.mp4'
        if ((Get-Item -LiteralPath $video).Length -eq 0) { throw 'Empty video' }
        $assets += $video
        $poster = Join-Path $dest "EpicToSteam-preview.jpg"
        if ((Get-Item -LiteralPath $poster).Length -eq 0) { throw "Empty preview" }
        $assets += $poster
    }
    if ($Publish) {
        $head = git rev-parse HEAD
        if ((git branch --show-current) -ne 'main' -or (git status --porcelain)) {
            throw 'Publish from a clean main branch.'
        }
        $remoteHead = gh api "repos/$repo/commits/main" --jq .sha
        if ($head -ne $remoteHead) { throw 'Push main before publishing.' }
        if (git ls-remote --tags "https://github.com/$repo.git" "refs/tags/$tag") {
            throw "Tag $tag exists. Update Cargo.toml and Cargo.lock first."
        }
        $notes = "docs/releases/$tag.md"
        if (!(Test-Path -LiteralPath $notes -PathType Leaf)) { throw "Missing $notes" }
    }
    $env:CARGO_TARGET_DIR = Join-Path $PWD 'target'
    cargo fmt --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    $env:CARGO_ENCODED_RUSTFLAGS = @('-C','target-feature=+crt-static',"--remap-path-prefix=$env:USERPROFILE=/build") -join [char]31
    cargo build --release --locked --target $target
    $binary = Get-Item "target/$target/release/EpicToSteam.exe"
    if ($binary.VersionInfo.ProductVersion -ne $package.version) { throw 'Version mismatch' }
    $bytes = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($binary.FullName))
    if ($bytes -match '(VCRUNTIME|MSVCP)14[0-9].*?\.dll') { throw 'Unexpected Visual C++ runtime dependency.' }
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    Copy-Item -LiteralPath $binary.FullName -Destination $exe -Force
    $lines = foreach ($path in $assets) {
        $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $(Split-Path -Leaf $path)"
    }
    Set-Content -LiteralPath $sums -Value $lines -Encoding ascii
    Write-Host "Prepared $tag in $dest"
    if (!$Publish) { return }
    if ((git status --porcelain) -or (git rev-parse HEAD) -ne $head) { throw 'Working tree changed.' }
    gh release create $tag --repo $repo --target $head --title "EpicToSteam $tag" --notes-file $notes --latest @assets $sums
    foreach ($path in ($assets + @($sums))) {
        $name = Split-Path -Leaf $path
        $url = "https://github.com/$repo/releases/download/$tag/$name"
        $temp = New-TemporaryFile
        try {
            Invoke-WebRequest -Uri $url -OutFile $temp.FullName -MaximumRetryCount 3 -RetryIntervalSec 3
            if ((Get-FileHash $temp.FullName).Hash -ne (Get-FileHash $path).Hash) {
                throw "Download checksum mismatch: $name"
            }
            Write-Host "Verified $url"
        } finally { Remove-Item -LiteralPath $temp.FullName }
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    $env:CARGO_TARGET_DIR = $oldTarget
    Pop-Location
}
