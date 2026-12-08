; Instalador de X6 Control (Inno Setup 6). Generar con:  ISCC installer\x6control.iss
#define AppName "X6 Control"
#define AppVersion "2.4.0"
#define AppExe "x6-control.exe"

[Setup]
AppId={{6B0E8D2A-5C3F-4E7A-9A61-1D57FA60A6C0}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Contribuidores de X6 Control
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; Se instala por usuario sin pedir administrador (puede elegirse para todos los usuarios)
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\target\installer
OutputBaseFilename=X6Control-Setup-{#AppVersion}
SetupIconFile=..\assets\x6.ico
UninstallDisplayIcon={app}\{#AppExe}
Compression=lzma2/ultra
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
; El inicio con Windows se activa desde Ajustes de la aplicación; al desinstalar se borra
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "X6 Control"; ValueType: none; Flags: uninsdeletevalue

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
