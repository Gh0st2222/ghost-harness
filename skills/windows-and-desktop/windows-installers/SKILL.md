---
name: windows-installers
description: Build a Windows installer and sign it - Inno Setup, WiX MSI, MSIX, SmartScreen, upgrades, uninstall. Use for setup.exe, MSI, code signing or "unknown publisher" warnings.
---

# Installers and signing on Windows

Checked in December 2026 against Inno Setup 7.1, WiX 7.0 and Microsoft's signing pages.

## Which format

| | Good for | Note |
|---|---|---|
| Inno Setup | Most desktop programs. One script, one `setup.exe`, with or without admin rights | Asks commercial users to buy a licence |
| NSIS | What Tauri and electron-builder create | Rather leave its script to those tools |
| WiX, MSI | Companies that distribute by Group Policy or Intune | Much more work. WiX 7 requires accepting a maintenance fee agreement, which costs money for larger commercial users |
| MSIX | Microsoft Store, clean removal, updates by the system | Must be signed. Restricted access to registry and folders |
| ZIP | Tools for developers | No updates, no entry in the start menu |

If the framework brings a packager (Tauri, electron-builder, `dotnet publish` with Velopack), use that. Name licence costs to the user before you decide.

**Per user or for all?** Installing into `%LOCALAPPDATA%\Programs` needs no admin rights and allows quiet updates. Choose this for normal programs. Everything with a service, driver or several users belongs in `Program Files`. Don't mix: a program in `Program Files` can't write beside itself.

## Inno Setup

```ini
#define AppVersion GetVersionNumbersString("dist\MyApp.exe")

[Setup]
AppId={{8C1B6E0B-6A1D-4C38-9E55-2F0A7C1D9B11}
AppName=MyApp
AppVersion={#AppVersion}
AppPublisher=Example Ltd
DefaultDirName={autopf}\MyApp
DefaultGroupName=MyApp
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=MyApp-{#AppVersion}-setup
UninstallDisplayIcon={app}\MyApp.exe
CloseApplications=yes
AppMutex=Local\MyApp.Running
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SignTool=sign
SignedUninstaller=yes

[Files]
Source: "dist\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\MyApp"; Filename: "{app}\MyApp.exe"

[Run]
Filename: "{app}\MyApp.exe"; Description: "{cm:LaunchProgram,MyApp}"; Flags: nowait postinstall skipifsilent
```

- **`AppId` never changes.** It decides what counts as an update. Create a new GUID for each product. The double `{{` is right.
- The `auto` constants (`{autopf}`, `{autoprograms}`, `{autodesktop}`) follow the choice between user and all.
- Files that an older version had and the new one doesn't remain, unless you list them under `[InstallDelete]`.
- Uninstalling removes only what was installed. User data in `%APPDATA%` stays. Ask before deleting it, and never during a silent run.
- `ISCC.exe script.iss "/Ssign=signtool sign ... $f"` compiles from the command line. Silent: `setup.exe /VERYSILENT /NORESTART /LOG=x.txt`.
- Runtimes the program needs (Visual C++, WebView2, .NET): include them, or check for them and run their installer quietly. This is the most frequent reason for "doesn't start at the customer's".

## MSI basics

- `UpgradeCode` stays forever, `ProductCode` changes with each version, together with one of the **first three** numbers. The fourth is ignored.
- `<MajorUpgrade DowngradeErrorMessage="A newer version is already installed." />`, or old and new are installed side by side.
- One file per component, and the GUID left to WiX (`<Files Include="dist\**" />` in current versions).
- Avoid custom actions. If you need one, it must also run in reverse and be deferred to have admin rights.
- Log: `msiexec /i app.msi /l*v log.txt`, then search for `Return value 3`. The cause stands just above it.

## Signing

Without a signature SmartScreen shows "Windows protected your PC" with "Unknown publisher".

| Way | What to know |
|---|---|
| Azure Artifact Signing (earlier Trusted Signing) | From about 10 dollars a month. Organisations in the USA, Canada, the EU, the UK and some more countries, individuals only in the USA and Canada |
| Certificate from a provider (OV) | 150 to 300 dollars a year. The key is on a USB token or in the provider's cloud. Valid for at most 460 days since March 2026 |
| EV certificate | No longer gets around SmartScreen, so not worth the higher price for that |
| Microsoft Store with MSIX | Signed by the Store, without warnings |
| Self-signed | Only for your own machines or tests |

A new certificate or publisher starts without reputation, so warnings still appear for a while. It grows with downloads. Tell the user, and don't promise that signing removes the warning at once. Always sign with the same identity.

```powershell
signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 /sha1 <thumbprint> dist\MyApp.exe
signtool verify /pa /v dist\MyApp.exe
```

- With a time stamp (`/tr`) the signature remains valid after the certificate expires. Without it the program shows warnings one day.
- Order: first your own `.exe` and `.dll`, then build the installer, then sign the installer and uninstaller. Don't change anything afterwards.
- `signtool` is in the Windows SDK, under `C:\Program Files (x86)\Windows Kits\10\bin\<version>\x64`.
- The user keeps the certificate and enters its password. It never goes into the script or repository.

If a virus scanner reports a false alarm: sign, don't use UPX, submit the file to the manufacturer (Microsoft has a form for it), and check on VirusTotal only with the user's agreement, because uploaded files become available to others.

## Updates

The program checks a signed description on your server over HTTPS, loads the installer, checks **its signature against your publisher**, closes itself and starts it with `/SILENT`. The old version must be able to do this, so build it in from the first release. Ready-made: Velopack, WinSparkle, the updaters of Tauri and electron-builder.

## winget

After a release: `wingetcreate new <url>`, which prepares a pull request to `microsoft/winget-pkgs`. That's public, so only on request.

## Check

On a clean Windows (Windows Sandbox, or a virtual machine), not on the development PC:

1. Download through a browser, so that the file carries the internet mark, and start it.
2. Install as a normal user, into a path with a space and an umlaut.
3. Start, use, install the new version over it while the program runs. Settings are kept, and only one entry appears under "Installed apps".
4. Uninstall. Folder, start menu, autostart and service are gone.
5. The same silently, with exit code 0.

If no clean machine is available, say so. "It works here" says little about missing runtimes.
