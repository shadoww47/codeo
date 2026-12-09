; Inno Setup script for Codeo on Windows (a terminal chat, like Claude Code). Built by .github/workflows/build-windows.yml
; iscc /DAppVersion=1.9.7 /DSourceDir=..\target\release installer\codeo.iss
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\target\release"
#endif

[Setup]
AppId={{6F0C1A52-4B7E-4E0B-9A55-4B5259505400}
AppName=Codeo
AppVersion={#AppVersion}
AppPublisher=Codeo
AppPublisherURL=https://github.com/shadoww47/codeo
DefaultDirName={autopf}\Codeo
DefaultGroupName=Codeo
UninstallDisplayIcon={app}\codeo.exe
SetupIconFile=..\assets\codeo.ico
OutputBaseFilename=Codeo-v{#AppVersion}-windows-setup
OutputDir=..\dist
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
WizardStyle=modern
DisableProgramGroupPage=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "addpath"; Description: "Add codeo to PATH, so you can type codeo in any folder (recommended)"

[Files]
Source: "{#SourceDir}\codeo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "kx.cmd"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\SECURITY.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{group}\Codeo"; Filename: "{app}\codeo.exe"; WorkingDir: "{userdocs}"
Name: "{autodesktop}\Codeo"; Filename: "{app}\codeo.exe"; WorkingDir: "{userdocs}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Tasks: addpath; Check: NeedsPath(ExpandConstant('{app}'))

[Run]
Filename: "{app}\codeo.exe"; Description: "Open Codeo"; WorkingDir: "{userdocs}"; Flags: nowait postinstall skipifsilent

[Code]
function NeedsPath(Param: string): Boolean;
var Old: string;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Old) then begin Result := True; exit; end;
  Result := Pos(';' + Lowercase(Param) + ';', ';' + Lowercase(Old) + ';') = 0;
end;
