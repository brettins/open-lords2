; setup.iss - the Windows installer (#53). package.ps1 runs it on its staged
; folder, so the installer holds exactly package.ps1's file list:
;   ISCC /DStage=<folder> /DBuild=<tag or commit> /DCommit=<commit> /DOutDir=<folder> tools\run\setup.iss
; Per-user, no admin prompt; saves stay in %APPDATA%\open-lords2 and outlive
; an uninstall.

#if !Defined(Stage) || !Defined(Build) || !Defined(Commit) || !Defined(Version) || !Defined(OutDir)
  #error Pass /DStage= /DBuild=<tag or commit> /DCommit=<commit> /DVersion=<x.y.z> /DOutDir=; package.ps1 does
#endif

[Setup]
AppId={{8F1B7C52-5E7A-4F0B-9A43-6C2D7E0B1A11}
AppName=open-lords2
AppVersion={#Version} ({#Commit})
VersionInfoVersion={#Version}
VersionInfoProductName=open-lords2
VersionInfoDescription=open-lords2 setup
VersionInfoCompany=open-lords2 contributors
AppPublisher=open-lords2 contributors
AppPublisherURL=https://github.com/brettins/open-lords2
DefaultDirName={localappdata}\Programs\open-lords2
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutDir}
OutputBaseFilename=open-lords2-{#Build}-setup
SetupIconFile={#Stage}\open-lords2.ico
UninstallDisplayIcon={app}\open-lords2.ico
WizardStyle=modern
; #62: SignPath's terms want the privacy policy shown during installation.
InfoBeforeFile=privacy.txt
Compression=lzma2
SolidCompression=yes

[Tasks]
Name: desktopicon; Description: "Put a shortcut on the desktop"
Name: joincodes; Description: "Use the join-code service for multiplayer (see Privacy)"
Name: updates; Description: "Look for new versions when the game starts (see Privacy)"

; #62: relay= in network.ini turns join codes off (relay.rs `configured`).
[InstallDelete]
Type: files; Name: "{app}\network.ini"

[INI]
Filename: "{app}\network.ini"; Section: "net"; Key: "relay"; String: ""; Tasks: not joincodes
; C420: updates=0 stops the look for a new version (update/desk.rs `turned_off`).
Filename: "{app}\network.ini"; Section: "net"; Key: "updates"; String: "0"; Tasks: not updates

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: ignoreversion

[UninstallDelete]
Type: files; Name: "{app}\network.ini"
; C420: an update's old exe, there until the next start.
Type: filesandordirs; Name: "{app}\.open-lords2-update-*"

[Icons]
Name: "{autoprograms}\open-lords2"; Filename: "{app}\l2-game.exe"; IconFilename: "{app}\open-lords2.ico"
Name: "{autodesktop}\open-lords2"; Filename: "{app}\l2-game.exe"; IconFilename: "{app}\open-lords2.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\l2-game.exe"; Description: "Play now"; Flags: nowait postinstall skipifsilent
