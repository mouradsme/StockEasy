$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$outputPath = Join-Path (Split-Path $PSScriptRoot -Parent) 'app-icon.png'
$resources = [System.Collections.Generic.List[System.IDisposable]]::new()

try {
    $canvas = [System.Drawing.Bitmap]::new(2048, 2048, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $resources.Add($canvas)
    $graphics = [System.Drawing.Graphics]::FromImage($canvas)
    $resources.Add($graphics)
    $graphics.Clear([System.Drawing.Color]::Transparent)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $graphics.ScaleTransform(2, 2)

    $green = [System.Drawing.SolidBrush]::new([System.Drawing.ColorTranslator]::FromHtml('#166b4d'))
    $white = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::White)
    $resources.Add($green)
    $resources.Add($white)

    $tile = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $resources.Add($tile)
    $tile.AddArc(32, 32, 384, 384, 180, 90)
    $tile.AddArc(608, 32, 384, 384, 270, 90)
    $tile.AddArc(608, 608, 384, 384, 0, 90)
    $tile.AddArc(32, 608, 384, 384, 90, 90)
    $tile.CloseFigure()
    $graphics.FillPath($green, $tile)

    $graphics.FillRectangle($white, 240, 416, 544, 360)
    $graphics.FillRectangle($green, 296, 472, 432, 248)
    $awning = [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(268, 256),
        [System.Drawing.PointF]::new(756, 256),
        [System.Drawing.PointF]::new(816, 432),
        [System.Drawing.PointF]::new(208, 432)
    )
    $graphics.FillPolygon($white, $awning)
    $graphics.FillRectangle($green, 392, 256, 40, 176)
    $graphics.FillRectangle($green, 592, 256, 40, 176)

    $graphics.FillRectangle($white, 408, 548, 208, 172)
    $graphics.FillRectangle($green, 496, 548, 32, 64)

    $output = [System.Drawing.Bitmap]::new(1024, 1024, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $resources.Add($output)
    $resampler = [System.Drawing.Graphics]::FromImage($output)
    $resources.Add($resampler)
    $resampler.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
    $resampler.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $resampler.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $resampler.DrawImage($canvas, [System.Drawing.Rectangle]::new(0, 0, 1024, 1024))
    $output.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-Output "Generated $outputPath (1024 x 1024 RGBA)"
}
finally {
    for ($resourceIndex = $resources.Count - 1; $resourceIndex -ge 0; $resourceIndex--) {
        $resources[$resourceIndex].Dispose()
    }
}