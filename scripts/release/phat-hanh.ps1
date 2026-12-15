# Phát hành S.ynk — theo _QUY-CHUAN-RUST\QUY-CHUAN.md mục B1. MỖI LẦN VÁ / FIX XONG chạy lệnh này:
#   powershell -ExecutionPolicy Bypass -File tools\phat-hanh.ps1 -ghichu "Sửa tab Thiết bị khớp web"
# Tuỳ chọn: -tinhnang (1.0.x -> 1.1.0) · -khongcai (chỉ xuất gói, không cài đè) · -ver 1.0.5 (đặt số tay).
# Bước nào lỗi thì dừng; chỉ cài đè khi build + đóng gói đã xong.
param(
  [Parameter(Mandatory = $true)][string]$ghichu,
  [switch]$tinhnang,
  [switch]$khongcai,
  [string]$ver = ''
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$rs = $root
function Buoc($s) { Write-Host ""; Write-Host "== $s" -ForegroundColor Cyan }
function Loi($s) { Write-Host "THẤT BẠI: $s" -ForegroundColor Red; exit 1 }
# Get-FileHash có thể thiếu trên PowerShell tối giản → băm thẳng bằng .NET
function HashFile([string]$p) {
  $sha = [Security.Cryptography.SHA256]::Create()
  try {
    $fs = [IO.File]::OpenRead($p)
    try { ($sha.ComputeHash($fs) | ForEach-Object { $_.ToString('x2') }) -join '' } finally { $fs.Dispose() }
  } finally { $sha.Dispose() }
}

# ---- công cụ
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
  "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 7\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { Loi "chưa cài Inno Setup (xem QUY-CHUAN.md B2)" }
$py = (Get-Command py -ErrorAction SilentlyContinue) ; $pyArgs = @('-3', '-I')
if (-not $py) { $py = Get-Command python -ErrorAction Stop; $pyArgs = @('-I') }

# ---- 1. kiểm tra build + test với số cũ
Buoc "1. Kiểm tra build + test"
Push-Location $rs
cargo build --release -p synk; if ($LASTEXITCODE) { Pop-Location; Loi "build lỗi" }
cargo test --release -p synk-core; if ($LASTEXITCODE) { Pop-Location; Loi "test lỗi" }
Pop-Location

# ---- 2. tăng phiên bản
Buoc "2. Tăng phiên bản"
$toml = Join-Path $rs 'Cargo.toml'
$t = [IO.File]::ReadAllText($toml)
if ($t -notmatch '(?ms)\[workspace\.package\].*?^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"') { Loi "không đọc được version trong $toml" }
$cu = "$($Matches[1]).$($Matches[2]).$($Matches[3])"
if (-not $ver) {
  $a = [int]$Matches[1]; $b = [int]$Matches[2]; $c = [int]$Matches[3]
  $ver = if ($tinhnang) { "$a.$($b + 1).0" } else { "$a.$b.$($c + 1)" }
}
$p = $ver.Split('.')
$t = [regex]::Replace($t, '(?ms)(\[workspace\.package\].*?^version\s*=\s*")[^"]+(")', "`${1}$ver`${2}", 1)
[IO.File]::WriteAllText($toml, $t, (New-Object Text.UTF8Encoding $false))
$rc = Join-Path $rs 'crates\synk\synk.rc'
$r = [IO.File]::ReadAllText($rc)
$r = $r -replace '(FILEVERSION|PRODUCTVERSION) \d+,\d+,\d+,\d+', "`$1 $($p[0]),$($p[1]),$($p[2]),0"
$r = $r -replace '("(FileVersion|ProductVersion)", ")[^"]+"', "`${1}$ver`""
[IO.File]::WriteAllText($rc, $r, (New-Object Text.UTF8Encoding $false))
$cl = Join-Path $rs 'CHANGELOG.md'
$c = [IO.File]::ReadAllText($cl)
$muc = "## [$ver] — $(Get-Date -Format 'yyyy-MM-dd')`n`n- $ghichu`n`n"
$i = $c.IndexOf('## [')
if ($c.Contains("## [$ver]")) { Write-Host "  CHANGELOG đã có mục $ver (chạy lại)" } else { $c = if ($i -ge 0) { $c.Insert($i, $muc) } else { $c + "`n" + $muc } }
[IO.File]::WriteAllText($cl, $c, (New-Object Text.UTF8Encoding $true))
Write-Host "  $cu -> $ver"

# ---- 3. build lại với số mới
Buoc "3. Build release $ver"
Push-Location $rs
cargo build --release -p synk; if ($LASTEXITCODE) { Pop-Location; Loi "build $ver lỗi (số đã tăng trong Cargo.toml / synk.rc / CHANGELOG — sửa lỗi rồi chạy lại với -ver $ver)" }
Pop-Location
$built = if ($env:CARGO_TARGET_DIR) { Join-Path $env:CARGO_TARGET_DIR 'release\synk.exe' } else { Join-Path $rs 'target\release\synk.exe' }

# ---- 4. bộ phát hành
Buoc "4. Đóng gói vào release\$ver\"
$out = Join-Path $root "release\$ver"
New-Item -ItemType Directory -Force $out | Out-Null
$exe = Join-Path $out 'S.ynk.exe'
Copy-Item $built $exe -Force
& $iscc /Q "/DAppVer=$ver" "/DExe=$exe" "/DOut=$out" (Join-Path $PSScriptRoot 'phat-hanh\synk.iss')
if ($LASTEXITCODE) { Loi "Inno Setup lỗi" }
$setup = Join-Path $out "S.ynk-Setup-v$ver.exe"
$tmp = Join-Path $env:TEMP "synk-zip-$ver"; Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory $tmp | Out-Null
Copy-Item $exe $tmp
Set-Content (Join-Path $tmp 'DOC-TRUOC.txt') "S.ynk $ver - ban chay khong can cai. Giai nen roi mo S.ynk.exe.`r`nMuon cai (Start menu, tu chay, go cai trong Settings): dung S.ynk-Setup-v$ver.exe." -Encoding UTF8
$zip = Join-Path $out 'S.ynk-windows-amd64.zip'
Compress-Archive -Path "$tmp\*" -DestinationPath $zip -Force
Remove-Item $tmp -Recurse -Force
$src = Join-Path $out "S.ynk-v$ver-source.zip"
& $py.Source @pyArgs (Join-Path $PSScriptRoot 'phat-hanh\nguon-zip.py') $src; if ($LASTEXITCODE) { Loi "zip mã nguồn lỗi" }
$sums = foreach ($f in @($setup, $zip, $exe, $src)) { "$(HashFile $f)  $(Split-Path $f -Leaf)" }
Set-Content (Join-Path $out 'checksums.txt') $sums -Encoding ASCII
Set-Content (Join-Path $out 'GHI-CHU.md') "# S.ynk $ver — $(Get-Date -Format 'dd/MM/yyyy HH:mm'), máy $env:COMPUTERNAME`n`n$ghichu`n`nFile: $(($sums | ForEach-Object { ($_ -split '  ')[1] }) -join ' · ')`n" -Encoding UTF8
Get-ChildItem $out | Format-Table Name, @{n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } } -AutoSize

# ---- 5–6. cài đè + xác nhận
$ketqua = 'chưa cài (-khongcai)'
if (-not $khongcai) {
  Buoc "5. Cài đè bản đang dùng"
  # KHÔNG dùng Start-Process -Wait: nó chờ cả app do bộ cài mở ra → treo mãi
  $pr = [Diagnostics.Process]::Start($setup, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'); $pr.WaitForExit()
  if ($pr.ExitCode) { Loi "bộ cài trả mã $($pr.ExitCode) — thường do S.ynk đang chạy bằng quyền admin: thoát S.ynk ở khay rồi chạy lại với -ver $ver" }
  Buoc "6. Xác nhận app đang chạy đúng $ver"
  $dst = Join-Path $env:LOCALAPPDATA 'Programs\S.ynk\S.ynk.exe'
  $run = $null
  for ($k = 0; $k -lt 60 -and -not $run; $k++) { Start-Sleep -Milliseconds 500; $run = Get-CimInstance Win32_Process -Filter "Name='S.ynk.exe'" | Select-Object -First 1 }
  $fv = (Get-Item $dst).VersionInfo.ProductVersion
  if (-not $run) { Loi "app không tự mở lại trong 30 s sau khi cài (file cài: $fv)" }
  if (-not $run.ExecutablePath) { Loi "không đọc được exe của S.ynk đang chạy (PID $($run.ProcessId), thường là bản chạy quyền admin) — thoát S.ynk ở khay rồi mở lại. File đã cài: $fv" }
  $rv = (Get-Item $run.ExecutablePath).VersionInfo.ProductVersion
  if ($run.ExecutablePath -ne $dst -or $rv -ne $ver) { Loi "đang chạy $($run.ExecutablePath) bản $rv, không phải $dst bản $ver" }
  $ketqua = "đã cài đè, app đang chạy $rv"
  Write-Host "  OK: $ketqua" -ForegroundColor Green
}

# ---- 7. ghi sổ
$tt = Join-Path $root 'TIEP-TUC.md'
$s = if (Test-Path $tt) { [IO.File]::ReadAllText($tt) } else { "# S.ynk — tiếp tục`n" }
$line = "`n## $(Get-Date -Format 'dd/MM HH:mm') — PHÁT HÀNH $ver (``release\$ver\``) — $ketqua`n- $ghichu`n"
$i = $s.IndexOf("`n## ")
$s = if ($i -ge 0) { $s.Insert($i, $dong) } else { $s + $dong }
[IO.File]::WriteAllText($tt, $s, (New-Object Text.UTF8Encoding $true))
Write-Host ""; Write-Host "XONG S.ynk $ver — $ketqua" -ForegroundColor Green
