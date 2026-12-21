#ifndef AppVersion
  #define AppVersion "0.6.6"
#endif
#ifndef AllowX64Only
  #define AllowX64Only "0"
#endif

[Setup]
AppId={{8F3B6D41-7C2E-4A95-B1D8-6E40A92F5C17}
AppName=Pro MAX
AppVerName=Pro MAX v{#AppVersion}
AppVersion={#AppVersion}
AppPublisher=GoodbyeDPI Turkey Project
AppPublisherURL=https://github.com/iamflyingfish/GoodbyeDPIproMaX
AppSupportURL=https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases
AppUpdatesURL=https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest
AppComments=Discord ve erişim sorunu yaşanan siteler için masaüstü aracı
DefaultDirName={autopf}\GoodbyeDPI Pro MAX
DefaultGroupName=GoodbyeDPI Pro MAX
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
PrivilegesRequired=admin
OutputDir=.
OutputBaseFilename=ProMAX-Setup
SetupIconFile=core\app.ico
WizardSmallImageFile=core\wizard_small.bmp
DisableWelcomePage=no
UninstallDisplayIcon={app}\GoodbyeDPI_ProMAX.exe
UninstallDisplayName=GoodbyeDPI Pro MAX
VersionInfoVersion={#AppVersion}.0
VersionInfoTextVersion={#AppVersion}
VersionInfoProductVersion={#AppVersion}.0
VersionInfoProductTextVersion={#AppVersion}
VersionInfoCompany=GoodbyeDPI Turkey Project
VersionInfoDescription=Pro MAX Kurulum
VersionInfoProductName=Pro MAX
VersionInfoCopyright=Copyright (c) 2026 GoodbyeDPI Turkey
Compression=lzma2
SolidCompression=no
WizardStyle=modern
CloseApplications=yes
CloseApplicationsFilter=GoodbyeDPI_ProMAX.exe,goodbyedpi.exe
RestartApplications=no
RestartIfNeededByRun=no
UsePreviousAppDir=yes
UsePreviousTasks=yes
DirExistsWarning=no
ShowLanguageDialog=no

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

[Messages]
WelcomeLabel1=Pro MAX Kurulumu
WelcomeLabel2=Bu sihirbaz bilgisayarınıza Pro MAX v{#AppVersion} sürümünü kurar.%n%nKurulum mevcut ayarlarınızı ve hesap oturumunuzu korur.

[Tasks]
Name: "desktopicon"; Description: "Masaüstü kısayolu oluştur"; GroupDescription: "Kısayollar:"
Name: "launchafter"; Description: "Kurulum bitince Pro MAX'i aç"; GroupDescription: "Ek seçenekler:"

[Files]
Source: "GoodbyeDPI_ProMAX.exe"; DestDir: "{app}"; Flags: ignoreversion
#if AllowX64Only == "1"
Source: "core\*"; DestDir: "{app}\core"; Excludes: "github_token.txt,update_url.txt,winws.exe,cygwin1.dll,app.manifest,GoodbyeDPI_Cert.cer,version.json,discord_whitelist.txt,wizard_small.bmp,*.tmp,*.old*,*.running*,x86\*"; Flags: ignoreversion recursesubdirs createallsubdirs
#else
Source: "core\*"; DestDir: "{app}\core"; Excludes: "github_token.txt,update_url.txt,winws.exe,cygwin1.dll,app.manifest,GoodbyeDPI_Cert.cer,version.json,discord_whitelist.txt,wizard_small.bmp,*.tmp,*.old*,*.running*"; Flags: ignoreversion recursesubdirs createallsubdirs
#endif
Source: "core\discord_whitelist.txt"; DestDir: "{tmp}"; Flags: deleteafterinstall

[Icons]
Name: "{group}\GoodbyeDPI Pro MAX"; Filename: "{app}\GoodbyeDPI_ProMAX.exe"; IconFilename: "{app}\core\app.ico"
Name: "{group}\GoodbyeDPI Pro MAX Kaldır"; Filename: "{uninstallexe}"
Name: "{autodesktop}\GoodbyeDPI Pro MAX"; Filename: "{app}\GoodbyeDPI_ProMAX.exe"; IconFilename: "{app}\core\app.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\GoodbyeDPI_ProMAX.exe"; Description: "Pro MAX'i başlat"; Flags: nowait postinstall skipifsilent runascurrentuser; Tasks: launchafter

[UninstallDelete]
Type: filesandordirs; Name: "{app}\logs"
Type: files; Name: "{app}\GoodbyeDPI_ProMAX.exe.old"
Type: files; Name: "{app}\GoodbyeDPI_ProMAX_old.exe"

[Code]
const
  SW_RESTORE = 9;
  HWND_TOPMOST = -1;
  HWND_NOTOPMOST = -2;
  SWP_NOMOVE = $0002;
  SWP_NOSIZE = $0001;
  SWP_SHOWWINDOW = $0040;

var
  BroughtToFrontOnce: Boolean;

function ShowWindow(hWnd: HWND; nCmdShow: Integer): BOOL;
  external 'ShowWindow@user32.dll stdcall';
function SetWindowPos(hWnd: HWND; hWndInsertAfter: HWND; X, Y, cx, cy: Integer; uFlags: UINT): BOOL;
  external 'SetWindowPos@user32.dll stdcall';
function BringWindowToTop(hWnd: HWND): BOOL;
  external 'BringWindowToTop@user32.dll stdcall';
function SetForegroundWindow(hWnd: HWND): BOOL;
  external 'SetForegroundWindow@user32.dll stdcall';
function GetForegroundWindow(): HWND;
  external 'GetForegroundWindow@user32.dll stdcall';
function GetWindowThreadProcessId(hWnd: HWND; var lpdwProcessId: DWORD): DWORD;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function AttachThreadInput(idAttach, idAttachTo: DWORD; fAttach: BOOL): BOOL;
  external 'AttachThreadInput@user32.dll stdcall';
function GetCurrentThreadId(): DWORD;
  external 'GetCurrentThreadId@kernel32.dll stdcall';

procedure ForceBringWizardToFront();
var
  H, FgWnd: HWND;
  FgTid, CurTid, UnusedPid: DWORD;
  Attached: Boolean;
begin
  if WizardSilent or (WizardForm = nil) then Exit;
  H := WizardForm.Handle;
  if H = 0 then Exit;

  ShowWindow(H, SW_RESTORE);
  FgWnd := GetForegroundWindow();
  FgTid := 0;
  UnusedPid := 0;
  CurTid := GetCurrentThreadId();
  Attached := False;
  if (FgWnd <> 0) and (FgWnd <> H) then
  begin
    FgTid := GetWindowThreadProcessId(FgWnd, UnusedPid);
    if (FgTid <> 0) and (FgTid <> CurTid) then
      Attached := AttachThreadInput(CurTid, FgTid, True);
  end;
  try
    SetWindowPos(H, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE or SWP_NOSIZE or SWP_SHOWWINDOW);
    SetWindowPos(H, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE or SWP_NOSIZE or SWP_SHOWWINDOW);
    BringWindowToTop(H);
    SetForegroundWindow(H);
  finally
    if Attached then
      AttachThreadInput(CurTid, FgTid, False);
  end;
end;

procedure InitializeWizard();
begin
  BroughtToFrontOnce := False;
  ForceBringWizardToFront();
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if not BroughtToFrontOnce then
  begin
    BroughtToFrontOnce := True;
    ForceBringWizardToFront();
  end;
end;

procedure RunSysHidden(const ExeName, Params: string);
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\' + ExeName), Params, '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

procedure StopAppAndDriver();
begin
  RunSysHidden('taskkill.exe', '/F /IM GoodbyeDPI_ProMAX.exe');
  RunSysHidden('taskkill.exe', '/F /IM goodbyedpi.exe');
  RunSysHidden('sc.exe', 'stop WinDivert');
  RunSysHidden('sc.exe', 'delete WinDivert');
  Sleep(350);
end;

function HasFlagParam(const Flag: string): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    if CompareText(ParamStr(I), Flag) = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

function GetFlagValue(const Flag: string): string;
var
  I: Integer;
begin
  Result := '';
  for I := 1 to ParamCount - 1 do
  begin
    if CompareText(ParamStr(I), Flag) = 0 then
    begin
      Result := ParamStr(I + 1);
      Exit;
    end;
  end;
end;

function NormalizeWinPath(const P: string): string;
var
  S: string;
begin
  S := Lowercase(P);
  StringChangeEx(S, '/', '\', True);
  while (Length(S) > 3) and (S[Length(S)] = '\') do
    Delete(S, Length(S), 1);
  Result := S;
end;

function IsProtectedDirName(const DirName: string): Boolean;
var
  N: string;
begin
  N := Lowercase(DirName);
  Result :=
    (N = '') or (N = 'desktop') or (N = 'downloads') or (N = 'documents') or
    (N = 'belgeler') or (N = 'music') or (N = 'pictures') or (N = 'videos') or
    (N = 'onedrive') or (N = 'program files') or (N = 'program files (x86)') or
    (N = 'programdata') or (N = 'windows') or (N = 'system32') or (N = 'syswow64') or
    (N = 'users') or (N = 'public') or (N = 'appdata') or (N = 'local') or
    (N = 'roaming') or (N = 'temp');
end;

procedure SafeCleanupOldPortableDir(const OldDir, NewAppDir: string);
var
  OldKey, NewKey, SysKey, LeafName: string;
begin
  if OldDir = '' then Exit;
  OldKey := NormalizeWinPath(OldDir);
  NewKey := NormalizeWinPath(NewAppDir);
  if (Length(OldKey) <= 3) or (OldKey = NewKey) then Exit;
  if not DirExists(OldDir) then Exit;
  if FileExists(AddBackslash(OldDir) + 'GoodbyeDPI_GUI.cs') or
     FileExists(AddBackslash(OldDir) + 'compile_promax.ps1') then Exit;
  SysKey := NormalizeWinPath(ExpandConstant('{win}'));
  if (OldKey = SysKey) or (Pos(SysKey + '\', OldKey) = 1) then Exit;
  LeafName := ExtractFileName(RemoveBackslashUnlessRoot(OldDir));
  if IsProtectedDirName(LeafName) then Exit;
  if not FileExists(AddBackslash(OldDir) + 'GoodbyeDPI_ProMAX.exe') then Exit;

  DeleteFile(AddBackslash(OldDir) + 'GoodbyeDPI_ProMAX.exe');
  DeleteFile(AddBackslash(OldDir) + 'GoodbyeDPI_ProMAX_old.exe');
  DeleteFile(AddBackslash(OldDir) + 'GoodbyeDPI_ProMAX.exe.old');
  DeleteFile(AddBackslash(OldDir) + 'ProMAX-Setup.exe');
  DeleteFile(AddBackslash(OldDir) + 'GoodbyeDPI-ProMAX-Setup.exe');
  DeleteFile(AddBackslash(OldDir) + 'GoodbyeDPI_Setup.exe');
end;

procedure MergeWhitelistFile();
var
  DefaultPath, TargetPath, LineText, KeyText: string;
  DefaultLines, ExistingLines, SeenLines, MergedLines: TArrayOfString;
  I, J, Count: Integer;
  Found: Boolean;
begin
  DefaultPath := ExpandConstant('{tmp}\discord_whitelist.txt');
  TargetPath := ExpandConstant('{app}\core\discord_whitelist.txt');
  if not FileExists(DefaultPath) then Exit;
  ForceDirectories(ExpandConstant('{app}\core'));

  if not FileExists(TargetPath) then
  begin
    CopyFile(DefaultPath, TargetPath, False);
    Exit;
  end;

  if not LoadStringsFromFile(TargetPath, ExistingLines) then
  begin
    CopyFile(DefaultPath, TargetPath, False);
    Exit;
  end;
  if not LoadStringsFromFile(DefaultPath, DefaultLines) then Exit;

  Count := 0;
  SetArrayLength(SeenLines, 0);
  SetArrayLength(MergedLines, 0);
  for I := 0 to GetArrayLength(ExistingLines) - 1 do
  begin
    LineText := Trim(ExistingLines[I]);
    if LineText <> '' then
    begin
      KeyText := Lowercase(LineText);
      Found := False;
      for J := 0 to Count - 1 do
      begin
        if SeenLines[J] = KeyText then begin Found := True; Break; end;
      end;
      if not Found then
      begin
        Count := Count + 1;
        SetArrayLength(SeenLines, Count);
        SetArrayLength(MergedLines, Count);
        SeenLines[Count - 1] := KeyText;
        MergedLines[Count - 1] := LineText;
      end;
    end;
  end;
  for I := 0 to GetArrayLength(DefaultLines) - 1 do
  begin
    LineText := Trim(DefaultLines[I]);
    if LineText <> '' then
    begin
      KeyText := Lowercase(LineText);
      Found := False;
      for J := 0 to Count - 1 do
      begin
        if SeenLines[J] = KeyText then begin Found := True; Break; end;
      end;
      if not Found then
      begin
        Count := Count + 1;
        SetArrayLength(SeenLines, Count);
        SetArrayLength(MergedLines, Count);
        SeenLines[Count - 1] := KeyText;
        MergedLines[Count - 1] := LineText;
      end;
    end;
  end;
  SaveStringsToUTF8FileWithoutBOM(TargetPath, MergedLines, False);
end;

procedure CleanupLegacyInstallArtifacts();
var
  AppDir: string;
  FindRec: TFindRec;
begin
  AppDir := AddBackslash(ExpandConstant('{app}'));
  RegDeleteKeyIncludingSubkeys(HKEY_LOCAL_MACHINE, 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\GoodbyeDPIProMAX');
  DeleteFile(AppDir + 'ProMAX-Setup.exe');
  DeleteFile(AppDir + 'GoodbyeDPI_Setup.exe');
  DeleteFile(AppDir + 'GoodbyeDPI-ProMAX-Setup.exe');
  DeleteFile(AppDir + 'GoodbyeDPI_ProMAX.exe.old');
  DeleteFile(AppDir + 'GoodbyeDPI_ProMAX_old.exe');
  if FindFirst(AppDir + '*.old_*', FindRec) then
  begin
    try
      repeat
        if (FindRec.Attributes and FILE_ATTRIBUTE_DIRECTORY) = 0 then
          DeleteFile(AppDir + FindRec.Name);
      until not FindNext(FindRec);
    finally
      FindClose(FindRec);
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopAppAndDriver();
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  OldPortableDir: string;
  ResultCode: Integer;
begin
  if CurStep = ssPostInstall then
  begin
    MergeWhitelistFile();
    CleanupLegacyInstallArtifacts();
    OldPortableDir := GetFlagValue('--cleanup-old');
    if OldPortableDir <> '' then
      SafeCleanupOldPortableDir(OldPortableDir, ExpandConstant('{app}'));
    if HasFlagParam('--auto-install') and WizardSilent then
      Exec(ExpandConstant('{app}\GoodbyeDPI_ProMAX.exe'), '', ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, ResultCode);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  WipeSettings: Boolean;
begin
  if CurUninstallStep = usUninstall then
  begin
    StopAppAndDriver();
    RunSysHidden('schtasks.exe', '/delete /tn "GoodbyeDPI Pro MAX" /f');
    RunSysHidden('netsh.exe', 'advfirewall firewall delete rule name=GoodbyeDPI_ProMAX_Discord_QUIC_Block');
    RegDeleteValue(HKEY_CURRENT_USER, 'SOFTWARE\Microsoft\Windows\CurrentVersion\Run', 'GoodbyeDPI_ProMAX');
    RegDeleteKeyIncludingSubkeys(HKEY_LOCAL_MACHINE, 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\GoodbyeDPIProMAX');
  end
  else if CurUninstallStep = usPostUninstall then
  begin
    WipeSettings := False;
    if not UninstallSilent then
    begin
      WipeSettings := (MsgBox('Kayıtlı kullanıcı ayarlarınız da silinsin mi?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES);
    end;
    if WipeSettings then
    begin
      RegDeleteKeyIncludingSubkeys(HKEY_CURRENT_USER, 'SOFTWARE\GoodbyeDPIProMAX');
    end
    else
    begin
      RegDeleteValue(HKEY_CURRENT_USER, 'SOFTWARE\GoodbyeDPIProMAX', 'AutoStartEnabled');
    end;
  end;
end;
