<p align="center">
  <img src=".github/assets/EZCatch_logo_text-stroke.png" alt="EZCatch" width="240">
</p>

# EZCatch

**Escáner portátil para revisar Minecraft Java en Windows.** Encuentra indicios de clientes y módulos en los archivos del juego, consulta las instancias abiertas y exporta las evidencias de cada hallazgo.

[![Última versión](https://img.shields.io/github/v/release/saturnus25/EZCatch?style=for-the-badge&logo=github&label=Release&color=367344)](https://github.com/saturnus25/EZCatch/releases/latest)
[![Windows x64](https://img.shields.io/badge/Port%C3%A1til-Windows%20x64-0078d4?style=for-the-badge)](#inicio-rápido)
[![Documentación](https://img.shields.io/badge/Docs-Espa%C3%B1ol%20%7C%20English-4b6070?style=for-the-badge)](README.md)

[Descargar](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip) · [Inicio rápido](#inicio-rápido) · [Controles](#controles) · [CLI](#cli-de-diagnóstico) · [Compilación](#compilación) · [Incidencias](https://github.com/saturnus25/EZCatch/issues) · [English](README.md)

> [!NOTE]
> **Desarrollo asistido por IA.** Se utilizó IA para ayudar a implementar, probar y documentar EZCatch.

![Tabla de hallazgos de EZCatch con el panel de evidencias abierto](.github/assets/ezcatch-results.png)

*Captura tomada con JAR y registros de arranque sintéticos.*

## Inicio rápido

### ZIP portátil

1. Descarga **EZCatch-win-x64.zip** de [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest).
2. Extrae el ZIP y abre **EZCatch.exe**. Mantén **dictionary.json** junto al ejecutable. Ambos vienen en el ZIP.
3. Empieza con **Moderado** para revisar rutas habituales de launchers y registros. Si quieres revisar una sola carpeta, pulsa **Elegir carpeta…** y desmarca **Incluir ubicaciones detectadas**.
4. Pulsa **Analizar**. Usa **Inspeccionar** para ver la regla que coincidió o **Exportar…** para guardar los informes HTML y JSON.

El ejecutable portátil incluye .NET y el motor Rust. El visor integrado usa WebView2 Evergreen. También puedes abrir el HTML exportado en un navegador.

### Verificar o abrir desde PowerShell

Cada versión incluye **SHA256SUMS.txt**. Una vez descargado el ZIP, compara su entrada con el resultado de este comando. [Archivos de la versión](https://github.com/saturnus25/EZCatch/releases/latest)

```powershell
Get-FileHash .\EZCatch-win-x64.zip -Algorithm SHA256
```

Los scripts [install.ps1](scripts/install.ps1) y [run.ps1](scripts/run.ps1) reciben la URL de una versión concreta y un SHA-256 de confianza. Ambos usan [release.ps1](scripts/release.ps1). Para analizar con la copia instalada, coloca el diccionario junto al ejecutable o impórtalo desde la app.

## Qué puedes hacer

| Revisar archivos del juego | Correlacionar instancias abiertas |
| :--- | :--- |
| Compara nombres, hashes y contenido de JAR. Puedes encontrar metadatos en archivos renombrados. Admite Fabric, Quilt, Forge y NeoForge. | Identifica procesos de Minecraft Java, busca sus carpetas y comprueba qué registro de arranque corresponde a cada sesión. |
| **Consultar clases de la JVM** | **Revisar y exportar hallazgos** |
| Activa `jcmd` experimental para consultar un juego abierto. La lectura pasiva de registros de carga se activa por separado. | Busca por familia, ruta o regla. Filtra por método o confianza y exporta los informes HTML y JSON. |

| Perfil | Alcance |
| --- | --- |
| **Básico** | Rutas conocidas del juego, instancias visibles, mods y versiones. |
| **Moderado** | Añade rutas de otros launchers, registros recientes y archivos renombrados o desactivados. |
| **Profundo** | Amplía el recorrido y revisa más artefactos y campos internos de los JAR. |

### Controles

| Acción | Atajo |
| --- | --- |
| Iniciar el análisis | `Ctrl+Enter` |
| Enfocar la búsqueda de hallazgos | `Ctrl+F` |
| Inspeccionar el hallazgo seleccionado | `Enter` dentro de la tabla |
| Volver desde el detalle, los avisos o las instancias | `Esc` |
| Exportar HTML y JSON | `Ctrl+E` |

### Minecraft abierto y diagnóstico Java

Con **Analizar Minecraft en ejecución** activado, EZCatch da prioridad a las carpetas de las instancias abiertas. Al terminar, abre **Ver instancias** para consultar el launcher, el proceso Java y la correlación de su arranque.

![Panel de preparación de EZCatch con las opciones de Java desplegadas](.github/assets/ezcatch-advanced.png)

Dentro de **Opciones avanzadas**, activa **Consultar clases con jcmd (experimental)** para consultar una JVM abierta con una herramienta local compatible. La consulta puede pausar el juego temporalmente. **Leer registros de carga de Java** lee los registros que la JVM ya estuviera generando. Ambas opciones empiezan desactivadas. [Compatibilidad, límites y pruebas de JVM](docs/MODULOS.md#consulta-directa-experimental-con-jcmd)

El informe distingue archivos en disco, rastros históricos, mods declarados al arrancar y observaciones de la JVM. Consulta la procedencia y la confianza de cada evidencia. Una coincidencia por sí sola no demuestra que el jugador haya utilizado un módulo.

## Diccionario externo

`dictionary.json` reúne las firmas y sus fuentes. Obtén una copia manualmente desde [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest) o el [directorio del diccionario](dictionary/). Guárdala junto al ejecutable o pulsa **Importar JSON**. EZCatch comprueba la nueva copia antes de sustituir la anterior. El análisis y los informes funcionan sin conexión.

El diccionario distingue identidades conocidas de nombres genéricos de módulos. Un alias puede aceptar distintas grafías y un módulo puede tener varias categorías. [Esquema](dictionary/schema.json) · [Coincidencias y fuentes](docs/MODULOS.md)

## CLI de diagnóstico

Desde una copia del repositorio en Windows, prueba el motor con los archivos sintéticos incluidos. El ejemplo guarda los informes en `.validation`.

```powershell
$output = Join-Path '.validation' ('demo-' + [guid]::NewGuid().ToString('N'))
cargo run --locked -p ezcatch-cli -- validate-dictionary dictionary/dictionary.json
cargo run --locked -p ezcatch-cli -- --portable-dir dictionary --data-dir .validation/cli-data scan --profile moderate --root tests/fixtures/minecraft --only-selected --output $output
```

La muestra incluye un archivo corrupto adrede para que puedas comprobar cómo se presenta un aviso. Usa `scan --help` para ver las opciones de la CLI.

## Compilación

Usa Windows x64, Rust estable con destino MSVC, las herramientas C++ de Windows y el SDK de .NET 10.

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
dotnet build gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release
powershell -NoProfile -File scripts/package.ps1
```

Rust analiza y genera los informes. WPF se comunica con el motor mediante un protocolo versionado de JSON Lines. El script de empaquetado genera el ZIP, los archivos individuales y sus sumas SHA-256 en `artifacts/release`.

[CI de Windows](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Especificación](docs/ESPECIFICACION.md) · [Cambios por versión](CHANGELOG.md) · [Avisos de terceros](THIRD-PARTY-NOTICES.txt)
