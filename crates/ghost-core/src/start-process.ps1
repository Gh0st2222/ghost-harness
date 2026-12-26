# Runs before commands on the hidden screen. A console window of its own would open in the user's terminal instead, and a web page
# in a browser that already runs there.
function global:Start-Process {
    $given = @(); $what = ''
    for ($i = 0; $i -lt $args.Count; $i++) {
        $a = $args[$i]
        if ($a -is [string] -and $a.PSObject.Properties['<CommandParameterName>']) {
            $given += $a
            if ($a -match '^-f') { $what = [string]$args[++$i] }
            elseif ($a -notmatch '^-(pas|wai|no|nn|use|l|con|wh|verbo|d)') { $i++ }
        } elseif (-not $what) { $what = [string]$a }
    }
    if ($what -match '^(https?|mailto|file):|^www\.|\.html?$' -or ($what -and (Test-Path -LiteralPath $what -PathType Container))) {
        throw "Nothing was opened. This command runs on Ghost's hidden screen, where the user can't see it. To open $what for the user, run it again with on_screen: true. To look at a page yourself, use the browser tool."
    }
    if (-not ($given -match '^-(no|nn|wi|verb$|cr)')) {
        $app = Get-Command -Name $what -CommandType Application -ErrorAction Ignore | Select-Object -First 1
        $console = $app -and $app.Extension -in '.bat', '.cmd', '.com'
        if ($app -and $app.Extension -eq '.exe') {
            try {
                $f = [IO.File]::Open($app.Source, 'Open', 'Read', 'ReadWrite, Delete'); $r = [IO.BinaryReader]::new($f)
                $f.Position = 0x3C; $f.Position = $r.ReadInt32() + 0x5C; $console = $r.ReadUInt16() -eq 3
            } catch { $console = $true } finally { if ($f) { $f.Dispose() } }
        }
        if ($console) { return Microsoft.PowerShell.Management\Start-Process @args -NoNewWindow }
    }
    Microsoft.PowerShell.Management\Start-Process @args
}
