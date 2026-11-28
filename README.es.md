<p align="center">
  <img src=".github/assets/EZCatch_logo-stroke.png" alt="" width="100">
</p>

<h1 align="center">EZCatch</h1>

<p align="center">
  <strong>Escáner de Minecraft Java para Windows</strong><br>
  Revisa mods, instancias abiertas y evidencias desde una sola aplicación.
</p>

<p align="center">
  <a href="#instalar-en-windows"><img alt="Instalar con PowerShell" src="https://img.shields.io/badge/Instalar-PowerShell-367344?style=for-the-badge&amp;logo=powershell"></a>
  <a href="https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip"><img alt="Descargar ZIP portátil" src="https://img.shields.io/badge/ZIP-Windows%20x64-0078d4?style=for-the-badge"></a>
  <a href="https://github.com/saturnus25/EZCatch/releases/latest"><img alt="Última versión" src="https://img.shields.io/github/v/release/saturnus25/EZCatch?style=for-the-badge&amp;label=Release&amp;color=4b6052"></a>
</p>

<p align="center">
  <a href="#primer-análisis">Primer análisis</a> ·
  <a href="#controles">Controles</a> ·
  <a href="#cli-de-diagnóstico">CLI</a> ·
  <a href="https://github.com/saturnus25/EZCatch/issues">Incidencias</a> ·
  <a href="README.md">English</a>
</p>

## Instalar en Windows

Abre PowerShell y pega este comando. Funciona en Windows PowerShell 5.1 y PowerShell 7.

```powershell
& ([ScriptBlock]::Create((irm -UseBasicParsing 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1')))
```

La ventana propone **%LOCALAPPDATA%\Programs\EZCatch**. Pulsa **Instalar** para usar esa ruta, o **Examinar** para escoger otra. Puedes crear la carpeta desde el selector o marcar **Crear una subcarpeta EZCatch**.

<p align="center">
  <img src=".github/assets/ezcatch-setup.png" alt="Instalador de EZCatch con la ruta de destino, el selector de carpeta y la opción de crear una subcarpeta">
</p>

**¿Ya sabes dónde va?** Indica la ruta exacta al final. El instalador la crea si todavía no existe.

```powershell
& ([ScriptBlock]::Create((irm -UseBasicParsing 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1'))) -InstallPath 'D:\Herramientas\EZCatch'
```

Para crear **EZCatch** dentro de una carpeta base, usa `-CreateFolder`.

```powershell
& ([ScriptBlock]::Create((irm -UseBasicParsing 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1'))) -InstallPath 'D:\Herramientas' -CreateFolder
```

`-ChoosePath` abre el selector directamente. `-NoLaunch` deja instalada la aplicación sin abrirla. `-Confirmed` confirma el destino para una instalación desatendida.

El instalador verifica el tamaño y el SHA-256 del ZIP publicado en GitHub. Coloca **EZCatch.exe**, **dictionary.json** y los avisos de terceros en el destino. Al actualizar una instalación existente conserva su diccionario local. [Código del instalador](install.ps1)

### ZIP portátil

Descarga el ZIP, extráelo y abre **EZCatch.exe**. El ejecutable y **dictionary.json** van juntos. El visor integrado usa WebView2 Evergreen. Los informes exportados también se abren en el navegador. [Descargar ZIP](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip)

## Primer análisis

1. Elige **Moderado** para revisar las rutas habituales de launchers y sus registros.
2. Para revisar una sola carpeta, pulsa **Elegir carpeta…** y desmarca **Incluir ubicaciones detectadas**.
3. Pulsa **Analizar**. Abre **Inspeccionar** para ver la evidencia o **Exportar…** para guardar el HTML y el JSON.

![Tabla de hallazgos de EZCatch con el panel de evidencias abierto](.github/assets/ezcatch-results.png)

*Captura de un análisis con JAR y registros sintéticos.*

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

Rust analiza y genera los informes. WPF se comunica con el motor mediante un protocolo versionado de JSON Lines. El script de empaquetado genera el ZIP, el instalador, los archivos individuales y sus sumas SHA-256 en `artifacts/release`.

Se utilizó IA para ayudar a implementar, probar y documentar EZCatch.

[CI de Windows](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Especificación](docs/ESPECIFICACION.md) · [Cambios por versión](CHANGELOG.md) · [Avisos de terceros](THIRD-PARTY-NOTICES.txt)
