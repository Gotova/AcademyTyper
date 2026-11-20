<#
.SYNOPSIS
  Mock-up helper: pastes item PNGs onto a scene screenshot or room image at given positions,
  optionally shrinking each item (nearest neighbour) to a target height first. For trying
  furniture layouts before the real sprites exist at their final sizes.

.PARAMETER Items
  Array of "path|x|y|height" (x,y = bottom-left of the item, in the base image's pixels;
  height 0 = keep size). Transparent pixels in items stay see-through.

.EXAMPLE
  .\tools\compose-scene.ps1 -Base room.png -Items @("ink.png|130|104|8") -Out mock.png -Scale 2
#>
param(
  [Parameter(Mandatory)] [string]$Base,
  [string[]]$Items = @(),
  [Parameter(Mandatory)] [string]$Out,
  [int]$Scale = 1
)
Add-Type -AssemblyName System.Drawing
$bg = [System.Drawing.Bitmap]::FromFile((Resolve-Path $Base))
$canvas = [System.Drawing.Bitmap]::new([int]$bg.Width, [int]$bg.Height)
$g = [System.Drawing.Graphics]::FromImage($canvas)
$g.InterpolationMode = 'NearestNeighbor'; $g.PixelOffsetMode = 'Half'
$g.DrawImage($bg, 0, 0, $bg.Width, $bg.Height)
foreach ($spec in $Items) {
  $path, $x, $y, $h = $spec -split '\|'
  $img = [System.Drawing.Bitmap]::FromFile((Resolve-Path $path))
  # crop to the item's non-transparent bounds
  $x0 = $img.Width; $y0 = $img.Height; $x1 = -1; $y1 = -1
  for ($j = 0; $j -lt $img.Height; $j++) { for ($i = 0; $i -lt $img.Width; $i++) { if ($img.GetPixel($i, $j).A -ge 128) { $x0 = [Math]::Min($x0, $i); $y0 = [Math]::Min($y0, $j); $x1 = [Math]::Max($x1, $i); $y1 = [Math]::Max($y1, $j) } } }
  if ($x1 -lt 0) { $img.Dispose(); continue }
  $cw = $x1 - $x0 + 1; $ch = $y1 - $y0 + 1
  $th = if ([int]$h -gt 0) { [int]$h } else { $ch }
  $tw = [Math]::Max(1, [int][Math]::Round($cw * $th / $ch))
  $dest = New-Object System.Drawing.Rectangle ([int]$x), ([int]$y - $th), $tw, $th
  $g.DrawImage($img, $dest, (New-Object System.Drawing.Rectangle $x0, $y0, $cw, $ch), [System.Drawing.GraphicsUnit]::Pixel)
  $img.Dispose()
}
$g.Dispose(); $bg.Dispose()
if ($Scale -gt 1) {
  $big = [System.Drawing.Bitmap]::new([int]($canvas.Width * $Scale), [int]($canvas.Height * $Scale))
  $g2 = [System.Drawing.Graphics]::FromImage($big); $g2.InterpolationMode = 'NearestNeighbor'; $g2.PixelOffsetMode = 'Half'
  $g2.DrawImage($canvas, 0, 0, $big.Width, $big.Height); $g2.Dispose(); $canvas.Dispose(); $canvas = $big
}
$canvas.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png); $canvas.Dispose()
"composed $($Items.Count) items -> $Out"
