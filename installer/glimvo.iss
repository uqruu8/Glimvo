#define AppExe AddBackslash(SourcePath) + "..\target\release\glimvo.exe"
#define AppVersion GetStringFileInfo(AppExe, "ProductVersion")

[Setup]
AppId=Glimvo
AppName=Glimvo
AppVersion={#AppVersion}
AppPublisher=uqruu8
AppPublisherURL=https://github.com/uqruu8/Glimvo
AppCopyright=Copyright (c) 2026 uqruu8
VersionInfoVersion={#AppVersion}.0
VersionInfoProductVersion={#AppVersion}.0
VersionInfoTextVersion={#AppVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoCompany=uqruu8
VersionInfoDescription=Glimvo Setup
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Glimvo
DisableDirPage=yes
DisableProgramGroupPage=yes
UninstallDisplayName=Glimvo
UninstallDisplayIcon={app}\Glimvo.exe
SetupIconFile=..\assets\Glimvo.ico
OutputDir=..\dist\release
OutputBaseFilename=Glimvo-{#AppVersion}-setup-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=yes
CloseApplications=yes
CloseApplicationsFilter=Glimvo.exe
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ar"; MessagesFile: "compiler:Languages\Arabic.isl"

[CustomMessages]
en.StartWithWindows=Start Glimvo with Windows
ar.StartWithWindows= ‘€Ì· Glimvo ⁄‰œ »œ¡  ‘€Ì· ÊÌ‰œÊ“

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "startup"; Description: "{cm:StartWithWindows}"; Flags: unchecked

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "Glimvo.exe"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Glimvo"; Filename: "{app}\Glimvo.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Glimvo"; Filename: "{app}\Glimvo.exe"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{userstartup}\Glimvo"; Filename: "{app}\Glimvo.exe"; WorkingDir: "{app}"; Tasks: startup

[Run]
Filename: "{app}\Glimvo.exe"; Description: "{cm:LaunchProgram,Glimvo}"; WorkingDir: "{app}"; Flags: postinstall nowait skipifsilent
