; Inno Setup 6 Script for 可乐饼清理大师 (CokePieCleaner)
; Produces a compact LZMA2/ultra64 Windows x64 installer (~12-16 MB)

#define MyAppName "可乐饼清理大师"
#define MyAppVersion "12.0.2"
#define MyAppExeName "CokePieCleaner.exe"
#define MyAppPublisher "CokePieCleaner Open Source (Based on Czkawka / Krokiet)"
#ifndef ExeSource
  #define ExeSource "..\dist\CokePieCleaner_v12.0.2_Win64.exe"
#endif
#ifndef OutputDirPath
  #define OutputDirPath "..\dist\installer"
#endif

[Setup]
AppId={{C04E71E2-8A4B-4D9E-B1F6-2026C04E91E2}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} v{#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile=..\krokiet\LICENSE_GPL_APP
SetupIconFile=..\krokiet\icons\custom_logo.ico
OutputDir={#OutputDirPath}
OutputBaseFilename=CokePieCleaner_v{#MyAppVersion}_Win64_Setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
DisableWelcomePage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Uninstallable=yes
UninstallDisplayName={#MyAppName} v{#MyAppVersion}
UninstallDisplayIcon={app}\{#MyAppExeName}
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "chinesesimp"; MessagesFile: "ChineseSimplified.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "快捷方式选项:"
Name: "startmenuicon"; Description: "创建开始菜单快捷方式（含卸载入口）"; GroupDescription: "快捷方式选项:"

[Files]
Source: "{#ExeSource}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\krokiet\LICENSE_GPL_APP"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\krokiet\LICENSE_MIT_CODE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\krokiet\LICENSE_CC_BY_4_ICONS"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}\{#MyAppName} v{#MyAppVersion}"; Filename: "{app}\{#MyAppExeName}"; Tasks: startmenuicon
Name: "{autoprograms}\{#MyAppName}\卸载 {#MyAppName}"; Filename: "{uninstallexe}"; Tasks: startmenuicon
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "立即启动 {#MyAppName} v{#MyAppVersion}"; Flags: nowait postinstall skipifsilent
