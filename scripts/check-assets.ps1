$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore

foreach ($file in 'src-tauri/tauri.conf.json', 'src-tauri/capabilities/local-ui.json') {
    $null = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json -ErrorAction Stop
    Write-Output "JSON OK  $file"
}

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
        Write-Output "ICO  OK  $($file.Name)  $magic  $($sizes -join ', ')"
    }
}
