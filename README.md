<p align="center">
  <img src=".github/assets/EZCatch_logo-stroke.png" alt="" width="100">
</p>

<h1 align="center">EZCatch</h1>

<p align="center">
  <strong>Minecraft Java scanner for Windows</strong><br>
  Review mods, running games, and the evidence behind each finding.
</p>

<p align="center">
  <a href="#install-on-windows"><img alt="Install with PowerShell" src="https://img.shields.io/badge/Install-PowerShell-367344?style=for-the-badge&amp;logo=powershell"></a>
  <a href="https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip"><img alt="Download portable ZIP" src="https://img.shields.io/badge/ZIP-Windows%20x64-0078d4?style=for-the-badge"></a>
  <a href="https://github.com/saturnus25/EZCatch/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/saturnus25/EZCatch?style=for-the-badge&amp;label=Release&amp;color=4b6052"></a>
</p>

<p align="center">
  <a href="#first-scan">First scan</a> ·
  <a href="#controls">Controls</a> ·
  <a href="#command-line">CLI</a> ·
  <a href="https://github.com/saturnus25/EZCatch/issues">Issues</a> ·
  <a href="README.es.md">Español</a>
</p>

## Install on Windows

Paste this command into **Windows PowerShell 5.1** or **PowerShell 7**.

```powershell
& ([ScriptBlock]::Create((irm -UseBasicParsing 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1')))
```

Setup suggests **%LOCALAPPDATA%\Programs\EZCatch**. Choose **Instalar** to use it or **Examinar** to browse. Create a folder in the picker or select **Crear una subcarpeta EZCatch** to add an EZCatch folder under the path you picked.

<p align="center">
  <img src=".github/assets/ezcatch-setup.png" alt="EZCatch setup with a destination field, a browse button and an option to create a subfolder">
</p>

**Have a path already?** Pass the exact destination. Setup creates it if needed.

```powershell
& ([ScriptBlock]::Create((irm -UseBasicParsing 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1'))) -InstallPath 'D:\Tools\EZCatch'
```

To create **EZCatch** inside a parent folder, use `-CreateFolder`.

```powershell
& ([ScriptBlock]::Create((irm -UseBasicParsing 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1'))) -InstallPath 'D:\Tools' -CreateFolder
```

`-ChoosePath` opens the folder picker immediately. `-NoLaunch` finishes without starting the app. `-Confirmed` confirms the destination for an unattended install.

Setup verifies the size and SHA-256 published on GitHub, then installs **EZCatch.exe**, **dictionary.json**, and the third-party notices. Updates keep the existing local dictionary. [Installer source](install.ps1)

### Portable ZIP

Download and extract the ZIP, then open **EZCatch.exe** beside **dictionary.json**. The built-in viewer uses WebView2 Evergreen. Exported HTML also opens directly in a browser. [Download ZIP](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip)

## First scan

1. Choose **Moderado** to cover common launcher folders and their logs.
2. To review one folder, select **Elegir carpeta…** and clear **Incluir ubicaciones detectadas**.
3. Click **Analizar**. Open **Inspeccionar** to review the evidence, or **Exportar…** to save HTML and JSON.

![EZCatch findings table with the evidence panel open](.github/assets/ezcatch-results.png)

*Preview captured with synthetic JARs and logs. The desktop UI is in Spanish.*

## What you can do

| Inspect game files | Correlate running instances |
| :--- | :--- |
| Check file names, hashes and JAR contents, including renamed mods. Reads metadata and internal entries from Fabric, Quilt, Forge and NeoForge archives. | Identify Minecraft Java processes, find their game directories and look for the startup log associated with each session. |
| **Query JVM classes** | **Review and export findings** |
| Enable experimental `jcmd` to query an already running game. Passive class-load logs are available through a separate option. | Search by family, path or rule. Filter by method or confidence, then export HTML and JSON. |

| Profile | Scope |
| --- | --- |
| **Básico** | Known game locations, visible instances, mods and versions. |
| **Moderado** | Adds more launcher locations, recent logs, and renamed or disabled archives. |
| **Profundo** | Expands the search and checks additional artifacts and archive fields. |

### Controls

| Action | Shortcut |
| --- | --- |
| Start the scan | `Ctrl+Enter` |
| Focus search in the findings | `Ctrl+F` |
| Inspect the selected finding | `Enter` in the table |
| Return from details, warnings or instances | `Esc` |
| Export HTML and JSON | `Ctrl+E` |

### Running Minecraft and Java diagnostics

The scan prioritizes the folders of running instances when **Analizar Minecraft en ejecución** is enabled. Open **Ver instancias** after scanning to see the identified launcher, Java process and startup correlation.

![EZCatch setup showing active-instance analysis and advanced Java options](.github/assets/ezcatch-advanced.png)

In **Opciones avanzadas**, enable **Consultar clases con jcmd (experimental)** to query an open JVM with a compatible local tool. It can briefly pause the game. **Leer registros de carga de Java** reads logs the JVM was already configured to produce. Both options start off. [JVM compatibility, limits and test results](docs/MODULOS.md#consulta-directa-experimental-con-jcmd)

Disk files, historical traces, startup declarations and JVM observations have their own evidence labels. Use the source and confidence to interpret a finding. A match alone cannot establish that a player used a module.

## Dictionary

`dictionary.json` contains the detection rules and their sources. Download a copy manually from [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest) or the [dictionary directory](dictionary/), then keep it beside the executable or choose **Importar JSON**. EZCatch validates a replacement before switching to it. Scanning and reports work offline.

The dictionary tracks known artifact identities and generic module names. An alias can match several spellings, and a module can belong to several categories. [Schema](dictionary/schema.json) · [Matching and sources](docs/MODULOS.md)

## Command line

From a Windows checkout, run a scan against the included synthetic fixture. This example keeps reports in the ignored `.validation` directory.

```powershell
$output = Join-Path '.validation' ('demo-' + [guid]::NewGuid().ToString('N'))
cargo run --locked -p ezcatch-cli -- validate-dictionary dictionary/dictionary.json
cargo run --locked -p ezcatch-cli -- --portable-dir dictionary --data-dir .validation/cli-data scan --profile moderate --root tests/fixtures/minecraft --only-selected --output $output
```

The fixture includes an intentionally corrupt archive so you can inspect a warning. Use `scan --help` for the CLI options.

## Build from source

Use Windows x64, stable Rust with the MSVC target, the Windows C++ build tools, and the .NET 10 SDK.

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
dotnet build gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release
powershell -NoProfile -File scripts/package.ps1
```

Rust performs scanning and report generation. WPF drives the desktop UI. Both communicate through a versioned JSON Lines protocol. The packaging script writes the ZIP, installer, individual assets and checksums to `artifacts/release`.

AI helped implement, test and document EZCatch.

[Windows CI](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Technical specification](docs/ESPECIFICACION.md) · [Changelog](CHANGELOG.md) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
