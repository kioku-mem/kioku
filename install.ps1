# Installs kioku and kioku-mcp on Windows from the newest release: it downloads kioku-windows-x86_64.zip and
# checksums.txt, checks the sum of the package, and puts kioku.exe and kioku-mcp.exe in %USERPROFILE%\.local\bin, or
# in the folder that KIOKU_INSTALL_DIR names. It asks for no administrator rights. Then it runs `kioku setup`, which puts
# Kioku in every AI tool it finds and says what it did: one line is the whole install. It ends with the status of
# `kioku setup`.
#
#   powershell -NoProfile -Command "irm <address of this file> | iex"
#
# When the folder of the programs is not in PATH, it adds the folder at the end of the Path of the user, the value Path
# of HKEY_CURRENT_USER\Environment (the Path of the machine is left as it is), so that the terminals that open next find
# kioku. A Path that already holds the folder is not written again. To take it away, open "Edit environment variables
# for your account", select Path, and delete the folder from it.
#
# KIOKU_DOWNLOAD_URL replaces the address the files are downloaded from (a folder that holds the package and
# checksums.txt); KIOKU_INSTALL_DIR replaces the folder the programs go to. That folder has to be under the user's
# folder (USERPROFILE), where other users cannot write. With KIOKU_NO_SETUP set to anything, it only puts the programs
# and says the command that sets Kioku up. With KIOKU_NO_PATH set to anything, it leaves the Path of the user as it is.
#
# Everything runs inside one script block, so its variables and preferences stay out of the session that runs it.
& {
    Set-StrictMode -Version 3.0
    $ProgressPreference = 'SilentlyContinue'
    $setupStatus = 0

    $repository = 'kioku-mem/kioku'
    $package = 'kioku-windows-x86_64.zip'
    $programs = @('kioku.exe', 'kioku-mcp.exe')

    function Write-Say([string] $Text) {
        Write-Output "kioku install: $Text"
    }

    function Exit-Install([string] $Text) {
        $Host.UI.WriteErrorLine("kioku install: $Text")
        exit 1
    }

    # A folder of the machine, as a path or as a file:// address, is copied; any other address is downloaded.
    function Get-Remote([string] $Address, [string] $Destination) {
        $uri = $null
        if ([Uri]::TryCreate($Address, [UriKind]::Absolute, [ref] $uri) -and $uri.IsFile) {
            Copy-Item -LiteralPath $uri.LocalPath -Destination $Destination -ErrorAction Stop
        } else {
            Invoke-WebRequest -Uri $Address -OutFile $Destination -UseBasicParsing -ErrorAction Stop
        }
    }

    # Puts $Folder at the end of the Path of the user, in HKEY_CURRENT_USER\Environment, and answers 'now', or 'already'
    # when an entry of that Path is the folder; it answers nothing, and writes nothing, when that Path cannot be read or
    # written, or when the folder has a ; that would cut it in two. The value is read and written as the registry keeps
    # it, with names like %USERPROFILE% unexpanded and with its type, both of which the .NET call for variables of the
    # user would lose.
    function Add-UserPath([string] $Folder) {
        if ($Folder.Contains(';')) { return }
        try {
            $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
        } catch {
            return
        }
        if (-not $key) { return }
        try {
            $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
            $old = ''
            if ($key.GetValueNames() -contains 'Path') {
                $kind = $key.GetValueKind('Path')
                if ($kind -ne 'String' -and $kind -ne 'ExpandString') { return }
                $old = [string] $key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
            }
            $entries = @($old -split ';' | Where-Object { $_ })
            foreach ($entry in $entries) {
                if ([Environment]::ExpandEnvironmentVariables($entry).TrimEnd($separators) -eq $Folder.TrimEnd($separators)) {
                    return 'already'
                }
            }
            $key.SetValue('Path', (($entries + $Folder) -join ';'), $kind)
        } catch {
            return
        } finally {
            $key.Dispose()
        }
        # A variable of the user set and taken away through .NET tells the programs that are open, Explorer among them,
        # that the environment changed, so that a terminal started from one of them sees the new Path.
        $signal = 'KIOKU_' + [Guid]::NewGuid().ToString('N')
        try {
            [Environment]::SetEnvironmentVariable($signal, '1', 'User')
            [Environment]::SetEnvironmentVariable($signal, $null, 'User')
        } catch {
            # The Path is written all the same: only the windows that are open already miss it.
        }
        'now'
    }

    # Says how to reach kioku when its folder is not in PATH: in a new terminal when the Path of the user holds it, and in
    # this one the way that $Way says. KIOKU_NO_PATH, set to anything, leaves the Path of the user as it is.
    function Write-OutOfPath([string] $Way) {
        $added = $null
        if (-not $env:KIOKU_NO_PATH) { $added = Add-UserPath $target }
        if ($added) {
            Write-Say "the Path of the user $added holds $target"
            Write-Say "open a new terminal and kioku works there; in this one, $Way"
        } else {
            Write-Say "$target is not in PATH; add it there, or $Way"
        }
    }

    # A 32-bit PowerShell on a 64-bit Windows names the processor of the machine in PROCESSOR_ARCHITEW6432.
    $machine = $env:PROCESSOR_ARCHITEW6432
    if (-not $machine) { $machine = $env:PROCESSOR_ARCHITECTURE }
    if ($machine -ne 'AMD64') {
        if (-not $machine) { $machine = 'this system' }
        Exit-Install "there is no package for $machine`: Kioku is built for Windows on x86_64 (AMD64)"
    }

    $userFolder = $env:USERPROFILE
    if (-not $userFolder) { Exit-Install 'USERPROFILE is not set' }
    $userFolder = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($userFolder)
    $target = $env:KIOKU_INSTALL_DIR
    if (-not $target) { $target = Join-Path (Join-Path $userFolder '.local') 'bin' }
    $target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($target)

    $separators = [char[]] @('\', '/')
    $under = $userFolder.TrimEnd($separators) + [IO.Path]::DirectorySeparatorChar
    if (-not ($target.TrimEnd($separators) + [IO.Path]::DirectorySeparatorChar).StartsWith(
            $under, [StringComparison]::OrdinalIgnoreCase)) {
        Exit-Install "$target is not under the user's folder $userFolder, where other users cannot write; nothing was installed"
    }

    $base = $env:KIOKU_DOWNLOAD_URL
    if (-not $base) { $base = "https://github.com/$repository/releases/latest/download" }
    $base = $base.TrimEnd('/')

    # Windows PowerShell 5.1 on an older .NET does not offer TLS 1.2 by itself, and GitHub asks for it.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor
        [Net.SecurityProtocolType]::Tls12

    $work = Join-Path ([IO.Path]::GetTempPath()) ('kioku-install-' + [Guid]::NewGuid().ToString('N'))
    $leftovers = @($work) + @($programs | ForEach-Object { Join-Path $target ".$_.new" })
    try {
        New-Item -ItemType Directory -Path $work -ErrorAction Stop | Out-Null

        Write-Say "downloading $package from $base"
        foreach ($file in @($package, 'checksums.txt')) {
            try {
                Get-Remote "$base/$file" (Join-Path $work $file)
            } catch {
                Exit-Install "the download of $base/$file failed"
            }
        }

        # A line of checksums.txt is the sum, a space, and the name, which sha256sum marks with * in binary mode.
        $expected = $null
        foreach ($line in Get-Content -LiteralPath (Join-Path $work 'checksums.txt')) {
            $fields = $line.Trim() -split '\s+', 2
            if ($fields.Count -eq 2 -and $fields[1].TrimStart('*') -ceq $package) {
                $expected = $fields[0].ToLowerInvariant()
                break
            }
        }
        if (-not $expected) { Exit-Install "checksums.txt has no sum for $package; nothing was installed" }
        $actual = (Get-FileHash -LiteralPath (Join-Path $work $package) -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($actual -cne $expected) {
            Exit-Install "the sum of $package is not the one in checksums.txt; nothing was installed"
        }

        $unpacked = Join-Path $work 'unpacked'
        try {
            Expand-Archive -LiteralPath (Join-Path $work $package) -DestinationPath $unpacked -ErrorAction Stop
        } catch {
            Exit-Install "$package cannot be unpacked; nothing was installed"
        }
        foreach ($program in $programs) {
            if (-not (Test-Path -LiteralPath (Join-Path $unpacked $program) -PathType Leaf)) {
                Exit-Install "$package holds no $program; nothing was installed"
            }
        }

        try {
            New-Item -ItemType Directory -Path $target -Force -ErrorAction Stop | Out-Null
        } catch {
            Exit-Install "the folder $target cannot be made"
        }
        foreach ($program in $programs) {
            try {
                Copy-Item -LiteralPath (Join-Path $unpacked $program) -Destination (Join-Path $target ".$program.new") -ErrorAction Stop
            } catch {
                Exit-Install "$target cannot be written"
            }
        }
        # Windows does not let a running program be replaced: kioku-mcp.exe runs while an AI tool has it open.
        foreach ($program in $programs) {
            try {
                Move-Item -LiteralPath (Join-Path $target ".$program.new") -Destination (Join-Path $target $program) -Force -ErrorAction Stop
            } catch {
                Exit-Install "$program in $target cannot be replaced; if it is running, close the AI tools that use it and run the installer again"
            }
        }
        Write-Say "installed kioku.exe and kioku-mcp.exe in $target"

        $kioku = Join-Path $target 'kioku.exe'
        $inPath = @($env:PATH -split [IO.Path]::PathSeparator | Where-Object {
                $_ -and $_.TrimEnd($separators) -eq $target.TrimEnd($separators)
            }).Count -gt 0
        $called = 'kioku'
        if (-not $inPath) { $called = "& '$($kioku.Replace("'", "''"))'" }

        if ($env:KIOKU_NO_SETUP) {
            if (-not $inPath) { Write-OutOfPath 'call the programs by their full path' }
            Write-Say "next, to put Kioku in your AI tools: $called setup"
        } else {
            # `kioku setup` asks nothing, and runs from the folder of the user, where the memory goes, so that the
            # folder the line was typed in does not count.
            Write-Output ''
            Push-Location -LiteralPath $userFolder
            try {
                & $kioku setup
                $setupStatus = $LASTEXITCODE
            } finally {
                Pop-Location
            }
            if (-not $inPath) {
                Write-Output ''
                Write-OutOfPath "write $called where the text says kioku"
            }
        }
    } finally {
        foreach ($leftover in $leftovers) {
            if (Test-Path -LiteralPath $leftover) {
                Remove-Item -LiteralPath $leftover -Recurse -Force -ErrorAction SilentlyContinue
            }
        }
    }
    if ($setupStatus -ne 0) { exit $setupStatus }
}
