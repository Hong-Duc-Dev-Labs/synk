# Tạo icon app S.ynk từ hình học của brand\S.ynk-icon.svg (khung bo + 17 chấm) → app\src-tauri\icons\icon.png / icon.ico
# Chạy: powershell -File brand\tao-icon.ps1   (không cần cài gì, dùng System.Drawing có sẵn trong Windows)
Add-Type -AssemblyName System.Drawing
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'app\src-tauri\icons'

# toạ độ gốc trong file SVG của logo
$cx = 171.99; $cy = 147.68; $h = 73.62; $vx = 98.39; $vy = 74.06; $vw = 147.22
$green = [Drawing.Color]::FromArgb(0x5c, 0xfb, 0x78); $off = [Drawing.Color]::FromArgb(0x2a, 0x2d, 0x3a)
$bg = [Drawing.Color]::FromArgb(0x0d, 0x0e, 0x13)
# 17 chấm: x, y, sáng(1)/tắt(0) — chép từ SVG
$dots = @(
  @(141.22,110.89,0),@(161.74,110.89,1),@(182.25,110.89,1),@(202.77,110.89,1),
  @(141.22,129.28,1),@(202.77,129.28,0),
  @(141.22,147.68,0),@(161.74,147.68,1),@(182.25,147.68,1),@(202.77,147.68,0),
  @(141.22,166.07,0),@(182.25,166.07,0),@(202.77,166.07,1),
  @(141.22,184.47,1),@(161.74,184.47,1),@(182.25,184.47,1),@(202.77,184.47,0))

function Draw-Master([int]$n) {
  $bmp = New-Object Drawing.Bitmap $n, $n, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = 'AntiAlias'; $g.Clear([Drawing.Color]::Transparent)
  $s = $n / $vw
  $toPt = { param($x, $y) New-Object Drawing.PointF ([float](($cx + $x * $h - $vx) * $s)), ([float](($cy + $y * $h - $vy) * $s)) }
  # 1/8 khung (chuẩn hoá theo tâm, nửa cạnh = 1), lặp đối xứng ra 8 đoạn
  $a = 0.2842; $b = 0.99457; $d = 0.5928; $k = 0.79367
  $q = @(@(1,0),@(1,-$a),@($b,-$d),@($k,-$k),@($d,-$b),@($a,-1),@(0,-1))
  $path = New-Object Drawing.Drawing2D.GraphicsPath
  foreach ($r in 0..3) {
    $pts = foreach ($p in $q) {
      $x = $p[0]; $y = $p[1]
      switch ($r) { 0 { ,@($x,$y) } 1 { ,@($y,-$x) } 2 { ,@(-$x,-$y) } 3 { ,@(-$y,$x) } }
    }
    $f = foreach ($p in $pts) { & $toPt $p[0] $p[1] }
    $path.AddBeziers([Drawing.PointF[]]$f)
  }
  $path.CloseFigure()
  $g.FillPath((New-Object Drawing.SolidBrush $bg), $path)
  $rr = 7.52 * $s
  foreach ($t in $dots) {
    $br = New-Object Drawing.SolidBrush ($(if ($t[2]) { $green } else { $off }))
    $g.FillEllipse($br, [float](($t[0] - $vx) * $s - $rr), [float](($t[1] - $vy) * $s - $rr), [float](2 * $rr), [float](2 * $rr))
  }
  $g.Dispose(); $bmp
}

function Resize($src, [int]$n) {
  $bmp = New-Object Drawing.Bitmap $n, $n, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.CompositingQuality = 'HighQuality'
  $g.DrawImage($src, 0, 0, $n, $n); $g.Dispose(); $bmp
}

$master = Draw-Master 2048
New-Item -ItemType Directory -Force $out | Out-Null
$png512 = Resize $master 512
$png512.Save((Join-Path $out 'icon.png'), [Drawing.Imaging.ImageFormat]::Png)
Copy-Item (Join-Path $out 'icon.png') (Join-Path $PSScriptRoot 'S.ynk-icon-512.png') -Force

# .ico chứa PNG từng cỡ (Windows Vista trở lên đọc được)
$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$blobs = foreach ($n in $sizes) {
  $ms = New-Object IO.MemoryStream; (Resize $master $n).Save($ms, [Drawing.Imaging.ImageFormat]::Png); , $ms.ToArray()
}
$fs = [IO.File]::Create((Join-Path $out 'icon.ico')); $w = New-Object IO.BinaryWriter $fs
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$ofs = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $n = $sizes[$i]; $len = $blobs[$i].Length
  $w.Write([byte]($n % 256)); $w.Write([byte]($n % 256)); $w.Write([byte]0); $w.Write([byte]0)
  $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$len); $w.Write([uint32]$ofs); $ofs += $len
}
foreach ($bl in $blobs) { $w.Write($bl) }
$w.Close()
Write-Host "Xong: $out\icon.png (512) + icon.ico ($($sizes -join ', ') px)"
