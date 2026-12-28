$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore

if (Test-Path 'src-tauri/capabilities/local-ui.json') { throw 'Legacy capability remains' }
foreach ($file in 'src-tauri/tauri.conf.json', 'src-tauri/capabilities/main.json') {
    $null = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json -ErrorAction Stop
    Write-Output "JSON OK  $file"
}

$privateDomain = ('0' * 5) + '68' + '.xyz'
$sources = @(Get-ChildItem src,src-tauri/src,tests,.github,scripts -File -Recurse | Where-Object { $_.Name -ne 'check-assets.ps1' }) + @(Get-Item src-tauri/tauri.conf.json,index.html,README.md,README.en.md)
if ($sources | Select-String -SimpleMatch $privateDomain -Encoding UTF8) { throw 'Private domain in source' }
Write-Output 'Privacy OK  no private domain in app sources, docs, tests, or CI'

$expected = @{ '32x32.png' = 32; '128x128.png' = 128; '128x128@2x.png' = 256; 'icon.png' = 256 }
$dir = 'src-tauri/icons'
foreach ($name in @($expected.Keys) + 'icon.ico') {
    if (-not (Test-Path -LiteralPath "$dir/$name" -PathType Leaf)) { throw "Missing $name" }
}
foreach ($file in Get-ChildItem $dir -File | Sort-Object Name) {
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    $magic = [BitConverter]::ToString($bytes, 0, 4).Replace('-', ' ')
    if ($file.Extension -eq '.png') {
        if ($magic -ne '89 50 4E 47') { throw "Bad PNG signature: $file" }
        $stream = [IO.MemoryStream]::new($bytes)
        try { $decoder = [Windows.Media.Imaging.PngBitmapDecoder]::new($stream, 'PreservePixelFormat', 'OnLoad') }
        finally { $stream.Dispose() }
        $bitmap = $decoder.Frames[0]
        $n = $expected[$file.Name]
        if ($n -and ($bitmap.PixelWidth -ne $n -or $bitmap.PixelHeight -ne $n)) { throw "Wrong size: $file" }
        Write-Output "PNG  OK  $($file.Name)  $magic  $($bitmap.PixelWidth)x$($bitmap.PixelHeight)"
    } elseif ($file.Extension -eq '.ico') {
        if ($magic -ne '00 00 01 00') { throw "Bad ICO signature: $file" }
        $count = [BitConverter]::ToUInt16($bytes, 4)
        $stream = [IO.MemoryStream]::new($bytes)
        try { $decoder = [Windows.Media.Imaging.IconBitmapDecoder]::new($stream, 'PreservePixelFormat', 'OnLoad') }
        finally { $stream.Dispose() }
        if ($count -lt 1 -or $decoder.Frames.Count -ne $count) { throw "Bad ICO directory: $file" }
        $sizes = $decoder.Frames | Sort-Object PixelWidth | ForEach-Object { "$($_.PixelWidth)x$($_.PixelHeight)" }
        if (($sizes -join ',') -ne '16x16,32x32,48x48,256x256') { throw "Unexpected ICO frame sizes: $file" }
        Write-Output "ICO  OK  $($file.Name)  $magic  $($sizes -join ', ')"
    }
}
