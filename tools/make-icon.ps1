# Package the original transparent PNG at native Windows icon sizes.
param([string]$PreviewDir = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$resources = Join-Path $PSScriptRoot '..\crates\mr-app\resources'
$source = [Drawing.Image]::FromFile((Join-Path $resources 'app-master.png'))
if ($PreviewDir) { New-Item -ItemType Directory -Force -Path $PreviewDir | Out-Null }
$sizes = @(16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
$frames = foreach ($n in $sizes) {
    $canvas = [Drawing.Bitmap]::new($n,$n,[Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($canvas)
    $g.CompositingMode = 'SourceCopy'
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    $g.DrawImage($source,[Drawing.Rectangle]::new(0,0,$n,$n))
    $stream = [IO.MemoryStream]::new()
    $canvas.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
    if ($n -eq 128) { [IO.File]::WriteAllBytes((Join-Path $resources 'app.png'),$stream.ToArray()) }
    if ($PreviewDir) { [IO.File]::WriteAllBytes((Join-Path $PreviewDir "icon-$n.png"),$stream.ToArray()) }
    [PSCustomObject]@{Size=$n;Bytes=$stream.ToArray()}
    foreach ($obj in @($stream,$g,$canvas)) { $obj.Dispose() }
}
$source.Dispose()
$file = [IO.BinaryWriter]::new([IO.File]::Create((Join-Path $resources 'app.ico')))
try {
    $file.Write([uint16]0)
    $file.Write([uint16]1)
    $file.Write([uint16]$frames.Count)
    $offset = 6+16*$frames.Count
    foreach ($frame in $frames) {
        $file.Write([byte]($frame.Size % 256))
        $file.Write([byte]($frame.Size % 256))
        $file.Write([uint16]0)
        $file.Write([uint16]1)
        $file.Write([uint16]32)
        $file.Write([uint32]$frame.Bytes.Length)
        $file.Write([uint32]$offset)
        $offset += $frame.Bytes.Length
    }
    foreach ($frame in $frames) { $file.Write($frame.Bytes) }
} finally { $file.Dispose() }
