; Inno Setup script for Kryptx on Windows (a terminal chat, like Claude Code). Built by .github/workflows/build-windows.yml
; iscc /DAppVersion=1.9.7 /DSourceDir=..\target\release installer\kryptx.iss
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\target\release"
#endif

[Setup]
AppId={{6F0C1A52-4B7E-4E0B-9A55-4B5259505400}
AppName=Kryptx
AppVersion={#AppVersion}
AppPublisher=Kryptx
AppPublisherURL=https://github.com/shadoww47/kryptx
DefaultDirName={autopf}\Kryptx
DefaultGroupName=Kryptx
UninstallDisplayIcon={app}\kryptx.exe
SetupIconFile=..\assets\kryptx.ico
OutputBaseFilename=Kryptx-v{#AppVersion}-windows-setup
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
Name: "addpath"; Description: "Add kryptx to PATH, so you can type kryptx in any folder (recommended)"

[Files]
Source: "{#SourceDir}\kryptx.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "kx.cmd"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\SECURITY.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{group}\Kryptx"; Filename: "{app}\kryptx.exe"; WorkingDir: "{userdocs}"
Name: "{autodesktop}\Kryptx"; Filename: "{app}\kryptx.exe"; WorkingDir: "{userdocs}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Tasks: addpath; Check: NeedsPath(ExpandConstant('{app}'))

[Run]
Filename: "{app}\kryptx.exe"; Description: "Open Kryptx"; WorkingDir: "{userdocs}"; Flags: nowait postinstall skipifsilent

[Code]
function NeedsPath(Param: string): Boolean;
var Old: string;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Old) then begin Result := True; exit; end;
  Result := Pos(';' + Lowercase(Param) + ';', ';' + Lowercase(Old) + ';') = 0;
end;
