# Generates an offline Japanese reading -> Kanji TSV dictionary (jp_dict.tsv)
# from Google's open-source Mozc dictionary (dictionary_oss/dictionary00.txt).
param(
    [string]$OutPath = "$env:USERPROFILE\.ginkey\jp_dict.tsv",
    [int]$MaxCost = 10000,
    [int]$MaxPerReading = 5
)

$ErrorActionPreference = "Stop"
$url = "https://raw.githubusercontent.com/google/mozc/master/src/data/dictionary_oss/dictionary00.txt"
$tmp = Join-Path $env:TEMP "mozc_dictionary00.txt"

Write-Host "[1/3] Downloading Mozc dictionary00.txt..."
Invoke-WebRequest -Uri $url -OutFile $tmp -UseBasicParsing

Write-Host "[2/3] Parsing and filtering (MaxCost=$MaxCost, MaxPerReading=$MaxPerReading)..."
$map = [System.Collections.Generic.Dictionary[string, System.Collections.Generic.List[string]]]::new()
$seen = [System.Collections.Generic.HashSet[string]]::new()

# Collect (reading, cost, surface) into a temp list, sort by cost
$entries = [System.Collections.Generic.List[object]]::new()
$reader = [System.IO.StreamReader]::new($tmp, [System.Text.Encoding]::UTF8)
while (-not $reader.EndOfStream) {
    $line = $reader.ReadLine()
    if ([string]::IsNullOrEmpty($line)) { continue }
    $parts = $line.Split("`t")
    if ($parts.Length -lt 5) { continue }
    $reading = $parts[0]
    $cost = 0
    if (-not [int]::TryParse($parts[3], [ref]$cost)) { continue }
    if ($cost -gt $MaxCost) { continue }
    $surface = $parts[4]
    if ([string]::IsNullOrEmpty($reading) -or [string]::IsNullOrEmpty($surface)) { continue }
    if ($surface -eq $reading) { continue }

    $key = "$reading`t$surface"
    if (-not $seen.Add($key)) { continue }
    if (-not $map.ContainsKey($reading)) {
        $map[$reading] = [System.Collections.Generic.List[string]]::new()
    }
    $list = $map[$reading]
    if ($list.Count -lt $MaxPerReading) {
        $list.Add($surface)
    }
}
$reader.Close()

Write-Host "[3/3] Writing $OutPath ($($map.Count) readings)..."
$dir = Split-Path -Parent $OutPath
if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
$writer = [System.IO.StreamWriter]::new($OutPath, $false, [System.Text.Encoding]::UTF8)
foreach ($kv in $map.GetEnumerator()) {
    $joined = [string]::Join(",", $kv.Value)
    $writer.WriteLine("$($kv.Key)`t$joined")
}
$writer.Close()
Remove-Item -Force $tmp -ErrorAction SilentlyContinue

$info = Get-Item $OutPath
Write-Host ("[OK] Created {0} ({1:N0} KB, {2:N0} readings)" -f $info.FullName, ($info.Length / 1024), $map.Count)
