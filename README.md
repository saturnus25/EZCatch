<a name="ezcatch"></a>

<h1 align="center"><img src=".github/assets/EZCatch_logo_text-stroke.png" alt="EZCatch" width="210"></h1>

<p align="center">
  <strong>Inspect Minecraft Java mods and running sessions on Windows.</strong><br>Open the file, log, or class behind each finding.
</p>

<p align="center">
  <a href="https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip"><img src="https://img.shields.io/badge/Download-Windows%20x64%20ZIP-367344?style=for-the-badge" alt="Download the portable Windows x64 ZIP"></a>
</p>

<p align="center">
  <a href="#install-on-windows">⚡ Install with PowerShell</a> ·
  <a href="#first-scan">🔎 First scan</a> ·
  <a href="#what-a-finding-tells-you">🧾 Findings</a> ·
  <a href="#dictionary">🧩 Dictionary</a> ·
  <a href="README.es.md">🌐 Español</a>
</p>

> [!NOTE]
> **Use of AI.** Codex assisted with the development, testing, and documentation of EZCatch.

<p align="center">
  <a href=".github/assets/ezcatch-results.png">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset=".github/assets/ezcatch-inspection-dark-centered.png">
      <img src=".github/assets/ezcatch-inspection-light-centered.png" width="905" alt="Actual EZCatch findings screen with a result list and the evidence for the selected archive">
    </picture>
  </a>
</p>

<p align="center"><sub>EZCatch 0.7.0 scanning test files. <a href=".github/assets/ezcatch-results.png">Open the full capture</a></sub></p>

<a name="install-on-windows"></a>

## 📦 Install on Windows

### ⚡ Quick install with PowerShell

Paste this block into Windows PowerShell 5.1 or PowerShell 7. The setup wizard lets you choose where to install EZCatch.

```powershell
& {
    $setup = Join-Path ([IO.Path]::GetTempPath()) "EZCatch-install-$([guid]::NewGuid()).ps1"
    irm 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1' -OutFile $setup -ErrorAction Stop
    & $setup
}
```

- **Choose a folder.** Setup suggests `%LOCALAPPDATA%\Programs\EZCatch`. Click **Browse...** to change it or select **Create an EZCatch subfolder**.
- **Set the folder in the command.** To create D:\Tools\EZCatch, replace the last call with `& $setup -InstallPath 'D:\Tools' -CreateFolder` and confirm the destination.

`-ChoosePath` opens the folder picker directly. `-NoLaunch` leaves the app closed after setup.

Setup checks the size and SHA-256 of the published ZIP and preserves the dictionary on updates. To save and review the installer first, run `.\install.ps1` from its folder afterward. [Download installer](https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1) · [Review source](install.ps1)

### 📦 Portable ZIP

Extract the [Windows x64 ZIP](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip) to a writable folder and open **EZCatch.exe**. Keep **dictionary.json** beside it. The built-in viewer requires WebView2 Evergreen. Exported HTML also opens in a browser. The v0.7.1 desktop interface is in Spanish. In builds from this source, choose **Español** or **English** in the top bar and reopen EZCatch. New HTML reports use the selected language. Dictionary descriptions and technical diagnostics may appear in their original language.

<a name="first-scan"></a>

## 🔎 First scan

1. **Set up the scan.** Choose **Moderado** to include launcher folders and recent logs. To scan one folder, use **Elegir carpeta…** and clear **Incluir ubicaciones detectadas**.
2. **Click Analizar.** The **Hallazgos** screen shows matches, confidence levels, and any scan warnings.
3. **Open the evidence.** Select a result and click **Inspeccionar** to see its origin and matched rule. Use **Exportar…** to save HTML and JSON reports.

| Profile | Where it looks |
| --- | --- |
| **Básico** | Common locations, visible instances, mods, and versions. |
| **Moderado** | Adds launcher folders, recent logs, and renamed or disabled archives. |
| **Profundo** | Expands the search and examines more fields inside JARs. |

