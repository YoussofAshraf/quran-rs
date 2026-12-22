; Inno Setup script for the Windows x64 installer.
; Built by .github/workflows/package-windows.yml:
;   iscc /DAppVersion=0.1.0 /DSourceExe=..\..\target\release\quran.exe packaging\windows\quran.iss

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\quran.exe"
#endif

[Setup]
AppId={{6C1E4E2B-6B7A-4C59-9C2E-3F1D0A9B7E21}
AppName=Quran
AppVersion={#AppVersion}
AppVerName=Quran {#AppVersion}
AppPublisher=YoussofAshraf
AppPublisherURL=https://github.com/YoussofAshraf/quran-rs
AppSupportURL=https://github.com/YoussofAshraf/quran-rs/issues
DefaultDirName={autopf}\Quran
DefaultGroupName=Quran
DisableProgramGroupPage=yes
; Per-user install by default (no admin prompt); all users can be chosen.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\..\LICENSE
SetupIconFile=..\icons\quran.ico
UninstallDisplayIcon={app}\quran.exe
OutputDir=..\..\dist
OutputBaseFilename=quran-{#AppVersion}-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "arabic"; MessagesFile: "compiler:Languages\Arabic.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "quran.exe"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "..\..\README.md"; DestDir: "{app}"
Source: "..\..\assets\fonts\OFL-*.txt"; DestDir: "{app}"

[Icons]
Name: "{group}\Quran"; Filename: "{app}\quran.exe"
Name: "{group}\{cm:UninstallProgram,Quran}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Quran"; Filename: "{app}\quran.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\quran.exe"; Description: "{cm:LaunchProgram,Quran}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{cmd}"; Parameters: "/C taskkill /IM quran.exe /F"; Flags: runhidden; RunOnceId: "StopQuran"
