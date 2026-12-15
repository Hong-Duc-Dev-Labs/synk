; Bộ cài S.ynk (Inno Setup 7) — theo _QUY-CHUAN-RUST\QUY-CHUAN.md mục B2.
; Biên dịch bằng tools\phat-hanh.ps1 (truyền /DAppVer=… /DExe=… /DOut=…), không chạy tay.
; Cài cho người dùng hiện tại, không cần admin, vào %LOCALAPPDATA%\Programs\S.ynk — cùng chỗ bộ cài PowerShell cũ → thay tại chỗ.
; Cài đặt người dùng ở %LOCALAPPDATA%\S.ynk\ KHÔNG nằm trong thư mục cài → luôn được giữ.

#ifndef AppVer
  #define AppVer "0.0.0"
#endif
#ifndef Exe
  #define Exe "S.ynk.exe"
#endif
#ifndef Out
  #define Out "."
#endif

[Setup]
; AppId cố định — ĐỪNG ĐỔI (đổi = Windows coi là app khác, không thay bản cũ)
AppId={{6E0B4C1A-5D2F-4C8E-9B1A-53594E4B0001}
AppName=S.ynk
AppVersion={#AppVer}
AppVerName=S.ynk {#AppVer}
AppPublisher=MHK
VersionInfoVersion={#AppVer}
VersionInfoProductName=S.ynk
DefaultDirName={localappdata}\Programs\S.ynk
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableWelcomePage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#Out}
OutputBaseFilename=S.ynk-Setup-v{#AppVer}
SetupIconFile=..\..\crates\synk\synk.ico
UninstallDisplayIcon={app}\S.ynk.exe
UninstallDisplayName=S.ynk
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; app khay chạy nền → tự tắt trong [Code], không hỏi
CloseApplications=no
RestartApplications=no

[Messages]
SetupAppTitle=Cài S.ynk
SetupWindowTitle=Cài S.ynk {#AppVer}
FinishedHeadingLabel=Đã cài xong S.ynk {#AppVer}
FinishedLabelNoIcons=S.ynk đã được cài. Cài đặt của bạn giữ nguyên.
FinishedLabel=S.ynk đã được cài. Cài đặt của bạn giữ nguyên.
ClickFinish=Bấm Finish để đóng.
SelectTasksLabel2=Chọn thêm rồi bấm Install:
ButtonInstall=&Cài
ButtonFinish=&Xong
ButtonNext=&Tiếp >
ButtonCancel=Huỷ
StatusExtractFiles=Đang chép file…
StatusClosingApplications=Đang tắt S.ynk…
RunEntryExec=Mở S.ynk

[Tasks]
Name: "desktop"; Description: "Lối tắt ngoài Desktop"
Name: "autostart"; Description: "Tự chạy cùng Windows (ẩn dưới khay)"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "S.ynk.exe"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\S.ynk"; Filename: "{app}\S.ynk.exe"; Comment: "S.ynk - tháo ổ an toàn, số liệu máy, thiết bị, hiện phím"
Name: "{userdesktop}\S.ynk"; Filename: "{app}\S.ynk.exe"; Tasks: desktop

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "S.ynk"; ValueData: """{app}\S.ynk.exe"" --tray"; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\S.ynk.exe"; Description: "Mở S.ynk"; Flags: nowait postinstall skipifsilent
; cài lặng lẽ (phat-hanh.ps1 cài đè) → vẫn mở lại app
Filename: "{app}\S.ynk.exe"; Flags: nowait; Check: WizardSilent

[UninstallRun]
Filename: "{cmd}"; Parameters: "/C taskkill /F /IM S.ynk.exe"; Flags: runhidden; RunOnceId: "TatSynk"

[Code]
procedure TatApp();
var R: Integer;
begin
  Exec(ExpandConstant('{cmd}'), '/C taskkill /F /IM S.ynk.exe', '', SW_HIDE, ewWaitUntilTerminated, R);
  Sleep(800);
end;

function ConChay(): Boolean;
var R: Integer;
begin
  // find trả 0 khi còn dòng S.ynk.exe trong tasklist
  Exec(ExpandConstant('{cmd}'), '/C tasklist /FI "IMAGENAME eq S.ynk.exe" /NH | find /I "S.ynk.exe" >nul', '', SW_HIDE, ewWaitUntilTerminated, R);
  Result := (R = 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  TatApp();
  if ConChay() then begin
    // thường do S.ynk đang chạy bằng quyền admin — bộ cài quyền thường không tắt được
    Result := 'S.ynk đang chạy (có thể với quyền admin) nên bộ cài không tắt được. Bấm chuột phải icon S.ynk ở khay > Thoát, rồi chạy lại bộ cài.';
    exit;
  end;
  // bộ cài PowerShell cũ (1.0.0–1.0.4): bỏ mục gỡ cài riêng của nó + file gỡ cũ, để Settings › Apps chỉ còn 1 dòng S.ynk
  RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\S.ynk');
  DeleteFile(ExpandConstant('{localappdata}\Programs\S.ynk\go-cai-dat.ps1'));
  Result := '';
end;