**Useful shortcuts.** <kbd>Ctrl</kbd> + <kbd>Enter</kbd> to scan · <kbd>Ctrl</kbd> + <kbd>F</kbd> to search · <kbd>Enter</kbd> to open a finding · <kbd>Esc</kbd> to go back · <kbd>Ctrl</kbd> + <kbd>E</kbd> to export.

<a name="what-a-finding-tells-you"></a>

## 🧾 What a finding tells you

### A renamed file

The repository fixture is named `renombrado.jar`. Its `fabric.mod.json` declares the ID `meteor-client`, which matches a dictionary rule. The findings list shows it as **Meteor Client** based on its JAR metadata.

![The synthetic renombrado.jar fixture contains fabric.mod.json with the meteor-client ID, which maps to the Meteor Client family](.github/assets/ezcatch-renamed-jar.png)

### 🧭 What each source indicates

- 🗂️ **File on disk.** A rule matched the JAR name, hash, or internal data. EZCatch examines Fabric, Quilt, Forge, and NeoForge archives.
- 📜 **Historical trace.** The reference appeared in an earlier log.
- 🟢 **Active startup.** The loader declared a mod while starting an identified instance.
- 🔬 **Observed class.** Java logged a class load or the experimental query found a class in the JVM.

The HTML and JSON reports keep the source and rule for each finding. Establishing whether someone used a module during play requires additional evidence.

### Running Minecraft

With **Analizar Minecraft en ejecución** enabled, EZCatch prioritizes the folders of detected Minecraft processes. Open **Ver instancias** after the scan to see the identified launcher and whether a startup log could be associated with the session.

> [!CAUTION]
> Experimental class inspection with `jcmd` can pause the game briefly. It is off by default, requires a compatible local tool and is available under **Opciones avanzadas**.

**Leer registros de carga de Java** is a separate option, also off by default. It reads class-load events that Java was already logging. [Compatibility, limits and test results](docs/MODULOS.md#consulta-directa-experimental-con-jcmd)

<a name="dictionary"></a>

## 🧩 Dictionary

**dictionary.json** contains rules, aliases and sources. Download it manually, keep it alongside the executable or select it with **Importar JSON**. EZCatch validates a replacement before switching to it. Scans and reports work offline. [Download dictionary](https://github.com/saturnus25/EZCatch/releases/latest/download/dictionary.json) · [Schema](dictionary/schema.json) · [Matching and sources](docs/MODULOS.md)

<a name="command-line"></a>

## 🖥️ Command line

From the repository root, try the engine in PowerShell with the included synthetic files. The example writes `informe.html` and `informe.json` under `.validation`. The fixture contains a corrupt JAR so you can see a scan warning.

```powershell
$output = Join-Path '.validation' ('demo-' + [guid]::NewGuid().ToString('N'))
cargo run --locked -p ezcatch-cli -- validate-dictionary dictionary/dictionary.json
cargo run --locked -p ezcatch-cli -- --portable-dir dictionary --data-dir .validation/cli-data scan --profile moderate --root tests/fixtures/minecraft --only-selected --output $output
```

<a name="build-from-source"></a>

## 🛠️ Build from source

From the repository root, use Windows x64, stable Rust with the MSVC target, the Windows C++ build tools and the .NET 10 SDK. The ZIP, individual artifacts and their SHA-256 checksums go to `artifacts/release`.

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
dotnet build gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release
powershell -NoProfile -File scripts/package.ps1
```

When publishing a stable GitHub release, attach the packaged `install.ps1` so the quick-install command can find it.

[Releases](https://github.com/saturnus25/EZCatch/releases/latest) · [Issues](https://github.com/saturnus25/EZCatch/issues) · [Changelog](CHANGELOG.md) · [Technical specification](docs/ESPECIFICACION.md) · [Windows CI](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
