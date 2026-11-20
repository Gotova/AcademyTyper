<#
.SYNOPSIS
  Writes an enlarged (nearest-neighbour) copy of a PNG on a green backdrop, to check
  transparency and pixels by eye.
#>
param([Parameter(Mandatory)] [string]$In, [Parameter(Mandatory)] [string]$Out, [int]$Scale = 4)
Add-Type -AssemblyName System.Drawing
$s = [System.Drawing.Image]::FromFile((Resolve-Path $In))
$b = New-Object System.Drawing.Bitmap ($s.Width * $Scale), ($s.Height * $Scale)
$g = [System.Drawing.Graphics]::FromImage($b)
$g.InterpolationMode = 'NearestNeighbor'
$g.PixelOffsetMode = 'Half'
$g.Clear([System.Drawing.Color]::FromArgb(255, 110, 170, 110))
$g.DrawImage($s, 0, 0, $b.Width, $b.Height)
$b.Save($Out)
$g.Dispose(); $s.Dispose(); $b.Dispose()
