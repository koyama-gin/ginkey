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

Write-Host "[2/3] Parsing, deduplicating, and sorting by cost (MaxCost=$MaxCost, MaxPerReading=$MaxPerReading)..."
$bestCost = [System.Collections.Generic.Dictionary[string, System.Collections.Generic.Dictionary[string, int]]]::new()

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

    if (-not $bestCost.ContainsKey($reading)) {
        $bestCost[$reading] = [System.Collections.Generic.Dictionary[string, int]]::new()
    }
    $surfMap = $bestCost[$reading]
    if (-not $surfMap.ContainsKey($surface) -or $cost -lt $surfMap[$surface]) {
        $surfMap[$surface] = $cost
    }
}
$reader.Close()

Write-Host "[3/3] Writing $OutPath ($($bestCost.Count) readings)..."
$dir = Split-Path -Parent $OutPath
if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
$writer = [System.IO.StreamWriter]::new($OutPath, $false, [System.Text.Encoding]::UTF8)
foreach ($kv in $bestCost.GetEnumerator()) {
    $pairs = [System.Collections.Generic.List[System.Collections.Generic.KeyValuePair[string, int]]]::new($kv.Value)
    $pairs.Sort([System.Comparison[System.Collections.Generic.KeyValuePair[string, int]]]{
        param($a, $b)
        $a.Value.CompareTo($b.Value)
    })
    $take = [Math]::Min($MaxPerReading, $pairs.Count)
    $top = New-Object string[] $take
    for ($i = 0; $i -lt $take; $i++) {
        $top[$i] = $pairs[$i].Key
    }
    $writer.WriteLine("$($kv.Key)`t$([string]::Join(',', $top))")
}
$writer.Close()
Remove-Item -Force $tmp -ErrorAction SilentlyContinue

$info = Get-Item $OutPath
Write-Host ("[OK] Created {0} ({1:N0} KB, {2:N0} readings)" -f $info.FullName, ($info.Length / 1024), $bestCost.Count)
