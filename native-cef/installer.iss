#define MyAppName "Phoenix Discord"
#define MyAppVersion "0.5.0"
#define MyAppExeName "phoenix-discord.exe"

[Setup]
AppId={{8F3B4D9C-4E12-4A9E-9A54-B5E2C3E1F050}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=Phoenix Discord (Open Source)
AppPublisherURL=https://hemvar.pages.dev
AppSupportURL=https://github.com/AbhiramNSSK/phoenix-discord
DefaultDirName={localappdata}\Programs\PhoenixDiscord
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=dist
OutputBaseFilename=phoenix-discord-setup
SetupIconFile=..\assets\phoenix.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional icons:"
Name: "autostart"; Description: "Launch Phoenix Discord on Windows startup"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
Source: "{#BuildDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "PhoenixDiscord"; ValueData: """{app}\{#MyAppExeName}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent
