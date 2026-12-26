# Installs the latest whyslow release for Windows. No admin rights needed.
#
#   irm https://othmaneblial.github.io/whyslow/install.ps1 | iex
#
# $env:WHYSLOW_INSTALL_DIR   where to put whyslow.exe  (default: %LOCALAPPDATA%\Programs\whyslow)
# $env:WHYSLOW_VERSION       which release to install  (default: the latest)

function Install-Whyslow {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'https://github.com/OthmaneBlial/whyslow'
    $dir = if ($env:WHYSLOW_INSTALL_DIR) { $env:WHYSLOW_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\whyslow' }
    $cpu = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    $arch = switch ($cpu) {
        'AMD64' { 'x86_64' }
        'ARM64' { 'aarch64' }
        default { throw "whyslow has no binary for $cpu. Build it with: cargo install --git $repo" }
    }
    $name = "whyslow-$arch-pc-windows-msvc"
    $base = if ($env:WHYSLOW_VERSION) { "$repo/releases/download/v$($env:WHYSLOW_VERSION.TrimStart('v'))" } else { "$repo/releases/latest/download" }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("whyslow-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        Write-Host "Downloading $name"
        Invoke-WebRequest "$base/$name.zip" -OutFile "$tmp\$name.zip" -UseBasicParsing
        Invoke-WebRequest "$base/SHA256SUMS" -OutFile "$tmp\SHA256SUMS" -UseBasicParsing

        $line = Get-Content "$tmp\SHA256SUMS" | Where-Object { $_ -match "^\S+\s+\*?$([regex]::Escape("$name.zip"))$" }
        $want = if ($line) { ($line -split '\s+')[0] } else { '' }
        $got = (Get-FileHash "$tmp\$name.zip" -Algorithm SHA256).Hash
        if (-not $want -or $want -ne $got) { throw 'The download does not match its checksum, so nothing was installed.' }

        Expand-Archive "$tmp\$name.zip" -DestinationPath $tmp
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        Copy-Item "$tmp\$name\whyslow.exe" "$dir\whyslow.exe" -Force
    }
    finally {
        Remove-Item $tmp -Recurse -Force
    }

    Write-Host "Installed $(& "$dir\whyslow.exe" --version) in $dir"
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($path -split ';') -notcontains $dir) {
        [Environment]::SetEnvironmentVariable('Path', (@($path, $dir) | Where-Object { $_ }) -join ';', 'User')
        Write-Host 'Added it to your PATH. Open a new terminal, then run: whyslow'
    }
    else {
        Write-Host 'Now run: whyslow'
    }
}

Install-Whyslow
