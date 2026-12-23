# Draws assets/icon/AppIcon-Windows.svg into the PNG sizes of SID.exe's icon (brand_exe.py), with Windows' own
# renderer (WPF), so that no other tool is needed. Run after changing the SVG:
#   powershell -NoProfile -ExecutionPolicy Bypass -File packaging\windows\render_icon.ps1
# The SVG holds paths only, each with its own fill, stroke and fill rule.
Add-Type -AssemblyName PresentationCore, WindowsBase
$ErrorActionPreference = 'Stop'
$icons = Join-Path (Split-Path (Split-Path $PSScriptRoot)) 'assets\icon'
[xml]$svg = Get-Content -Raw -Encoding UTF8 (Join-Path $icons 'AppIcon-Windows.svg')
$box = $svg.svg.viewBox -split '\s+' | ForEach-Object { [double]::Parse($_, [Globalization.CultureInfo]::InvariantCulture) }

function New-Brush($color) {
    New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString($color))
}

foreach ($size in 16, 20, 24, 32, 40, 48, 64, 128, 256) {
    $visual = New-Object Windows.Media.DrawingVisual
    $context = $visual.RenderOpen()
    $scale = $size / $box[2]
    $context.PushTransform((New-Object Windows.Media.MatrixTransform $scale, 0, 0, $scale, (-$box[0] * $scale), (-$box[1] * $scale)))
    foreach ($path in $svg.GetElementsByTagName('path')) {
        # F0 fills by even-odd, F1 by non-zero.
        $rule = if ($path.'fill-rule' -eq 'evenodd') { 'F0 ' } else { 'F1 ' }
        $pen = $null
        if ($path.stroke) {
            $pen = New-Object Windows.Media.Pen (New-Brush $path.stroke), ([double]$path.'stroke-width')
            $pen.LineJoin = 'Round'
        }
        $context.DrawGeometry((New-Brush $path.fill), $pen, [Windows.Media.Geometry]::Parse($rule + $path.d))
    }
    $context.Close()
    $bitmap = New-Object Windows.Media.Imaging.RenderTargetBitmap $size, $size, 96, 96, ([Windows.Media.PixelFormats]::Pbgra32)
    $bitmap.Render($visual)
    $encoder = New-Object Windows.Media.Imaging.PngBitmapEncoder
    $encoder.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream = [IO.File]::Create((Join-Path $icons "AppIcon-Windows-$size.png"))
    try { $encoder.Save($stream) } finally { $stream.Close() }
}
Get-ChildItem $icons -Filter 'AppIcon-Windows-*.png' | ForEach-Object { "$($_.Name)  $($_.Length) bytes" }
