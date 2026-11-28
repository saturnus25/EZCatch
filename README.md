<p align="center">
  <img src=".github/assets/EZCatch_logo_text-stroke.png" alt="EZCatch" width="240">
</p>

# EZCatch

**A portable Windows scanner for Minecraft Java reviews.** Find client and module traces in game files, check running instances, and export the evidence behind each finding.

[![Latest release](https://img.shields.io/github/v/release/saturnus25/EZCatch?style=for-the-badge&logo=github&label=Latest%20release&color=367344)](https://github.com/saturnus25/EZCatch/releases/latest)
[![Windows x64](https://img.shields.io/badge/Portable-Windows%20x64-0078d4?style=for-the-badge)](#quick-start)
[![Documentation](https://img.shields.io/badge/Docs-English%20%7C%20Espa%C3%B1ol-4b6070?style=for-the-badge)](README.es.md)

[Download](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip) · [Quick start](#quick-start) · [Controls](#controls) · [CLI](#command-line) · [Build](#build-from-source) · [Issues](https://github.com/saturnus25/EZCatch/issues) · [Español](README.es.md)

> [!NOTE]
> **AI-assisted development.** AI helped implement, test and document EZCatch.

![EZCatch findings table with the evidence panel open](.github/assets/ezcatch-results.png)

*The preview uses synthetic JARs and a synthetic startup log.*

## Quick start

### Portable ZIP

1. Download **EZCatch-win-x64.zip** from [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest).
2. Extract the ZIP and open **EZCatch.exe**. Keep **dictionary.json** beside it. The ZIP includes both files.
3. Start with **Moderado** for common launcher folders and logs. To review one folder, choose **Elegir carpeta…** and clear **Incluir ubicaciones detectadas**.
4. Click **Analizar**. Open **Inspeccionar** for the matched rule, or **Exportar…** to save the HTML and JSON reports.

The desktop UI is in Spanish. The portable build embeds .NET and the Rust engine. The built-in report viewer uses WebView2 Evergreen. You can open exported HTML directly in a browser.

### Verify or run from PowerShell

Each release includes **SHA256SUMS.txt**. Compare its ZIP entry with the result of this command after downloading the archive. [Release assets](https://github.com/saturnus25/EZCatch/releases/latest)

```powershell
Get-FileHash .\EZCatch-win-x64.zip -Algorithm SHA256
```

The repository also includes [install.ps1](scripts/install.ps1) and [run.ps1](scripts/run.ps1) for an explicit release URL and a trusted SHA-256. They share [release.ps1](scripts/release.ps1). To scan from the installed folder, place a dictionary alongside the executable or import one in the app.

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

Rust performs scanning and report generation. WPF drives the desktop UI. Both communicate through a versioned JSON Lines protocol. The packaging script writes the ZIP, individual assets and checksums to `artifacts/release`.

[Windows CI](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Technical specification](docs/ESPECIFICACION.md) · [Changelog](CHANGELOG.md) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
