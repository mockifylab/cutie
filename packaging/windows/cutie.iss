; SPDX-License-Identifier: GPL-3.0-or-later
; Copyright (C) 2026 zickrian
;
; Cutie for Windows' setup (Inno Setup 6.6 or newer): for you alone, no administrator, in your own programs
; folder; a Start menu entry, Cutie in Settings → Apps → Installed apps, and Cutie in your sign-in's Run list if you
; want it. In a signed release, beside cutie.exe goes Cutie's identity package (Cutie-identity.msix, signed with it, and
; the pictures its manifest names), which Cutie registers as it starts so Windows lets it read notifications and
; calendars; the uninstaller takes it away (docs/platforms.md).
;
; Over an older Cutie it updates in place: your settings stay where they are (%APPDATA%\Cutie), a running Cutie is
; closed as its own Quit closes it (wherever it runs from) and started again once the new one is in place. Cutie's
; own Update runs it quietly (/VERYSILENT); `winget` does too.
;
; Built by the release workflow:
;   iscc /DVersion=<version> /DSource=<folder with cutie.exe> cutie.iss
; with /DIdentity=<Cutie-identity.msix> when the release is signed (Windows registers no unsigned one);
; signed with /DSign and a sign tool named "cutie" (/Scutie=<command> $f): the uninstaller and the setup both.

#ifndef Version
  #error Pass the version: iscc /DVersion=1.8.0 ...
#endif
#ifndef Source
  #define Source "..\..\target\x86_64-pc-windows-msvc\release"
#endif
; Windows' version fields take four numbers: a test version's 1.9.0-beta.1 is 1.9.0.0.
#if Pos("-", Version) > 0
  #define Numbers Copy(Version, 1, Pos("-", Version) - 1) + ".0"
#else
  #define Numbers Version + ".0"
#endif
; Cutie's id in Windows' list of installed apps: never changes, so each setup finds the one before it.
#define Id "6E7C2A0B-1E5D-4F0C-9B4B-1D8A2F3C7E51"

