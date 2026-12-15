# S.ynk — chạy / build app Tauri (giai đoạn 2).
#   .\chay.ps1          build bản thật → ..\BAN-CHAY\S.ynk.exe (bấm đúp chạy, không cần cài gì thêm trên Win11)
#   .\chay.ps1 dev      chạy bản dev: Vite (sửa giao diện thấy ngay) + cửa sổ Tauri
#   .\chay.ps1 ui       chỉ mở giao diện trong trình duyệt với dữ liệu giả (http://localhost:1420)
# Cần: Node (winget OpenJS.NodeJS.LTS), Rust + VS Build Tools (xem TIEP-TUC.md mục "Cài đặt từng máy").
param([string]$mode = 'build')
$here = $PSScriptRoot
$env:Path = "C:\Program Files\nodejs;$env:USERPROFILE\.cargo\bin;$env:Path"
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\synk-target\app"   # thư mục build để ở ổ C (nhanh, không làm đầy ổ T7)

Push-Location $here
try {
  if (-not (Test-Path node_modules)) { npm install --no-fund --no-audit }
  switch ($mode) {
    'ui' { npm run dev }
    'dev' {
      $vite = Start-Process "C:\Program Files\nodejs\node.exe" -ArgumentList 'node_modules/vite/bin/vite.js' -PassThru -NoNewWindow
      try { Push-Location src-tauri; cargo run; Pop-Location } finally { Stop-Process -Id $vite.Id -ErrorAction SilentlyContinue }
    }
    default {
      npm run build; if ($LASTEXITCODE) { throw 'Build giao diện lỗi' }
      Push-Location src-tauri; cargo build --release --features custom-protocol; $rc = $LASTEXITCODE; Pop-Location
      if ($rc) { throw 'Build Rust lỗi' }
      $dst = Join-Path $here '..\BAN-CHAY'
      New-Item -ItemType Directory -Force $dst | Out-Null
      Copy-Item "$env:CARGO_TARGET_DIR\release\synk.exe" (Join-Path $dst 'S.ynk.exe') -Force
      $mb = [math]::Round((Get-Item (Join-Path $dst 'S.ynk.exe')).Length / 1MB, 1)
      Write-Host "Xong: BAN-CHAY\S.ynk.exe ($mb MB)"
      # bản để CHẠY nằm ở ổ C: chạy exe từ ổ T7 thì chính S.ynk giữ ổ, không tháo được
      $run = Join-Path $env:LOCALAPPDATA 'S.ynk'
      New-Item -ItemType Directory -Force $run | Out-Null
      try {
        Copy-Item "$env:CARGO_TARGET_DIR\release\synk.exe" (Join-Path $run 'S.ynk.exe') -Force -ErrorAction Stop
        Write-Host "Bản chạy (ổ C): $run\S.ynk.exe"
      } catch { Write-Host "Chưa chép được ra $run (S.ynk đang mở?) — tắt S.ynk rồi build lại" }
    }
  }
} finally { Pop-Location }
