<#
.SYNOPSIS
  Installs a PNG as a game sprite: crops it to its visible pixels and maps every pixel to
  transparent / parchment / ink. Writes through a temp file (GDI+ can't overwrite in place).

.EXAMPLE
  .\tools\install-sprite.ps1 -In art\pixellab\furniture\p32\01.png -Out public\sprites\furniture\globe.png
#>
param([Parameter(Mandatory)] [string]$In, [Parameter(Mandatory)] [string]$Out)
Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Bitmap]::FromFile((Resolve-Path $In))
$x0 = $src.Width; $y0 = $src.Height; $x1 = -1; $y1 = -1
for ($y = 0; $y -lt $src.Height; $y++) { for ($x = 0; $x -lt $src.Width; $x++) {
  if ($src.GetPixel($x, $y).A -ge 128) { $x0 = [Math]::Min($x0, $x); $y0 = [Math]::Min($y0, $y); $x1 = [Math]::Max($x1, $x); $y1 = [Math]::Max($y1, $y) } } }
if ($x1 -lt 0) { throw "no visible pixels in $In" }
$w = $x1 - $x0 + 1; $h = $y1 - $y0 + 1
$dst = [System.Drawing.Bitmap]::new([int]$w, [int]$h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$ink = [System.Drawing.Color]::FromArgb(255, 0x33, 0x28, 0x5a)
$paper = [System.Drawing.Color]::FromArgb(255, 0xee, 0xe0, 0xc2)
for ($y = 0; $y -lt $h; $y++) { for ($x = 0; $x -lt $w; $x++) {
  $c = $src.GetPixel($x0 + $x, $y0 + $y)
  if ($c.A -lt 128) { continue }
  $lum = (0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B) / 255
  $dst.SetPixel($x, $y, $(if ($lum -lt 0.5) { $ink } else { $paper }))
} }
$src.Dispose()
$tmp = [IO.Path]::GetTempFileName()
$dst.Save($tmp, [System.Drawing.Imaging.ImageFormat]::Png); $dst.Dispose()
$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force $dir | Out-Null }
Move-Item -Force $tmp $Out
"{0,-40} {1}x{2}" -f (Split-Path -Leaf $Out), $w, $h
