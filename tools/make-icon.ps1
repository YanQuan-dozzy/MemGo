# Package the original transparent PNG at native Windows icon sizes.
param([string]$PreviewDir = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

# The white trace and gold contacts need pixel alignment at small sizes.
function Draw-SmallIcon($g, $source, $n) {
    # Baseline, connector top, pad height, pad width, left pad offsets (mirrored).
    $y, $top, $padHeight, $padWidth, $pads = switch ($n) {
        16 {  7.5, 11, 1, 2, @(2,5) }
        20 {  9.5, 14, 2, 2, @(2,6) }
        24 { 12.0, 17, 2, 2, @(2,5,8) }
        30 { 15.0, 22, 2, 3, @(2,6,10) }
        32 { 16.0, 23, 3, 3, @(2,6,10) }
    }

    # The horizontal stroke is at 49.2% of the master's height.
    $g.SetClip([Drawing.Rectangle]::new(0,0,$n,$top))
    $g.DrawImage($source,[Drawing.RectangleF]::new(0,($y-0.492*$n),$n,$n))
    $g.ResetClip()

    $trace = [Drawing.Pen]::new([Drawing.Color]::FromArgb(190,255,255,255), $n/14)
    $board = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(0,79,94))
    $gold = [Drawing.Drawing2D.LinearGradientBrush]::new(
        [Drawing.Rectangle]::new(0,$top,1,($padHeight+2)),
        [Drawing.Color]::FromArgb(255,240,104), [Drawing.Color]::Orange, 90.0)
    try {
        $g.CompositingMode = 'SourceOver'
        $g.SmoothingMode = 'AntiAlias'
        $trace.StartCap = $trace.EndCap = 'Round'
        $trace.LineJoin = 'Round'
        $g.DrawLines($trace, [Drawing.PointF[]]@(
            [Drawing.PointF]::new((0.14*$n),$y)
            [Drawing.PointF]::new((0.335*$n),$y)
            [Drawing.PointF]::new((0.43*$n),($y-0.23*$n))
            [Drawing.PointF]::new((0.56*$n),($y+0.14*$n))
            [Drawing.PointF]::new((0.64*$n),$y)
            [Drawing.PointF]::new((0.86*$n),$y)
        ))

        $g.SmoothingMode = 'None'
        $g.CompositingMode = 'SourceCopy'
        $g.FillRectangle($board,1,$top,($n-2),($padHeight+2))
        $g.FillRectangle([Drawing.Brushes]::Transparent,($n/2-1),($top+2),2,$padHeight)
        foreach ($x in $pads) {
            $g.FillRectangle($gold,$x,($top+1),$padWidth,$padHeight)
            $g.FillRectangle($gold,($n-$x-$padWidth),($top+1),$padWidth,$padHeight)
        }
    } finally {
        $trace.Dispose()
        $board.Dispose()
        $gold.Dispose()
    }
}

$resources = Join-Path $PSScriptRoot '..\crates\mr-app\resources'
$source = [Drawing.Image]::FromFile((Join-Path $resources 'app-master.png'))
if ($PreviewDir) { New-Item -ItemType Directory -Force -Path $PreviewDir | Out-Null }
$sizes = @(16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256)
$frames = foreach ($n in $sizes) {
    $canvas = [Drawing.Bitmap]::new($n,$n,[Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($canvas)
    $g.CompositingMode = 'SourceCopy'
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    if ($n -le 32) {
        Draw-SmallIcon $g $source $n
    } else {
        $g.DrawImage($source,[Drawing.Rectangle]::new(0,0,$n,$n))
    }
    $g.Dispose()
    # Remove near-transparent specks in the PNG margins after resampling.
    for ($y = 0; $y -lt $n; $y++) {
        for ($x = 0; $x -lt $n; $x++) {
            $alpha = $canvas.GetPixel($x,$y).A
            if ($alpha -gt 0 -and $alpha -le 2) {
                $canvas.SetPixel($x,$y,[Drawing.Color]::FromArgb(0))
            }
        }
    }
    $stream = [IO.MemoryStream]::new()
    $canvas.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
    if ($n -eq 128) { [IO.File]::WriteAllBytes((Join-Path $resources 'app.png'),$stream.ToArray()) }
    if ($PreviewDir) { [IO.File]::WriteAllBytes((Join-Path $PreviewDir "icon-$n.png"),$stream.ToArray()) }
    [PSCustomObject]@{Size=$n;Bytes=$stream.ToArray()}
    $stream.Dispose()
    $canvas.Dispose()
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
