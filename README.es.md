<p align="center">
  <img src=".github/assets/EZCatch_logo-stroke.png" alt="" width="76">
</p>

<h1 align="center">EZCatch</h1>

<p align="center">
  Revisa mods y sesiones abiertas de Minecraft Java en Windows.
</p>

<p align="center">
  <a href="https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip"><img src="https://img.shields.io/badge/Descargar-ZIP%20Windows%20x64-367344?style=for-the-badge" alt="Descargar ZIP portátil para Windows x64"></a>
</p>

<p align="center">
  <a href="#instalar-en-windows">Instalador</a> ·
  <a href="#primer-análisis">Primer análisis</a> ·
  <a href="https://github.com/saturnus25/EZCatch/releases/latest">Versiones</a> ·
  <a href="README.md">English</a>
</p>

![EZCatch muestra los hallazgos de un análisis y la evidencia del JAR seleccionado](.github/assets/ezcatch-results.png)

<p align="center"><sub>Vista de hallazgos con archivos y registros sintéticos.</sub></p>

## Instalar en Windows

1. [Descarga el ZIP portátil](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip) y extráelo en la carpeta que quieras.
2. Abre **EZCatch.exe** y conserva **dictionary.json** junto al ejecutable.

El visor integrado necesita WebView2 Evergreen. Los informes HTML exportados se abren en el navegador.

<details>
<summary><strong>Usar el instalador con selector de carpeta</strong></summary>

Guarda el instalador en disco y revisa el script. Abre Windows PowerShell 5.1 o PowerShell 7 en esa carpeta y ejecuta el archivo. [Descargar instalador](https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1) · [Ver código](install.ps1)

```powershell
.\install.ps1
```

Usa **Examinar** para elegir una ubicación o marca **Crear una subcarpeta EZCatch**. El destino sugerido es `%LOCALAPPDATA%\Programs\EZCatch`.

<p align="center">
  <img src=".github/assets/ezcatch-setup.png" alt="Instalador de EZCatch con el selector de destino y la opción de crear una subcarpeta">
</p>

Este ejemplo crea `D:\Herramientas\EZCatch` bajo la ruta indicada.

```powershell
.\install.ps1 -InstallPath 'D:\Herramientas' -CreateFolder
```

Para usar una ruta exacta, pasa `-InstallPath` con la carpeta completa. `-ChoosePath` abre directamente el selector. `-NoLaunch` deja los archivos instalados sin abrir la app.

El instalador verifica el tamaño y el SHA-256 del ZIP publicado, y conserva tu diccionario al actualizar. Si Windows bloquea el script, usa el ZIP portátil.

</details>

## Primer análisis

1. Elige **Moderado** para revisar las rutas habituales de Minecraft, otros launchers y los registros recientes.
2. Si quieres analizar una sola carpeta, pulsa **Elegir carpeta…** y desmarca **Incluir ubicaciones detectadas**.
3. Pulsa **Analizar**. Usa **Inspeccionar** para ver la regla que dio lugar al hallazgo, o **Exportar…** para guardar el HTML y el JSON.

### Qué puedes comprobar

- **Mods renombrados.** EZCatch revisa nombres, hashes y contenido interno de los JAR de Fabric, Quilt, Forge y NeoForge.
- **Minecraft abierto.** Identifica procesos Java del juego, da prioridad a las carpetas de esas instancias y busca el registro de arranque de cada sesión.
- **Procedencia de cada hallazgo.** El informe distingue archivos en disco, rastros históricos, mods declarados en el arranque y clases vistas en la JVM. La evidencia indica qué se observó y con qué confianza. El uso del módulo requiere comprobaciones adicionales.

<details>
<summary><strong>Perfiles de análisis</strong></summary>

| Perfil | Qué revisa |
| --- | --- |
| **Básico** | Ubicaciones conocidas, instancias visibles, mods y versiones. |
| **Moderado** | Añade rutas de otros launchers, registros recientes y archivos renombrados o desactivados. |
| **Profundo** | Amplía el recorrido y revisa más artefactos y campos internos de los JAR. |

</details>

<details>
<summary><strong>Minecraft abierto y diagnóstico Java</strong></summary>

Activa **Analizar Minecraft en ejecución** y abre **Ver instancias** al terminar. Esa vista muestra el launcher identificado y el estado de la correlación con el registro de arranque.

<p align="center">
  <img src=".github/assets/ezcatch-advanced.png" alt="Opciones de EZCatch para consultar Minecraft en ejecución y leer registros de Java">
</p>

En **Opciones avanzadas** puedes activar **Consultar clases con jcmd (experimental)**. Usa una herramienta local compatible para consultar una JVM abierta y puede pausar el juego temporalmente. **Leer registros de carga de Java** consulta los registros que la JVM ya estuviera generando. Las dos opciones vienen desactivadas. [Compatibilidad, límites y pruebas](docs/MODULOS.md#consulta-directa-experimental-con-jcmd)

</details>

### Controles

| Atajo | Acción |
| --- | --- |
| `Ctrl+Enter` | Iniciar el análisis |
| `Ctrl+F` | Buscar en hallazgos |
| `Enter` en la tabla | Inspeccionar el hallazgo seleccionado |
| `Esc` | Volver desde detalle, avisos o instancias |
| `Ctrl+E` | Exportar HTML y JSON |

## Diccionario externo

El análisis y los informes funcionan sin conexión. **dictionary.json** contiene las firmas, alias y fuentes. Para cambiarlo, guarda una copia al lado del ejecutable o usa **Importar JSON**. EZCatch comprueba la nueva copia antes de sustituir la anterior. [Descargar diccionario](https://github.com/saturnus25/EZCatch/releases/latest/download/dictionary.json) · [Esquema](dictionary/schema.json) · [Fuentes y criterios](docs/MODULOS.md)

## CLI de diagnóstico

<details>
<summary><strong>Probar con los archivos sintéticos del repositorio</strong></summary>

Desde el repositorio, ejecuta estas líneas en Windows. Los informes quedan en `.validation`. Uno de los JAR está corrupto adrede para mostrar cómo se presenta un aviso.

```powershell
$output = Join-Path '.validation' ('demo-' + [guid]::NewGuid().ToString('N'))
cargo run --locked -p ezcatch-cli -- validate-dictionary dictionary/dictionary.json
cargo run --locked -p ezcatch-cli -- --portable-dir dictionary --data-dir .validation/cli-data scan --profile moderate --root tests/fixtures/minecraft --only-selected --output $output
```

Usa `scan --help` para ver las opciones de la CLI.

</details>

## Compilación

<details>
<summary><strong>Compilar y empaquetar para Windows x64</strong></summary>

Necesitas Rust estable con destino MSVC, las herramientas C++ de Windows y el SDK de .NET 10.

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
dotnet build gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release
powershell -NoProfile -File scripts/package.ps1
```

Rust analiza y genera los informes. WPF se comunica con el motor mediante un protocolo versionado de JSON Lines. El empaquetado deja el ZIP, el instalador y los archivos individuales con sus sumas SHA-256 en `artifacts/release`.

</details>

[Incidencias](https://github.com/saturnus25/EZCatch/issues) · [Cambios por versión](CHANGELOG.md) · [Especificación](docs/ESPECIFICACION.md) · [CI de Windows](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Avisos de terceros](THIRD-PARTY-NOTICES.txt)

_Se utilizó IA para ayudar a implementar, probar y documentar EZCatch._
