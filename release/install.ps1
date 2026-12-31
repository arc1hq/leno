# Installs the leno command:  irm https://leno.rs/install.ps1 | iex
# $env:LENO_VERSION = "0.2.0"      install this version instead of the newest
# $env:LENO_INSTALL_DIR = "D:\bin" install here instead of Cargo's bin folder
# Needs no administrator rights and does not edit your PATH.
#
# Running this trusts leno.rs: the keys below come from the same place as the script.
# For independent proof, check the archive with "gh attestation verify".
# Keep this file plain ASCII and working in Windows PowerShell 5.1.

function Install-Leno {
    $ErrorActionPreference = "Stop"
    $ProgressPreference = "SilentlyContinue"
    $activeKey = "RWT9R6MJZJS6mWoVdTqy2g0Se77XpdLVl897amWz4edMOkhSrlJNCs3l"
    $standbyKey = "RWSIeavcsMtOdqP+5J4dtCJBMdmtdnGkvZ/Iitdu4iUcxNoJE45njOWe"
    $site = if ($env:LENO_SITE) { $env:LENO_SITE } else { "https://leno.rs" }
    $files = if ($env:LENO_FILES) { $env:LENO_FILES } else { "https://github.com/arc1hq/leno/releases/download" }

    # Windows 11 on Arm runs the x64 build.
    if ($env:OS -ne "Windows_NT") { throw "This script is for Windows. Run: curl -fsSL https://leno.rs/install.sh | sh" }
    $target = "x86_64-pc-windows-msvc"

    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME ".cargo" }
    $dir = if ($env:LENO_INSTALL_DIR) { $env:LENO_INSTALL_DIR } else { Join-Path $cargoHome "bin" }
    $crates = Join-Path $cargoHome ".crates.toml"
    if ($dir -eq (Join-Path $cargoHome "bin") -and (Test-Path $crates) -and (Select-String -Quiet '^"leno-cli ' $crates)) {
        throw "Cargo installed leno. Update it with: cargo install leno-cli --locked"
    }

    $version = $env:LENO_VERSION
    if (-not $version) { $version = (Invoke-RestMethod -UseBasicParsing "$site/latest.json").version }
    if ($version -notmatch '^[0-9A-Za-z.-]+$') { throw "Not a version: '$version'" }

    $archive = "leno-$version-$target.tar.gz"
    $url = "$files/v$version/$archive"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        Write-Host "Downloading leno $version for $target"
        Invoke-WebRequest -UseBasicParsing $url -OutFile "$tmp/$archive"
        Invoke-WebRequest -UseBasicParsing "$files/v$version/SHA256SUMS" -OutFile "$tmp/SHA256SUMS"
        $line = Get-Content "$tmp/SHA256SUMS" | Where-Object { $_.EndsWith("  $archive") }
        $hash = (Get-FileHash -Algorithm SHA256 "$tmp/$archive").Hash
        if (-not $line -or $hash -ne $line.Split(" ")[0]) { throw "The checksum of $archive does not match" }

        if (Get-Command minisign -ErrorAction SilentlyContinue) {
            Invoke-WebRequest -UseBasicParsing "$url.minisig" -OutFile "$tmp/$archive.minisig"
            # With "Stop", Windows PowerShell 5.1 would end here when the first key does not match.
            $ErrorActionPreference = "Continue"
            $signed = $activeKey, $standbyKey | ForEach-Object {
                & minisign -V -Q -P $_ -m "$tmp/$archive" -x "$tmp/$archive.minisig" 2>$null
            }
            $ErrorActionPreference = "Stop"
            if ($signed -ne "file:$archive") { throw "The signature of $archive is not valid" }
            Write-Host "The checksum and the signature are right"
        }
        else {
            Write-Host "The checksum is right. The signature was not checked, because minisign is not installed"
        }

        # Named in full: another tar earlier in the PATH reads "C:" as a host name.
        & "$env:SystemRoot\System32\tar.exe" -xzf "$tmp/$archive" -C $tmp leno.exe
        if ((& "$tmp/leno.exe" --version) -ne "leno $version") { throw "The downloaded leno does not run here" }
        New-Item -ItemType Directory -Force $dir | Out-Null
        $exe = Join-Path $dir "leno.exe"
        # Windows lets a running program be renamed but not replaced.
        Remove-Item "$exe.old" -Force -ErrorAction SilentlyContinue
        if (Test-Path $exe) { Move-Item -Force $exe "$exe.old" }
        Move-Item "$tmp/leno.exe" $exe
        Remove-Item "$exe.old" -Force -ErrorAction SilentlyContinue

        # Tells a later "leno self update" that it may replace exactly this file.
        # Set-Content would add a byte-order mark in 5.1, and then the file is not JSON.
        $config = Join-Path $env:LOCALAPPDATA "leno"
        New-Item -ItemType Directory -Force $config | Out-Null
        $json = [ordered]@{ schema = 1; path = $exe; version = $version } | ConvertTo-Json -Compress
        [IO.File]::WriteAllText((Join-Path $config "receipt.json"), $json)

        Write-Host "Installed $exe"
        if (($env:PATH -split ";") -notcontains $dir) { Write-Host "Add $dir to your PATH to run it as leno" }
    }
    finally {
        Remove-Item -Recurse -Force $tmp
    }
}

# On the last line, so a download that is cut off runs nothing.
Install-Leno
