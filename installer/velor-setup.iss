; Inno Setup 6 installer script for Velor (Windows 10/11 x64)
; Build with: iscc installer\velor-setup.iss

#define AppName "Velor"
#ifndef AppVersion
  #define AppVersion "0.12.4"
#endif
#define AppPublisher "Velor Project"
#define AppUrl "https://github.com/nimalekyt-bit/velor"
#define AppExeName "velor.exe"

[Setup]
AppId={{8D6B9E10-7218-4D9C-A7E4-9E0E6F3C5A21}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}/issues
AppUpdatesURL={#AppUrl}/releases
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=velor-setup-v{#AppVersion}-x64
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
DisableWelcomePage=no
SetupIconFile=..\assets\branding\velor.ico
WizardImageFile=..\assets\branding\wizard_banner.bmp
WizardSmallImageFile=..\assets\branding\wizard_small.bmp
WizardImageStretch=yes
UninstallDisplayIcon={app}\{#AppExeName}
CloseApplications=yes
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany={#AppPublisher}
VersionInfoDescription=Velor Setup — Native macOS-Style Shell for Windows
VersionInfoProductName={#AppName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[CustomMessages]
english.AutoStart=Start Velor when I sign in
russian.AutoStart=Запускать Velor при входе в Windows
english.SettingsLink=Velor Settings
russian.SettingsLink=Настройки Velor

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "{cm:AutoStart}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\dist\stage-v{#AppVersion}\velor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\stage-v{#AppVersion}\velor-settings.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\stage-v{#AppVersion}\velor-watchdog.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\stage-v{#AppVersion}\velor-updater.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\stage-v{#AppVersion}\assets\*"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{group}\{cm:SettingsLink}"; Filename: "{app}\velor-settings.exe"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Velor"; ValueData: """{app}\{#AppExeName}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent; Check: not ShouldRelaunch
Filename: "{app}\{#AppExeName}"; Flags: nowait; Check: ShouldRelaunch

[Code]
function ShouldRelaunch: Boolean;
begin
  Result := ExpandConstant('{param:relaunch|0}') = '1';
end;

[UninstallRun]
Filename: "{app}\velor.exe"; Parameters: "--shutdown"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "StopVelor"
