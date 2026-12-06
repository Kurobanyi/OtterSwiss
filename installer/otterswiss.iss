; Script de Inno Setup para OtterSwiss. Compilar desde Inno Setup Compiler (Ctrl+F9)
; o con: iscc installer\otterswiss.iss

#define MyAppName "OtterSwiss"
#define MyAppExeName "otter_swiss.exe"
#define MyPlayerExeName "otterswiss-player.exe"
#define MyAudioExeName "otterswiss-audio.exe"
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

[CustomMessages]
spanish.TaskVideoMenu=Integrar 'Reproducir con OtterSwiss (Interpolado)' en el menú de videos
english.TaskVideoMenu=Add 'Play with OtterSwiss (Interpolated)' to video context menu
spanish.TaskAudioMenu=Integrar 'Reproducir con OtterSwiss Audio' en el menú de música y carpetas
english.TaskAudioMenu=Add 'Play with OtterSwiss Audio' to music and folder context menu
spanish.MenuPlayVideo=Reproducir con OtterSwiss (Interpolado)
english.MenuPlayVideo=Play with OtterSwiss (Interpolated)
spanish.MenuPlayAudio=Reproducir con OtterSwiss Audio
english.MenuPlayAudio=Play with OtterSwiss Audio
spanish.MenuPlayFolder=Reproducir carpeta con OtterSwiss Audio
english.MenuPlayFolder=Play folder with OtterSwiss Audio

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "videomenu"; Description: "{cm:TaskVideoMenu}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "audiomenu"; Description: "{cm:TaskAudioMenu}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\{#MyPlayerExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\{#MyAudioExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\OtterSwiss Audio"; Filename: "{app}\{#MyAudioExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
; Menú de Videos (OtterSwiss Player)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer"; ValueType: string; ValueData: "{cm:MenuPlayVideo}"; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyPlayerExeName},0"; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Single"; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\video\shell\OtterSwissPlayer\command"; ValueType: string; ValueData: """{app}\{#MyPlayerExeName}"" ""%1"""; Tasks: videomenu; Flags: uninsdeletekey

; Menú de Música y Carpetas (OtterSwiss Audio)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\audio\shell\OtterSwissAudio"; ValueType: string; ValueData: "{cm:MenuPlayAudio}"; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\audio\shell\OtterSwissAudio"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAudioExeName},0"; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\audio\shell\OtterSwissAudio"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Single"; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\audio\shell\OtterSwissAudio\command"; ValueType: string; ValueData: """{app}\{#MyAudioExeName}"" ""%1"""; Tasks: audiomenu; Flags: uninsdeletekey

Root: HKCU; Subkey: "Software\Classes\Directory\shell\OtterSwissAudioFolder"; ValueType: string; ValueData: "{cm:MenuPlayFolder}"; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OtterSwissAudioFolder"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAudioExeName},0"; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\OtterSwissAudioFolder\command"; ValueType: string; ValueData: """{app}\{#MyAudioExeName}"" ""%1"""; Tasks: audiomenu; Flags: uninsdeletekey

; Asociaciones directas de Música y Abrir con
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAudioExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "OtterSwiss Audio"; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAudioExeName}\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAudioExeName}"" ""%1"""; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAudioExeName}\SupportedTypes"; ValueType: string; ValueName: ".mp3"; ValueData: ""; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAudioExeName}\SupportedTypes"; ValueType: string; ValueName: ".flac"; ValueData: ""; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAudioExeName}\SupportedTypes"; ValueType: string; ValueName: ".wav"; ValueData: ""; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAudioExeName}\SupportedTypes"; ValueType: string; ValueName: ".aac"; ValueData: ""; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAudioExeName}\SupportedTypes"; ValueType: string; ValueName: ".ogg"; ValueData: ""; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAudioExeName}\SupportedTypes"; ValueType: string; ValueName: ".opus"; ValueData: ""; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.mp3\OpenWithList\{#MyAudioExeName}"; Tasks: audiomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.flac\OpenWithList\{#MyAudioExeName}"; Tasks: audiomenu; Flags: uninsdeletekey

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