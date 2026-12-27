; Inno Setup script for LiveMix (Windows x64)
; Build package first:  pwsh .\scripts\package-windows.ps1
; Then compile setup:   iscc .\scripts\livemix-setup.iss

#ifndef AppVersion
  #define AppVersion "0.0.1-alpha.10"
#endif

#define AppName "LiveMix"
#define AppPublisher "LiveMix Project"
#define AppURL "https://aliefadityanugraha.github.io/livemix/"
#define AppExeName "livemix.exe"
#define StageDir "..\dist\LiveMix-Windows-x64"

[Setup]
AppId={{8F5B1E7E-2A4C-4D3E-9C1B-7E4A6F8C9D10}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\docs\INSTALLER-TERMS.txt
SetupIconFile=..\app\assets\livemix.ico
UninstallDisplayIcon={app}\{#AppExeName}
OutputDir=..\dist
OutputBaseFilename=LiveMix-Setup-Windows-x64-{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "registervcam"; Description: "Register LiveMix Virtual Camera (DirectShow)"; GroupDescription: "Optional Components:"; Flags: checkedonce

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{sys}\regsvr32.exe"; Parameters: "/s ""{app}\livemix_vcam.dll"""; Tasks: registervcam; Flags: runhidden waituntilterminated; Check: FileExists(ExpandConstant('{app}\livemix_vcam.dll'))
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\regsvr32.exe"; Parameters: "/u /s ""{app}\livemix_vcam.dll"""; Flags: runhidden waituntilterminated; RunOnceId: "UnregisterLiveMixVCam"; Check: FileExists(ExpandConstant('{app}\livemix_vcam.dll'))
