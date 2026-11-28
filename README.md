<p align="center">
  <img src=".github/assets/EZCatch_logo_text-stroke.png" alt="EZCatch" width="240">
</p>

# EZCatch

**A portable Windows scanner for reviewing Minecraft Java client and module evidence.** Scan game files, correlate running instances, and save findings as HTML and JSON.

[![Latest release](https://img.shields.io/github/v/release/saturnus25/EZCatch?style=for-the-badge&logo=github&label=Latest%20release&color=367344)](https://github.com/saturnus25/EZCatch/releases/latest)
[![Windows x64](https://img.shields.io/badge/Portable-Windows%20x64-0078d4?style=for-the-badge)](#quick-start)
[![Windows CI](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml/badge.svg)](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml)

[Download](https://github.com/saturnus25/EZCatch/releases/latest) · [Quick start](#quick-start) · [Dictionary](#dictionary) · [Build](#build-from-source) · [Issues](https://github.com/saturnus25/EZCatch/issues) · [Español](README.es.md)

![EZCatch showing the findings table and evidence inspector](.github/assets/ezcatch-results.png)

*Preview captured with synthetic test files.*

## Quick start

1. Download **EZCatch-win-x64.zip** from [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest).
2. Extract it and open **EZCatch.exe**. Keep **dictionary.json** alongside the executable.
3. Select a scan profile or a folder and start the scan. Pick a finding to see the source, confidence and rule that matched.

The portable build includes .NET and the Rust scanner. The built-in report viewer uses Microsoft Edge WebView2 Evergreen. Exported HTML reports also open directly in a browser. The desktop interface is in Spanish.

## What you can review

| Area | Details |
| --- | --- |
| **Game files** | Check file names, hashes and JAR contents. Metadata and class names can match even after a JAR is renamed. The scanner reads Fabric, Quilt, Forge and NeoForge formats without executing the JARs. |
| **Running instances** | Identify visible Minecraft Java processes and prioritize their game directories, including custom launcher layouts. Correlate startup logs where the session can be verified. |
| **Class diagnostics** | Enable experimental `jcmd` inspection to query an already running instance with a compatible local tool. Passive class-load logs are a separate option. Both options start off. |
| **Reports** | Review disk artifacts, historical traces, startup declarations and JVM class observations. Every match includes its source and what it establishes. A match does not establish that someone used a module. |

The scan and reports work offline. Direct JVM queries can pause the game temporarily, and EZCatch reports the cause when a compatible `jcmd` is missing or a JVM rejects the query. [JVM compatibility and limits](docs/MODULOS.md#consulta-directa-experimental-con-jcmd)

## Dictionary

The rule set is a separate JSON file. Get a copy from [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest) or the [dictionary directory](dictionary/). Keep it alongside the portable executable or select **Importar JSON** in the app. The scanner validates a replacement before switching to it.

Rules cover known artifact identities and generic module names. A generic name can belong to multiple categories and does not establish a specific client family. [Schema](dictionary/schema.json) · [Rules, sources and matching](docs/MODULOS.md)

## Build from source

Use a Windows x64 machine with stable Rust, the Windows MSVC build tools and the .NET 10 SDK.

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
dotnet build gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release
powershell -NoProfile -File scripts/package.ps1
```

[package.ps1](scripts/package.ps1) builds the portable ZIP and writes **SHA256SUMS.txt** to `artifacts/release`. Rust handles scanning and reports. WPF drives the desktop interface through the Rust CLI's versioned JSON Lines protocol.

[CLI example](README.es.md#cli-de-diagnóstico) · [Specification](docs/ESPECIFICACION.md) · [Changelog](CHANGELOG.md) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
