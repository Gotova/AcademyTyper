<#
.SYNOPSIS
  Converts any PNG into the AcademyTyper two-tone format.

.DESCRIPTION
  Every pixel becomes one of three things:
    - transparent  (alpha below 128)
    - ink          (#33285a, dark pixels: luminance below the threshold)
    - parchment    (#eee0c2, light pixels)
  The app only looks at "dark or light or transparent", so art can be drawn in any colours;
  this just makes the files look like they will in the app.

.EXAMPLE
  .\tools\two-tone.ps1 -In raw\apprentice.png -Out src\assets\characters\apprentice_idle.png
  .\tools\two-tone.ps1 -In raw\room.png -Out src\assets\locations\dorm.png -Threshold 0.6
#>
param(
  [Parameter(Mandatory)] [string]$In,
  [Parameter(Mandatory)] [string]$Out,
  # 0..1: pixels darker than this become ink.
  [double]$Threshold = 0.5,
  # Make fully opaque light pixels transparent (for backgrounds generated without transparency).
  [switch]$LightIsTransparent,
  # Remove a solid background: flood-fills from the image corners, clearing every connected
  # pixel that is close to the corner colour.
  [switch]$RemoveBackground,
  [int]$Tolerance = 12,
  # Pixels with luminance between DitherFrom and the threshold become a 50% checkerboard
  # instead of solid ink (classic two-colour shading). Off when DitherFrom is 0.
  [double]$DitherFrom = 0,
  # Cut a hole (e.g. window glass for the live sky): flood-fills light pixels from the point
  # "x,y", never leaving the box "x,y,w,h", and makes them transparent.
  [string]$ClearAt = "",
  [string]$ClearBox = ""
)
Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Bitmap]::FromFile((Resolve-Path $In))
$w0 = $src.Width; $h0 = $src.Height

$background = New-Object 'bool[]' ($w0 * $h0)
if ($RemoveBackground) {
  $seed = $src.GetPixel(0, 0)
  $near = { param($c) [Math]::Abs($c.R - $seed.R) -le $Tolerance -and [Math]::Abs($c.G - $seed.G) -le $Tolerance -and [Math]::Abs($c.B - $seed.B) -le $Tolerance }
  $queue = New-Object System.Collections.Generic.Queue[int]
  foreach ($p in @(0, ($w0 - 1), (($h0 - 1) * $w0), ($h0 * $w0 - 1))) { $queue.Enqueue($p) }
  while ($queue.Count -gt 0) {
    $p = $queue.Dequeue()
    if ($background[$p]) { continue }
    $x = $p % $w0; $y = [Math]::Floor($p / $w0)
    if (-not (& $near $src.GetPixel($x, $y))) { continue }
    $background[$p] = $true
    if ($x -gt 0) { $queue.Enqueue($p - 1) }
    if ($x -lt $w0 - 1) { $queue.Enqueue($p + 1) }
    if ($y -gt 0) { $queue.Enqueue($p - $w0) }
    if ($y -lt $h0 - 1) { $queue.Enqueue($p + $w0) }
  }
}
if ($ClearAt) {
  $sx, $sy = [int[]]($ClearAt -split ',')
  $bx, $by, $bw, $bh = if ($ClearBox) { [int[]]($ClearBox -split ',') } else { 0, 0, $w0, $h0 }
  $isLight = { param($c) $c.A -ge 128 -and (0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B) / 255 -ge $Threshold }
  $queue = New-Object System.Collections.Generic.Queue[int]
  $queue.Enqueue($sy * $w0 + $sx)
  while ($queue.Count -gt 0) {
    $p = $queue.Dequeue()
    if ($background[$p]) { continue }
    $x = $p % $w0; $y = [Math]::Floor($p / $w0)
    if ($x -lt $bx -or $y -lt $by -or $x -ge $bx + $bw -or $y -ge $by + $bh) { continue }
    if (-not (& $isLight $src.GetPixel($x, $y))) { continue }
    $background[$p] = $true
    $queue.Enqueue($p - 1); $queue.Enqueue($p + 1); $queue.Enqueue($p - $w0); $queue.Enqueue($p + $w0)
  }
}
$dst = [System.Drawing.Bitmap]::new([int]$w0, [int]$h0, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$ink = [System.Drawing.Color]::FromArgb(255, 0x33, 0x28, 0x5a)
$paper = [System.Drawing.Color]::FromArgb(255, 0xee, 0xe0, 0xc2)
$clear = [System.Drawing.Color]::FromArgb(0, 0, 0, 0)
$counts = @{ ink = 0; paper = 0; clear = 0 }
for ($y = 0; $y -lt $src.Height; $y++) {
  for ($x = 0; $x -lt $src.Width; $x++) {
    $c = $src.GetPixel($x, $y)
    if ($c.A -lt 128 -or $background[$y * $w0 + $x]) { $dst.SetPixel($x, $y, $clear); $counts.clear++; continue }
    $lum = (0.2126 * $c.R + 0.7152 * $c.G + 0.0722 * $c.B) / 255
    $dithered = $DitherFrom -gt 0 -and $lum -ge $DitherFrom -and $lum -lt $Threshold
    if ($dithered -and (($x + $y) % 2 -eq 0)) { $dst.SetPixel($x, $y, $paper); $counts.paper++ }
    elseif ($lum -lt $Threshold) { $dst.SetPixel($x, $y, $ink); $counts.ink++ }
    elseif ($LightIsTransparent) { $dst.SetPixel($x, $y, $clear); $counts.clear++ }
    else { $dst.SetPixel($x, $y, $paper); $counts.paper++ }
  }
}
$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force $dir | Out-Null }
$dst.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$src.Dispose(); $dst.Dispose()
"{0}x{1} -> {2}: ink {3}, parchment {4}, transparent {5}" -f $w0, $h0, $Out, $counts.ink, $counts.paper, $counts.clear
