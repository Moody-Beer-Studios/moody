; Moody's Windows installer, built with Inno Setup 6 by packaging/windows/package.sh, which
; gives the version: /DVersion=x.y.z. Paths are relative to this file.

#ifndef Version
  #error Give the version on the command line: /DVersion=x.y.z
#endif

[Setup]
; Never change this: Windows knows an installed Moody, for updates and uninstalling, by it.
AppId={{7FD54413-2376-41DC-969A-2A748655B433}
AppName=Moody
AppVersion={#Version}
AppVerName=Moody {#Version}
AppPublisher=Moody
AppPublisherURL=https://github.com/berendkleinhaneveld/moody
DefaultDirName={autopf}\Moody
DisableProgramGroupPage=yes
; For this user, without asking for an administrator; one for everyone is offered.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=Moody-{#Version}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\moody.exe
UninstallDisplayName=Moody

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\target\x86_64-pc-windows-msvc\release\moody.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Moody"; Filename: "{app}\moody.exe"
Name: "{autodesktop}\Moody"; Filename: "{app}\moody.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\moody.exe"; Description: "{cm:LaunchProgram,Moody}"; Flags: nowait postinstall skipifsilent
