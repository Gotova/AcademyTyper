<#
.SYNOPSIS
  Builds a calm animation strip: every frame is the still base sprite, and only the given
  rectangles are taken from the generated animation frames. Stops AI animations from
  redrawing (and wobbling) the whole character.

.EXAMPLE
  .\tools\compose-anim.ps1 -Base base.png -Frames f1.png,f2.png -Regions "50,22,17,16","72,23,8,10" -Out strip.png
#>
param(
  [Parameter(Mandatory)] [string]$Base,
  [Parameter(Mandatory)] [string[]]$Frames,
  # "x,y,w,h" rectangles that may move
  [Parameter(Mandatory)] [string[]]$Regions,
  [Parameter(Mandatory)] [string]$Out
)
Add-Type -AssemblyName System.Drawing
$b = [System.Drawing.Bitmap]::FromFile((Resolve-Path $Base))
$w = $b.Width; $h = $b.Height
$strip = [System.Drawing.Bitmap]::new([int]($w * $Frames.Count), [int]$h)
# The leading comma keeps each rectangle as one array (PowerShell would flatten it otherwise).
$rects = @($Regions | ForEach-Object { , [int[]]($_ -split ',') })
for ($f = 0; $f -lt $Frames.Count; $f++) {
  $src = [System.Drawing.Bitmap]::FromFile((Resolve-Path $Frames[$f]))
  for ($y = 0; $y -lt $h; $y++) {
    for ($x = 0; $x -lt $w; $x++) {
      $inside = $false
      foreach ($r in $rects) { if ($x -ge $r[0] -and $x -lt $r[0] + $r[2] -and $y -ge $r[1] -and $y -lt $r[1] + $r[3]) { $inside = $true; break } }
      $c = if ($inside) { $src.GetPixel($x, $y) } else { $b.GetPixel($x, $y) }
      $strip.SetPixel($f * $w + $x, $y, $c)
    }
  }
  $src.Dispose()
}
$strip.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$strip.Dispose(); $b.Dispose()
"$($Frames.Count) frames -> $Out"
