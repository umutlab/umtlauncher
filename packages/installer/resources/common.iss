#define Publisher "UMTLAUNCHER"

[Setup]
; NOTE: The value of AppId uniquely identifies this application. Do not use the same AppId value in installers for other applications.
; (To generate a new GUID, click Tools | Generate GUID inside the IDE.)
AppId={{{#Id}}
AppName={#Name}
AppVersion={#Version}
VersionInfoVersion={#Version}
AppPublisher={#Publisher}
;AlwaysShowDirOnReadyPage=no
AlwaysUsePersonalGroup=yes
ArchitecturesInstallIn64BitMode=x64compatible arm64
ArchitecturesAllowed=x64compatible arm64
DefaultDirName={localappdata}\Programs\UMTLAUNCHER
UsePreviousAppDir=yes
DisableProgramGroupPage=yes
DisableDirPage=no
DisableWelcomePage=no
PrivilegesRequired=lowest
OutputBaseFilename=UMTLAUNCHER-Setup
;Compression=none
Compression=lzma2/normal
SetupIconFile=icons/icon.ico
SolidCompression=yes
WizardStyle=modern

UninstallDisplayIcon={app}\UMTLAUNCHER.exe
AppPublisherURL=https://github.com/umutlab/umtlauncher
AppUpdatesURL=https://github.com/umutlab/umtlauncher/releases/latest

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl,lang-en.isl"; InfoBeforeFile: "welcome-en.txt"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl,lang-ru.isl"; InfoBeforeFile: "welcome-ru.txt"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}";

[InstallDelete]
; Remove libraries and Java of the previous version. User data (game, tl.properties) is stored elsewhere
Type: filesandordirs; Name: "{app}\launcher\libraries"; Check: IsUpgrade
Type: filesandordirs; Name: "{app}\jre\x64"; Check: IsUpgrade
Type: filesandordirs; Name: "{app}\jre\arm64"; Check: IsUpgrade

[Files]
Source: "files\common\*"; Excludes: "tl.properties"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "files\x64\*"; Check: IsX64Compatible and not IsArm64; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "files\arm64\*"; Check: IsArm64; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "files\common\tl.properties"; DestDir: "{app}"; Flags: onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{userprograms}\{#Name}"; Filename: "{app}\UMTLAUNCHER.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\UMTLAUNCHER.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\UMTLAUNCHER.exe"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,{#StringChange(Name, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[CustomMessages]
turkish.UnicodeModeNonASCIIPathError=Bu Windows ayarında Java için yalnızca İngilizce karakter içeren bir klasör seçin.
english.UnicodeModeNonASCIIPathError=Please change installation path to the one that only contains English (ASCII) characters.%n%nYour system uses Unicode mode, which is not well-supported by Java at the moment.
russian.UnicodeModeNonASCIIPathError=Пожалуйста выберите такой путь, в котором не будет русских символов.%n%nВаша система использует режим Unicode для всех приложений. Этот режим не поддерживается приложениями на Java.

[Code]
function IsUpgrade(): Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\UMTLAUNCHER.exe')) and FileExists(ExpandConstant('{app}\launcher\bootstrap.jar'));
end;

function IsUnicodeMode(): Boolean;
var
  ACP: String;
begin
  RegQueryStringValue(HKEY_LOCAL_MACHINE, 'SYSTEM\CurrentControlSet\Control\Nls\CodePage', 'ACP', ACP);
  Result := (ACP = '65001');
end;

function IsASCIIOnly(const Value: string): Boolean;
var
  I: Integer;
begin
  Result := False;
  for i := 1 to Length(Value) do
    if (Ord(Value[i]) > $007F) then
      Exit;
  Result := True;
end;

function NextButtonClick(PageId: Integer): Boolean;
begin
  Result := True;
  // If Windows is running in Unicode mode, check if {app} path is ASCII-only
  if (PageID = wpSelectDir) and (IsUnicodeMode()) and (not IsASCIIOnly(WizardForm.DirEdit.Text)) then
  begin
    Result := False;
    MsgBox(CustomMessage('UnicodeModeNonASCIIPathError'), mbError, MB_OK);
  end;
end;
