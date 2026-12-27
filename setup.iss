; ISCC setup.iss, after this build in PowerShell, which keeps your Windows user name out of the exe:
; $env:CL = "/d1trimfile:$HOME\"
; cargo --config "target.x86_64-pc-windows-msvc.rustflags=['--remap-path-prefix=$HOME=.']" build --release
#ifndef Id
  #define Id "A111FBC2-1FD9-36B3-99D4-E99ED8BBAC7C"
#endif
#ifndef Exe
  #define Exe "target\release\UMTLAUNCHER.exe"
#endif

[Setup]
; The same id as the Java version, so that this installs over it.
AppId={{{#Id}}
AppName=UMTLAUNCHER
AppVersion=2.0.0
VersionInfoVersion=2.0.0
AppPublisher=UMTLAUNCHER
AppPublisherURL=https://github.com/umutlab/umtlauncher
DefaultDirName={localappdata}\Programs\UMTLAUNCHER
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\UMTLAUNCHER.exe
OutputDir=build
OutputBaseFilename=UMTLAUNCHER-Setup

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[InstallDelete]
; Program files of the Java version. Worlds, settings and the game's own Java stay.
Type: filesandordirs; Name: "{app}\launcher"
Type: filesandordirs; Name: "{app}\natives"
Type: filesandordirs; Name: "{app}\jre\x64"
Type: filesandordirs; Name: "{app}\jre\arm64"
Type: files; Name: "{app}\stubLauncher.args"
Type: files; Name: "{app}\tl.args"
Type: files; Name: "{app}\tl.bootargs"
Type: files; Name: "{app}\LICENSE.txt"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\UMTLAUNCHER"; Filename: "{app}\UMTLAUNCHER.exe"
Name: "{autodesktop}\UMTLAUNCHER"; Filename: "{app}\UMTLAUNCHER.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\UMTLAUNCHER.exe"; Description: "{cm:LaunchProgram,UMTLAUNCHER}"; Flags: nowait postinstall skipifsilent
