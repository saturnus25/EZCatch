<a name="ezcatch"></a>

<h1 align="center"><img src=".github/assets/EZCatch_logo_text-stroke.png" alt="EZCatch" width="210"></h1>

<p align="center">
  Review Minecraft Java mods on Windows and open the file, log, or class behind each finding.
</p>

<p align="center">
  <a href="https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip"><img src="https://img.shields.io/badge/Download-Windows%20x64%20ZIP-367344?style=for-the-badge" alt="Download the portable Windows x64 ZIP"></a>
</p>

<p align="center">
  <a href="#install-on-windows">📦 Setup</a> ·
  <a href="#first-scan">🔎 First scan</a> ·
  <a href="#what-a-finding-tells-you">🧾 Findings</a> ·
  <a href="#dictionary">🧩 Dictionary</a> ·
  <a href="README.es.md">🌐 Español</a>
</p>

<a name="install-on-windows"></a>

## 📦 Install on Windows

### ⚡ Quick install with PowerShell

Paste this command into Windows PowerShell 5.1 or PowerShell 7. It downloads the official installer and opens the setup wizard so you can choose a folder.

```powershell
& {
    $setup = Join-Path ([IO.Path]::GetTempPath()) "EZCatch-install-$([guid]::NewGuid()).ps1"
    irm 'https://raw.githubusercontent.com/saturnus25/EZCatch/84896c68b89951c136c934ad3ccf54374146ad15/install.ps1' -OutFile $setup -ErrorAction Stop
    & $setup
}
```

The suggested destination is `%LOCALAPPDATA%\Programs\EZCatch`. Use **Browse...** to pick another folder or select **Create an EZCatch subfolder**. To create `D:\Tools\EZCatch`, replace the `& $setup` line with `& $setup -InstallPath 'D:\Tools' -CreateFolder` and confirm the destination. `-ChoosePath` opens the folder picker directly and `-NoLaunch` leaves the app closed after setup.

Setup checks the size and SHA-256 of the published ZIP and preserves the dictionary on updates. To save and review the installer first, run `.\install.ps1` from its folder afterward. [Download installer](https://raw.githubusercontent.com/saturnus25/EZCatch/84896c68b89951c136c934ad3ccf54374146ad15/install.ps1) · [Review source](https://github.com/saturnus25/EZCatch/blob/84896c68b89951c136c934ad3ccf54374146ad15/install.ps1)

### 📦 Portable ZIP

Extract the [Windows x64 ZIP](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip) to a writable folder and open **EZCatch.exe**. Keep **dictionary.json** beside it. The built-in viewer requires WebView2 Evergreen. Exported HTML also opens in a browser. The desktop interface is in Spanish.

<a name="first-scan"></a>

## 🔎 First scan

1. **Pick where to look.** Use **Moderado** to include launcher folders and recent logs. To scan a single folder, choose **Elegir carpeta…** and clear **Incluir ubicaciones detectadas**.
2. **Click Analizar.** The **Hallazgos** screen shows matches, confidence levels and scan warnings.
3. **Open a finding.** Choose **Inspeccionar** to see its source and matched rule. Use **Exportar…** to save the HTML and JSON reports.

[See the actual findings screen with test files](.github/assets/ezcatch-results.png)

| Profile | Scope |
| --- | --- |
| **Básico** | Common locations, visible instances, mods and versions. |
| **Moderado** | Adds launchers, recent logs, and renamed or disabled archives. |
| **Profundo** | Expands the search and inspects additional JAR fields. |

### Controls

| Shortcut | Action |
| --- | --- |
| `Ctrl+Enter` | Start the scan |
| `Ctrl+F` | Search findings |
| `Enter` in the table | Inspect the selected finding |
| `Esc` | Return from details, warnings or instances |
| `Ctrl+E` | Export HTML and JSON |

<a name="what-a-finding-tells-you"></a>

## 🧾 What a finding tells you

![JAR files, logs and the optional JVM source converge on findings that can be exported to HTML and JSON](.github/assets/ezcatch-readme-evidence.png)

- 🗃️ **Files on disk.** EZCatch checks names, hashes and contents of Fabric, Quilt, Forge and NeoForge JARs. Declared names and internal classes can help identify a renamed archive.
- 📜 **Logs.** The report distinguishes historical traces from declarations in a loader's startup log.
- 🔬 **Java classes.** A class observed in the JVM records what Java loaded. Establishing whether a module was used during play requires additional evidence.
- 📄 **Reports.** HTML and JSON keep the source and matched rule with each finding.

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

[Releases](https://github.com/saturnus25/EZCatch/releases/latest) · [Issues](https://github.com/saturnus25/EZCatch/issues) · [Changelog](CHANGELOG.md) · [Technical specification](docs/ESPECIFICACION.md) · [Windows CI](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Third-party notices](THIRD-PARTY-NOTICES.txt)

_AI helped implement, test and document EZCatch._
