; Script de Inno Setup para OtterSwiss. Compilar desde Inno Setup Compiler (Ctrl+F9)
; o con: iscc installer\otterswiss.iss

#define MyAppName "OtterSwiss"
#define MyAppExeName "otter_swiss.exe"
#define MyPlayerExeName "otterswiss-player.exe"
#define MyAudioExeName "otterswiss-audio.exe"
#ifdef StoreEdition
  #define SourceDir "..\target-store\release"
  #define OutputName "OtterSwiss-Store-Setup-v"
#else
  #define SourceDir "..\target\release"
  #define OutputName "OtterSwiss-Setup-v"
#endif
#define SourceExe SourceDir + "\" + MyAppExeName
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
OutputBaseFilename={#OutputName}{#MyAppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
WizardImageFile=..\assets\brand\wizard-banner.bmp
WizardSmallImageFile=..\assets\brand\wizard-small.bmp
SetupIconFile=..\assets\brand\icon.ico
ChangesAssociations=yes
#ifdef StoreEdition
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
#endif
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
VersionInfoVersion={#MyAppVersion}.0
VersionInfoProductName={#MyAppName}
VersionInfoCompany={#MyAppPublisher}
MinVersion=10.0.17763

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
spanish.WelcomeLabel1=Bienvenido a [name/ver]
spanish.WelcomeLabel2=Este asistente instalará OtterSwiss (Suite Nativa Win32, OtterSwiss Player y OtterSwiss Audio) en tu equipo.%n%nIncluye optimización segura con respaldo, reproductor de video interpolado por GPU y reproductor de audio retro.
english.WelcomeLabel1=Welcome to [name/ver]
english.WelcomeLabel2=This wizard will install OtterSwiss (Native Win32 Suite, OtterSwiss Player and OtterSwiss Audio) on your computer.%n%nIncludes safe optimization with backup, GPU-interpolated video player and retro audio player.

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
spanish.TaskMesh3DMenu=Integrar 'Abrir con OtterSwiss (Visor 3D)' en archivos 3D (.stl, .obj, .glb, .gltf)
english.TaskMesh3DMenu=Add 'Open with OtterSwiss (3D Viewer)' to 3D files (.stl, .obj, .glb, .gltf)
spanish.MenuOpen3D=Abrir con OtterSwiss (Visor 3D)
english.MenuOpen3D=Open with OtterSwiss (3D Viewer)
spanish.TaskArchiveMenu=Integrar 'Extraer aquí con OtterSwiss' en archivos comprimidos (.zip, .rar, .7z, .tar, .tar.gz, .tgz)
english.TaskArchiveMenu=Add 'Extract here with OtterSwiss' to archives (.zip, .rar, .7z, .tar, .tar.gz, .tgz)
spanish.MenuExtractArchive=Extraer aquí con OtterSwiss
english.MenuExtractArchive=Extract here with OtterSwiss

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "videomenu"; Description: "{cm:TaskVideoMenu}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "audiomenu"; Description: "{cm:TaskAudioMenu}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "mesh3dmenu"; Description: "{cm:TaskMesh3DMenu}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "archivemenu"; Description: "{cm:TaskArchiveMenu}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#SourceDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\{#MyPlayerExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\{#MyAudioExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#SourceDir}\rife\*"; DestDir: "{app}\rife"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "{#SourceDir}\vs\*"; DestDir: "{app}\vs"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\PRIVACY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs createallsubdirs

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
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "OtterSwiss Player"; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyPlayerExeName}"" ""%1"""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\SupportedTypes"; ValueType: string; ValueName: ".mp4"; ValueData: ""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\SupportedTypes"; ValueType: string; ValueName: ".mkv"; ValueData: ""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\SupportedTypes"; ValueType: string; ValueName: ".webm"; ValueData: ""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\SupportedTypes"; ValueType: string; ValueName: ".avi"; ValueData: ""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\SupportedTypes"; ValueType: string; ValueName: ".mov"; ValueData: ""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\SupportedTypes"; ValueType: string; ValueName: ".m4v"; ValueData: ""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\SupportedTypes"; ValueType: string; ValueName: ".ts"; ValueData: ""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyPlayerExeName}\SupportedTypes"; ValueType: string; ValueName: ".wmv"; ValueData: ""; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.mp4\OpenWithList\{#MyPlayerExeName}"; Tasks: videomenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.mkv\OpenWithList\{#MyPlayerExeName}"; Tasks: videomenu; Flags: uninsdeletekey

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

; Menú y Abrir con para modelos 3D (.stl, .obj, .glb, .gltf)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.stl\shell\OtterSwiss3D"; ValueType: string; ValueData: "{cm:MenuOpen3D}"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.stl\shell\OtterSwiss3D"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.stl\shell\OtterSwiss3D\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.obj\shell\OtterSwiss3D"; ValueType: string; ValueData: "{cm:MenuOpen3D}"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.obj\shell\OtterSwiss3D"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.obj\shell\OtterSwiss3D\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.glb\shell\OtterSwiss3D"; ValueType: string; ValueData: "{cm:MenuOpen3D}"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.glb\shell\OtterSwiss3D"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.glb\shell\OtterSwiss3D\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gltf\shell\OtterSwiss3D"; ValueType: string; ValueData: "{cm:MenuOpen3D}"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gltf\shell\OtterSwiss3D"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gltf\shell\OtterSwiss3D\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: mesh3dmenu; Flags: uninsdeletekey

Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "OtterSwiss"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".stl"; ValueData: ""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".obj"; ValueData: ""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".glb"; ValueData: ""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".gltf"; ValueData: ""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\OtterSwiss.Mesh3D"; ValueType: string; ValueData: "Modelo 3D (OtterSwiss)"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\OtterSwiss.Mesh3D\DefaultIcon"; ValueType: string; ValueData: "{app}\{#MyAppExeName},0"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\OtterSwiss.Mesh3D\shell\open\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.stl\OpenWithList\{#MyAppExeName}"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.obj\OpenWithList\{#MyAppExeName}"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.glb\OpenWithList\{#MyAppExeName}"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.gltf\OpenWithList\{#MyAppExeName}"; Tasks: mesh3dmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\.stl\OpenWithProgids"; ValueType: string; ValueName: "OtterSwiss.Mesh3D"; ValueData: ""; Tasks: mesh3dmenu; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.obj\OpenWithProgids"; ValueType: string; ValueName: "OtterSwiss.Mesh3D"; ValueData: ""; Tasks: mesh3dmenu; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.glb\OpenWithProgids"; ValueType: string; ValueName: "OtterSwiss.Mesh3D"; ValueData: ""; Tasks: mesh3dmenu; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.gltf\OpenWithProgids"; ValueType: string; ValueName: "OtterSwiss.Mesh3D"; ValueData: ""; Tasks: mesh3dmenu; Flags: uninsdeletevalue

; Menú de extracción para archivos comprimidos (.zip, .rar, .7z, .tar, .tar.gz, .tgz)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.zip\shell\OtterSwissExtract"; ValueType: string; ValueData: "{cm:MenuExtractArchive}"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.zip\shell\OtterSwissExtract"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.zip\shell\OtterSwissExtract\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" --extract ""%1"""; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.rar\shell\OtterSwissExtract"; ValueType: string; ValueData: "{cm:MenuExtractArchive}"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.rar\shell\OtterSwissExtract"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.rar\shell\OtterSwissExtract\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" --extract ""%1"""; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.7z\shell\OtterSwissExtract"; ValueType: string; ValueData: "{cm:MenuExtractArchive}"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.7z\shell\OtterSwissExtract"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.7z\shell\OtterSwissExtract\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" --extract ""%1"""; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tar\shell\OtterSwissExtract"; ValueType: string; ValueData: "{cm:MenuExtractArchive}"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tar\shell\OtterSwissExtract"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tar\shell\OtterSwissExtract\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" --extract ""%1"""; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gz\shell\OtterSwissExtract"; ValueType: string; ValueData: "{cm:MenuExtractArchive}"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gz\shell\OtterSwissExtract"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gz\shell\OtterSwissExtract"; ValueType: string; ValueName: "AppliesTo"; ValueData: "System.FileName:""*.tar.gz"""; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gz\shell\OtterSwissExtract\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" --extract ""%1"""; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tgz\shell\OtterSwissExtract"; ValueType: string; ValueData: "{cm:MenuExtractArchive}"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tgz\shell\OtterSwissExtract"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\{#MyAppExeName},0"; Tasks: archivemenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tgz\shell\OtterSwissExtract\command"; ValueType: string; ValueData: """{app}\{#MyAppExeName}"" --extract ""%1"""; Tasks: archivemenu; Flags: uninsdeletekey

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