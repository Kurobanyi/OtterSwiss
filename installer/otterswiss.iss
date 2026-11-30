; Script de instalación Inno Setup 6+ para OtterSwiss
; La versión sale del ejecutable (`Cargo.toml`), así no hace falta tocar este archivo en cada release.

#define MyAppName "OtterSwiss"
#define MyAppExeName "otter_swiss.exe"
#define MyAppExePath "..\target\release\" + MyAppExeName
#define MyAppFullVersion GetVersionNumbersString(MyAppExePath)
#define MyAppVersion() GetVersionComponents(MyAppExePath, Local[0], Local[1], Local[2], Local[3]), Str(Local[0]) + "." + Str(Local[1]) + "." + Str(Local[2])
#define MyAppPublisher "OtterSwiss Project"
#define MyAppURL "https://github.com/Kurobanyi/OtterSwiss"

[Setup]
AppId={{8E9F4C2A-3B1D-4E7A-9C8B-2D5F6A1E3B4C}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} v{#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=OtterSwiss-Setup-v{#MyAppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; El instalador sí pide administrador (escribe en Program Files y registra la desinstalación);
; la app arrancada después corre asInvoker y solo eleva las acciones que lo necesitan.
PrivilegesRequired=admin
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
VersionInfoVersion={#MyAppFullVersion}
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=Instalador de {#MyAppName}
VersionInfoProductName={#MyAppName}

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
spanish.LaunchApp=Ejecutar {#MyAppName} ahora
english.LaunchApp=Launch {#MyAppName} now
spanish.CreateDesktop=Crear icono en el escritorio
english.CreateDesktop=Create desktop shortcut

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktop}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#MyAppExePath}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.en.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Desinstalar {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallRun]
; Al desinstalar, revertir las optimizaciones y restaurar los backups antes de borrar el programa.
Filename: "{app}\{#MyAppExeName}"; Parameters: "--rollback"; Flags: runhidden waituntilterminated