[Setup]
AppId={{{#Id}}
AppName=Cutie
AppVersion={#Version}
AppVerName=Cutie {#Version}
AppPublisher=zickrian
AppPublisherURL=https://github.com/mockifylab/cutie
AppSupportURL=https://github.com/mockifylab/cutie/issues
AppUpdatesURL=https://github.com/mockifylab/cutie/releases
AppContact=https://github.com/mockifylab/cutie/issues
AppComments=The island at the top of the screen
AppCopyright=Copyright (C) 2026 zickrian
DefaultDirName={localappdata}\Programs\Cutie
DisableDirPage=yes
DisableProgramGroupPage=yes
; Nothing to choose before installing but whether Cutie starts with Windows: that page's Next installs.
DisableReadyPage=yes
PrivilegesRequired=lowest
; x64 only (Cutie isn't built for Arm yet; Windows on Arm runs it as x64).
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 10 from version 2004 (build 19041) and Windows 11; on older Windows, Setup says so ([Messages]) and stops.
MinVersion=10.0.19041
; One setup at a time.
SetupMutex=CutieSetup.zickrian
; Cutie is closed in PrepareToInstall below, not with AppMutex: its message can't be answered in a quiet update and
; comes before Setup could close Cutie itself. What still holds a file then (an AI's hook waiting on Cutie)
; is closed by Windows' Restart Manager, ended if it doesn't close. Cutie is started again by [Run].
CloseApplications=force
RestartApplications=no
OutputDir=.
OutputBaseFilename=cutie-{#Version}-windows-x64-setup
Compression=lzma2/ultra64
LZMAUseSeparateProcess=yes
LZMADictionarySize=65536
SolidCompression=yes
; Windows 11's look, light or dark as Windows is.
WizardStyle=modern dynamic
; Cutie's logo at each scale Windows draws the wizard at (icons.py draws them).
WizardSmallImageFile=wizard\small-58.png,wizard\small-77.png,wizard\small-97.png,wizard\small-116.png,wizard\small-124.png,wizard\small-143.png,wizard\small-159.png
WizardImageFile=wizard\large-202.png,wizard\large-269.png,wizard\large-336.png,wizard\large-403.png,wizard\large-430.png,wizard\large-498.png,wizard\large-534.png
SetupIconFile=cutie.ico
; Settings → Apps → Installed apps: Cutie, its icon, zickrian, the version; its size Setup works out itself.
UninstallDisplayName=Cutie
UninstallDisplayIcon={app}\cutie.exe
; The GPL asks no one to accept it to use Cutie: shown, with no "I accept" to click.
InfoBeforeFile=..\..\LICENSE
; The setup's own Properties → Details.
VersionInfoVersion={#Numbers}
VersionInfoProductVersion={#Numbers}
VersionInfoTextVersion={#Version}
VersionInfoProductTextVersion={#Version}
VersionInfoCompany=zickrian
VersionInfoCopyright=Copyright (C) 2026 zickrian
VersionInfoDescription=Cutie Setup
VersionInfoProductName=Cutie
#ifdef Sign
; The release's signature (.github/workflows/release.yml): on the uninstaller as on the setup.
SignTool=cutie
#endif

[Messages]
WinVersionTooLowError=Cutie needs Windows 10 (version 2004 or newer) or Windows 11.
WizardInfoBefore=License
InfoBeforeLabel=Cutie is free software: you may use, share and change it under the GNU General Public License, version 3 or later.
InfoBeforeClickLabel=There is nothing to accept. Click Next to go on.

[Tasks]
; On by default: Cutie is part of the desktop (GNOME's starts with GNOME), and a Windows tray app is expected to be
; there after a restart. Asked on the first install only: later, Cutie's own "Start with Windows" (its icon's menu,
; Settings) is yours, and an update never changes it.
Name: "startup"; Description: "Start Cutie when you sign in to Windows"; Check: IsFirstInstall

[Files]
Source: "{#Source}\cutie.exe"; DestDir: "{app}"; Flags: ignoreversion
#ifdef Identity
; A signed release's identity package, and its pictures: its files are Cutie's folder's (Windows shows them in its
; privacy settings).
Source: "{#Identity}"; DestDir: "{app}"; DestName: "Cutie-identity.msix"; Flags: ignoreversion
Source: "identity\Assets\*.png"; DestDir: "{app}\Assets"; Flags: ignoreversion
#endif
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
; The notices of what cutie.exe carries of others': the icons (Hairline Icons, the calendar's and the sparkle's
; Lucide shapes) and the assistant's face (bloub's expressions, open-bot-avatar's objects).
Source: "..\..\gnome-extension\NOTICE-hairline-icons.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\gnome-extension\NOTICE-lucide.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\gnome-extension\NOTICE-bloub.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\gnome-extension\NOTICE-open-bot-avatar.txt"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; From before Cutie on Windows was set in Windows' own type: the licence of a font it no longer carries.
Type: files; Name: "{app}\Inter-LICENSE.txt"
; From when the assistant on Windows listened (to Cutie 1.8.2): its speech to text and the model it downloaded.
Type: files; Name: "{app}\cutie-whisper.exe"
Type: filesandordirs; Name: "{localappdata}\Cutie\models"

[Icons]
Name: "{userprograms}\Cutie"; Filename: "{app}\cutie.exe"; Comment: "The island at the top of the screen"

[Registry]
; As Cutie's own "Start with Windows" sets it.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Cutie"; ValueData: """{app}\cutie.exe"""; Tasks: startup; Flags: uninsdeletevalue
; Turned off in Task Manager's Startup apps by an earlier install: on again, as just asked.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueType: none; ValueName: "Cutie"; Tasks: startup; Flags: deletevalue dontcreatekey

[Run]
; Installed by hand: offered, on. Installed quietly (Cutie's own Update, winget): started again only if an Cutie was
; running, as it was closed for the install.
Filename: "{app}\cutie.exe"; Description: "Start Cutie"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\cutie.exe"; Flags: nowait runasoriginaluser; Check: StartsQuietly

[UninstallRun]
; Cutie closed first (CurUninstallStepChanged). Its identity package taken away while its folder is still there.
Filename: "{app}\cutie.exe"; Parameters: "--forget-identity"; Flags: runhidden waituntilterminated; RunOnceId: "ForgetIdentity"
; Its hooks taken out of Claude Code's and Codex's settings, so they never call an Cutie that is gone.
Filename: "{app}\cutie.exe"; Parameters: "--unhook-all"; Flags: runhidden waituntilterminated; RunOnceId: "Unhook"

[UninstallDelete]
; Setups Cutie downloaded to update itself: nothing of yours.
Type: filesandordirs; Name: "{localappdata}\Cutie\updates"
Type: dirifempty; Name: "{localappdata}\Cutie"
Type: dirifempty; Name: "{app}"

[Code]
const
  { The running Cutie holds this from its start to its end (win/mod.rs), and its island is a window of this class. }
  CutieMutex = 'Local\Cutie.zickrian';
  CutieWindow = 'CutieIsland';
  WM_CLOSE = $0010;
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#Id}}_is1';

var
  { Whether an Cutie was running when Setup closed it, and whether the install went through. }
  CutieWasRunning: Boolean;
  Installed: Boolean;

function GetWindowThreadProcessId(Wnd: HWND; var ProcessId: DWORD): DWORD;
  external 'GetWindowThreadProcessId@user32.dll stdcall';

{ Whether Cutie isn't installed yet (not an update, nor a reinstall). }
function IsFirstInstall(): Boolean;
begin
  Result := not RegKeyExists(HKEY_CURRENT_USER, UninstallKey);
end;

{ Whether to start Cutie after a quiet install: only if one was running. }
function StartsQuietly(): Boolean;
begin
  Result := WizardSilent and CutieWasRunning;
end;

{ The next number of a version ("1.10.0"), taken off its front; 0 when there is none. }
function NextNumber(var Rest: String): Integer;
var
  Dot: Integer;
begin
  Dot := Pos('.', Rest);
  if Dot = 0 then
  begin
    Result := StrToIntDef(Rest, 0);
    Rest := '';
  end
  else
  begin
    Result := StrToIntDef(Copy(Rest, 1, Dot - 1), 0);
    Rest := Copy(Rest, Dot + 1, Length(Rest));
  end;
end;

{ 1 when version A is newer than B, -1 when older, 0 when the same, number by number (a test version's
  "-beta.1" left out). }
function CompareVersions(A, B: String): Integer;
var
  I, X, Y: Integer;
begin
  if Pos('-', A) > 0 then
    A := Copy(A, 1, Pos('-', A) - 1);
  if Pos('-', B) > 0 then
    B := Copy(B, 1, Pos('-', B) - 1);
  Result := 0;
  for I := 1 to 4 do
  begin
    X := NextNumber(A);
    Y := NextNumber(B);
    if X <> Y then
    begin
      if X > Y then
        Result := 1
      else
        Result := -1;
      Exit;
    end;
  end;
end;

{ An older setup run by hand over a newer Cutie asks first. Run quietly (winget asked for that version), it goes on. }
function InitializeSetup(): Boolean;
var
  Current: String;
begin
  Result := True;
  if not WizardSilent and RegQueryStringValue(HKEY_CURRENT_USER, UninstallKey, 'DisplayVersion', Current) and
    (CompareVersions(Current, '{#Version}') > 0) then
    Result := SuppressibleMsgBox('Cutie ' + Current + ' is installed, which is newer than this setup''s ' +
      '{#Version}. Put Cutie {#Version} in its place?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

{ Whether an Cutie runs in this session: it holds its mutex from its start to its end. }
function CutieRuns(): Boolean;
begin
  Result := CheckForMutexes(CutieMutex);
end;

{ Waits up to Millis for Cutie to be gone; whether it is. }
function CutieGone(Millis: Integer): Boolean;
var
  Waited: Integer;
begin
  Waited := 0;
  while CutieRuns() and (Waited < Millis) do
  begin
    Sleep(100);
    Waited := Waited + 100;
  end;
  Result := not CutieRuns();
end;

{ Closes a running Cutie, from wherever it runs: as its own Quit does (its window closed, so it puts everything away
  and takes its icon out of the notification area), and ended as Task Manager ends it only if it doesn't answer in
  ten seconds. Whether it is gone. }
function CloseCutie(): Boolean;
var
  Wnd: HWND;
  Pid: DWORD;
  Code: Integer;
begin
  Result := True;
  if not CutieRuns() then
    Exit;
  Wnd := FindWindowByClassName(CutieWindow);
  if Wnd <> 0 then
  begin
    Log('Closing the running Cutie.');
    PostMessage(Wnd, WM_CLOSE, 0, 0);
    if CutieGone(10000) then
      Exit;
    Wnd := FindWindowByClassName(CutieWindow);
    Pid := 0;
    if (Wnd <> 0) and (GetWindowThreadProcessId(Wnd, Pid) <> 0) and (Pid <> 0) then
    begin
      Log('Cutie did not close: ending it.');
      Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /PID ' + IntToStr(Pid), '', SW_HIDE, ewWaitUntilTerminated, Code);
    end;
    { Its window gone, it is ending, and an ending process can't be ended sooner: Cutie 1.8.2, once its assistant
      had been opened, took 7 to 28 s to end on a busy PC. Waited for, rather than the update given up. }
    Result := CutieGone(60000);
    Exit;
  end;
  { Starting (its window not made yet): a moment more. }
  Result := CutieGone(5000);
end;

{ Called once you click Install, before Windows is asked which programs hold Cutie's files. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  CutieWasRunning := CutieRuns();
  if not CloseCutie() then
    Result := 'Cutie is still running. Quit it from its icon in the notification area (Quit Cutie), then run ' +
      'Setup again.';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    Installed := True;
end;

{ An install that didn't go through after Cutie was closed for it: the Cutie in place started again, as it was. }
procedure DeinitializeSetup();
var
  Code: Integer;
begin
  // Nested: the app's folder is known only once Setup got as far as closing Cutie.
  if CutieWasRunning and not Installed then
    if FileExists(ExpandConstant('{app}\cutie.exe')) then
      ExecAsOriginalUser(ExpandConstant('{app}\cutie.exe'), '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
  Command: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    { Cutie closed before its files go; one that can't be closed is ended, as the uninstall can't wait for it. }
    if not CloseCutie() then
      Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM cutie.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end
  else if CurUninstallStep = usPostUninstall then
  begin
    { Cutie's own Run entry (its "Start with Windows"), when it starts this Cutie, and Task Manager's record of it. }
    if RegQueryStringValue(HKEY_CURRENT_USER, RunKey, 'Cutie', Command) and
      (Pos(Lowercase(ExpandConstant('{app}\cutie.exe')), Lowercase(Command)) > 0) then
      RegDeleteValue(HKEY_CURRENT_USER, RunKey, 'Cutie');
    if not RegValueExists(HKEY_CURRENT_USER, RunKey, 'Cutie') then
      RegDeleteValue(HKEY_CURRENT_USER, ApprovedKey, 'Cutie');
    { Kept unless you say otherwise (and always when uninstalled quietly): installed again, Cutie is as it was. }
    if SuppressibleMsgBox('Remove your Cutie settings, reminders and events, and what Cutie keeps on this computer ' +
      '(clipboard history, lyrics) too?' + #13#10#13#10 + 'Choose No to find them as they were ' +
      'if you install Cutie again.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
    begin
      DelTree(ExpandConstant('{userappdata}\Cutie'), True, True, True);
      DelTree(ExpandConstant('{localappdata}\Cutie'), True, True, True);
    end;
  end;
end;
