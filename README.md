<p align="center">
  <img src=".github/assets/EZCatch_logo-stroke.png" alt="" width="76">
</p>

<h1 align="center">EZCatch</h1>

<p align="center">
  Review mods and running Minecraft Java sessions on Windows.
</p>

<p align="center">
  <a href="https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip"><img src="https://img.shields.io/badge/Download-Windows%20x64%20ZIP-367344?style=for-the-badge" alt="Download the portable Windows x64 ZIP"></a>
</p>

<p align="center">
  <a href="#install-on-windows">Setup</a> ·
  <a href="#first-scan">First scan</a> ·
  <a href="https://github.com/saturnus25/EZCatch/releases/latest">Releases</a> ·
  <a href="README.es.md">Español</a>
</p>

![EZCatch shows scan findings and the evidence behind the selected JAR](.github/assets/ezcatch-results.png)

<p align="center"><sub>Findings from a scan of synthetic files and logs. The app UI is in Spanish.</sub></p>

## Install on Windows

1. [Download the portable ZIP](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip) and extract it to a folder of your choice.
2. Open **EZCatch.exe** and keep **dictionary.json** next to it.

The built-in viewer needs WebView2 Evergreen. Exported HTML reports open in a browser.

<details>
<summary><strong>Use the installer with a folder picker</strong></summary>

Save the installer to disk and review the script. Open Windows PowerShell 5.1 or PowerShell 7 in that folder and run the saved file. [Download installer](https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1) · [Review source](install.ps1)

```powershell
.\install.ps1
```

Choose **Examinar** to browse, or select **Crear una subcarpeta EZCatch** to add an EZCatch folder under the path you picked. The suggested destination is `%LOCALAPPDATA%\Programs\EZCatch`.

<p align="center">
  <img src=".github/assets/ezcatch-setup.png" alt="EZCatch installer with a folder picker and an option to create a subfolder">
</p>

This example creates `D:\Tools\EZCatch` under the path you specify.

```powershell
.\install.ps1 -InstallPath 'D:\Tools' -CreateFolder
```

Pass the full folder path with `-InstallPath` to use an exact destination. `-ChoosePath` opens the folder picker immediately. `-NoLaunch` installs the files without starting the app.

Setup verifies the size and SHA-256 of the published ZIP and keeps your local dictionary when updating. If Windows blocks the script, use the portable ZIP.

</details>

## First scan

1. Select **Moderado** to cover common Minecraft locations, additional launchers and recent logs.
2. To scan a single folder, choose **Elegir carpeta…** and clear **Incluir ubicaciones detectadas**.
3. Click **Analizar**. Open **Inspeccionar** to see the matched rule, or choose **Exportar…** to save HTML and JSON.

### What you can check

- **Renamed mods.** EZCatch checks names, hashes and the contents of Fabric, Quilt, Forge and NeoForge JARs.
- **Running Minecraft.** EZCatch identifies the game's Java processes, prioritizes their game folders and looks for the startup log associated with each session.
- **The source of a finding.** The report distinguishes files on disk, historical traces, startup declarations and classes seen in the JVM. Each finding shows what was observed and the confidence behind it. Establishing whether someone used a module requires additional evidence.

<details>
<summary><strong>Scan profiles</strong></summary>

| Profile | Scope |
| --- | --- |
| **Básico** | Known locations, visible instances, mods and versions. |
| **Moderado** | Adds launcher folders, recent logs, and renamed or disabled archives. |
| **Profundo** | Expands the search and inspects additional artifacts and archive fields. |

</details>

<details>
<summary><strong>Running Minecraft and Java diagnostics</strong></summary>

Enable **Analizar Minecraft en ejecución** and open **Ver instancias** after the scan. This view shows the identified launcher and whether the startup log could be associated with the active run.

<p align="center">
  <img src=".github/assets/ezcatch-advanced.png" alt="EZCatch options for inspecting running Minecraft and reading Java logs">
</p>

Under **Opciones avanzadas**, **Consultar clases con jcmd (experimental)** uses a compatible local tool to query an open JVM and may briefly pause the game. **Leer registros de carga de Java** reads logs the JVM was already producing. Both options start off. [Compatibility, limits and test results](docs/MODULOS.md#consulta-directa-experimental-con-jcmd)

</details>

### Controls

| Shortcut | Action |
| --- | --- |
| `Ctrl+Enter` | Start the scan |
| `Ctrl+F` | Search findings |
| `Enter` in the table | Inspect the selected finding |
| `Esc` | Return from details, warnings or instances |
| `Ctrl+E` | Export HTML and JSON |

## Dictionary

Scans and reports work offline. **dictionary.json** contains rules, aliases and sources. To change it, place a copy next to the executable or use **Importar JSON**. EZCatch validates the new copy before switching to it. [Download dictionary](https://github.com/saturnus25/EZCatch/releases/latest/download/dictionary.json) · [Schema](dictionary/schema.json) · [Matching and sources](docs/MODULOS.md)

## Command line

<details>
<summary><strong>Try the included synthetic fixture</strong></summary>

Run these lines from a Windows checkout. Reports go to `.validation`. One JAR is intentionally corrupt so you can see how EZCatch reports a warning.

```powershell
$output = Join-Path '.validation' ('demo-' + [guid]::NewGuid().ToString('N'))
cargo run --locked -p ezcatch-cli -- validate-dictionary dictionary/dictionary.json
cargo run --locked -p ezcatch-cli -- --portable-dir dictionary --data-dir .validation/cli-data scan --profile moderate --root tests/fixtures/minecraft --only-selected --output $output
```

Use `scan --help` for CLI options.

</details>

## Build from source

<details>
<summary><strong>Build and package for Windows x64</strong></summary>

Use stable Rust with the MSVC target, the Windows C++ build tools, and the .NET 10 SDK.

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
dotnet build gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release
powershell -NoProfile -File scripts/package.ps1
```

Rust handles scanning and report generation. WPF communicates with the engine through a versioned JSON Lines protocol. The packaging script places the ZIP, installer, individual assets and SHA-256 checksums in `artifacts/release`.

</details>

[Issues](https://github.com/saturnus25/EZCatch/issues) · [Changelog](CHANGELOG.md) · [Technical specification](docs/ESPECIFICACION.md) · [Windows CI](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Third-party notices](THIRD-PARTY-NOTICES.txt)

_AI helped implement, test and document EZCatch._
