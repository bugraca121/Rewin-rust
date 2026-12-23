#define EngineHash "3256173f3f8bffd7df12227c68adf68025edb1832273a9530688a7bb1ed8edec"
[Setup]
AppName=Rewin
AppVersion={#ReleaseVersion}
VersionInfoVersion={#ReleaseVersion}.0
AppPublisher=Rewin
AppVerName=Rewin {#ReleaseVersion} Beta
DefaultDirName={localappdata}\Programs\Rewin
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
WizardStyle=modern dark
SetupIconFile=..\target\dist-tools\rewin.ico
UninstallDisplayIcon={app}\Rewin.exe
DisableProgramGroupPage=yes
DisableWelcomePage=no
AllowCancelDuringInstall=yes
ArchiveExtraction=full
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no
RestartApplications=no
InfoBeforeFile=..\target\dist-tools\BASLAMADAN.txt
#ifdef Smoke
AppId=Rewin.LocalPackageCheck
Uninstallable=no
OutputDir=..\target\dist-tools
OutputBaseFilename=CheckSetup
#else
AppId=Rewin.Desktop
AppMutex=Local\Rewin.Native.01
OutputDir=..\dist
OutputBaseFilename=Rewin-{#ReleaseVersion}-Windows-x64-Setup
#endif

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
[Tasks]
Name: "desktopicon"; Description: "Masaüstü kısayolu oluştur"; Flags: unchecked
[Files]
Source: "..\target\release\rewin.exe"; DestName: "Rewin.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\dist-tools\KULLANIM.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\dist-tools\GIZLILIK.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\dist-tools\LISANSLAR.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\AUDIO-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{tmp}\engine\ffmpeg.exe"; DestDir: "{app}"; ExternalSize: 105423872; Hash: "{#EngineHash}"; Flags: external ignoreversion
#ifndef Smoke
[Icons]
Name: "{userprograms}\Rewin"; Filename: "{app}\Rewin.exe"; AppUserModelID: "com.rewin.desktop"
Name: "{userdesktop}\Rewin"; Filename: "{app}\Rewin.exe"; Tasks: desktopicon; AppUserModelID: "com.rewin.desktop"
[Run]
Filename: "{app}\Rewin.exe"; Description: "Rewin’i aç"; Flags: nowait postinstall skipifsilent unchecked
#endif

[Code]
var DownloadPage: TDownloadWizardPage;
procedure InitializeWizard;
begin
  DownloadPage := CreateDownloadPage('Kayıt bileşeni hazırlanıyor', 'FFmpeg indiriliyor ve dosya bütünlüğü doğrulanıyor.', nil);
  DownloadPage.ShowBaseNameInsteadOfUrl := True;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var Folder, Engine, Existing: String;
begin
  Result := True;
  if CurPageID <> wpReady then exit;
  Folder := ExpandConstant('{tmp}\engine');
  Engine := Folder + '\ffmpeg.exe';
  Existing := ExpandConstant('{app}\ffmpeg.exe');
  ForceDirectories(Folder);
  if FileExists(Engine) and (CompareText(GetSHA256OfFile(Engine), '{#EngineHash}')=0) then exit;
  if FileExists(Existing) and (CompareText(GetSHA256OfFile(Existing), '{#EngineHash}')=0) then
    if CopyFile(Existing,Engine,False) then exit;
  DownloadPage.Clear;
  DownloadPage.Add('https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.0.2-essentials_build.zip',
    'ffmpeg.zip','60f467265b1e312373dbcd92200c2618a74850f98d3d078e94296bb3fa2047ba');
  DownloadPage.Show;
  try
    try
      DownloadPage.Download;
      DownloadPage.SetText('FFmpeg hazırlanıyor', 'Dosyalar açılıyor…');
      ExtractArchive(ExpandConstant('{tmp}\ffmpeg.zip'), Folder, '', False, nil);
      if not FileExists(Engine) or (CompareText(GetSHA256OfFile(Engine), '{#EngineHash}')<>0) then
        RaiseException('FFmpeg dosyası doğrulanamadı.');
    except
      Result := False;
      if not DownloadPage.AbortedByUser then
        SuppressibleMsgBox('Kayıt bileşeni hazırlanamadı. İnternet bağlantını ve boş disk alanını kontrol edip tekrar dene.' + #13#10 + GetExceptionMessage, mbError, MB_OK, IDOK);
    end;
  finally
    DownloadPage.Hide;
  end;
end;
