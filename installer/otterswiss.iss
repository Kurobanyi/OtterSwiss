; Script de Inno Setup para OtterSwiss. Compilar desde Inno Setup Compiler (Ctrl+F9)
; o con: iscc installer\otterswiss.iss

#define MyAppName "OtterSwiss"
#define MyAppExeName "otter_swiss.exe"
#define MyPlayerExeName "otterswiss-player.exe"
#define SourceExe "..\target\release\" + MyAppExeName
#define VerMajor 0
#define VerMinor 0
#define VerRev 0
#define VerBuild 0
#expr ParseVersion(SourceExe, VerMajor, VerMinor, VerRev, VerBuild)
#define MyAppVersion Str(VerMajor) + "." + Str(VerMinor) + "." + Str(VerRev)
#define MyAppPublisher "OtterSwiss"
#define MyAppURL "https://github.com/Kurobanyi/OtterSwiss"

[Setup]
AppId={{8E92D6E1-4F2A-4D8B-A10F-3B57C9F6E2A1}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} v{#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\dist
OutputBaseFilename=OtterSwiss-Setup-v{#MyAppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\brand\icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductName={#MyAppName}
VersionInfoCompany={#MyAppPublisher}
MinVersion=10.0.17763

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "videomenu"; Description: "Integrar 'Reproducir con OtterSwiss (Interpolado)' en el menú contextual de videos"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\{#MyPlayerExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer"; ValueType: string; ValueData: "Reproducir con OtterSwiss (Interpolado)"; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyPlayerExeName},0"; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Single"; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer\command"; ValueType: string; ValueData: """{app}\{#MyPlayerExeName}"" ""%1"""; Tasks: videomenu; Flags: uninsdeletekey

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--rollback"; RunOnceId: "OtterSwissRollback"; Flags: runhidden skipifdoesntexist; Check: IsRollbackConfirmed

[Code]
function IsRollbackConfirmed: Boolean;
begin
  if WizardSilent then
  begin
    Result := False;
    exit;
  end;
  if ActiveLanguage = 'spanish' then
    Result := MsgBox('¿Quieres revertir los ajustes de optimización antes de desinstalar OtterSwiss?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES
  else
    Result := MsgBox('Do you want to revert optimization settings before uninstalling OtterSwiss?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
end;