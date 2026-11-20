<#
.SYNOPSIS
  Lays out PNGs side by side as they'd look in the app (two-tone, parchment background,
  nearest-neighbour enlarged), with a label under each, for comparing art variants.

.EXAMPLE
  .\tools\sheet.ps1 -In art\pixellab\variants\*.png -Out sheet.png -Scale 4 -Columns 3
#>
param(
  [Parameter(Mandatory)] [string[]]$In,
  [Parameter(Mandatory)] [string]$Out,
  [int]$Scale = 4,
  [int]$Columns = 3
)
Add-Type -AssemblyName System.Drawing
$files = @($In | ForEach-Object { Get-ChildItem $_ } | Sort-Object Name)
$ink = [System.Drawing.Color]::FromArgb(255, 0x33, 0x28, 0x5a)
$paper = [System.Drawing.Color]::FromArgb(255, 0xee, 0xe0, 0xc2)
$imgs = $files | ForEach-Object { [System.Drawing.Bitmap]::FromFile($_.FullName) }
$cw = ($imgs | ForEach-Object { $_.Width } | Measure-Object -Maximum).Maximum * $Scale
$ch = ($imgs | ForEach-Object { $_.Height } | Measure-Object -Maximum).Maximum * $Scale
$pad = 16; $label = 22
$rows = [Math]::Ceiling($imgs.Count / $Columns)
$sheet = [System.Drawing.Bitmap]::new([int]($Columns * ($cw + $pad) + $pad), [int]($rows * ($ch + $pad + $label) + $pad))
$g = [System.Drawing.Graphics]::FromImage($sheet)
$g.Clear([System.Drawing.Color]::White)
$font = New-Object System.Drawing.Font "Consolas", 11
for ($k = 0; $k -lt $imgs.Count; $k++) {
  $src = $imgs[$k]
  $ox = $pad + ($k % $Columns) * ($cw + $pad)
  $oy = $pad + [Math]::Floor($k / $Columns) * ($ch + $pad + $label)
  $g.FillRectangle((New-Object System.Drawing.SolidBrush $paper), $ox, $oy, $cw, $ch)
  for ($y = 0; $y -lt $src.Height; $y++) {
    for ($x = 0; $x -lt $src.Width; $x++) {
      $c = $src.GetPixel($x, $y)
      if ($c.A -lt 128) { continue }
      $lum = (0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B) / 255
      $col = if ($lum -lt 0.5) { $ink } else { $paper }
      $g.FillRectangle((New-Object System.Drawing.SolidBrush $col), $ox + $x * $Scale, $oy + $y * $Scale, $Scale, $Scale)
    }
  }
  $g.DrawString([IO.Path]::GetFileNameWithoutExtension($files[$k].Name), $font, [System.Drawing.Brushes]::Black, $ox, $oy + $ch + 3)
}
$sheet.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $sheet.Dispose(); $imgs | ForEach-Object { $_.Dispose() }
"sheet with $($files.Count) images -> $Out"
