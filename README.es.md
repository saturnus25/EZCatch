<a name="ezcatch"></a>

<h1 align="center"><img src=".github/assets/EZCatch_logo_text-stroke.png" alt="EZCatch" width="210"></h1>

<p align="center">
  Revisa mods de Minecraft Java en Windows y consulta el archivo, registro o clase que respalda cada hallazgo.
</p>

<p align="center">
  <a href="https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip"><img src="https://img.shields.io/badge/Descargar-ZIP%20Windows%20x64-367344?style=for-the-badge" alt="Descargar ZIP portátil para Windows x64"></a>
</p>

<p align="center">
  <a href="#instalar-en-windows">📦 Instalación</a> ·
  <a href="#primer-análisis">🔎 Primer análisis</a> ·
  <a href="#qué-significa-un-hallazgo">🧾 Hallazgos</a> ·
  <a href="#diccionario-externo">🧩 Diccionario</a> ·
  <a href="README.md">🌐 English</a>
</p>

<a name="instalar-en-windows"></a>

## 📦 Instalar en Windows

### ⚡ Instalación rápida con PowerShell

Pega este comando en Windows PowerShell 5.1 o PowerShell 7. Se descargará el instalador oficial en inglés y se abrirá el asistente para elegir la carpeta.

```powershell
& {
    $setup = Join-Path ([IO.Path]::GetTempPath()) "EZCatch-install-$([guid]::NewGuid()).ps1"
    irm 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1' -OutFile $setup -ErrorAction Stop
    & $setup
}
```

El destino sugerido es `%LOCALAPPDATA%\Programs\EZCatch`. Usa **Browse...** para elegir otra carpeta o marca **Create an EZCatch subfolder**. Para crear `D:\Herramientas\EZCatch`, cambia la línea `& $setup` por `& $setup -InstallPath 'D:\Herramientas' -CreateFolder` y confirma el destino. `-ChoosePath` abre directamente el selector y `-NoLaunch` deja la app cerrada al terminar.

El instalador verifica el tamaño y el SHA-256 del ZIP publicado y conserva el diccionario al actualizar. Si prefieres guardarlo y revisarlo primero, ejecútalo después desde su carpeta con `.\install.ps1`. [Descargar instalador](https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1) · [Ver código](install.ps1)

### 📦 ZIP portátil

Extrae el [ZIP para Windows x64](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip) en una carpeta con permisos de escritura y abre **EZCatch.exe**. Deja **dictionary.json** a su lado. El visor integrado requiere WebView2 Evergreen. El HTML exportado también se abre en el navegador.

<a name="primer-análisis"></a>

## 🔎 Primer análisis

1. **Elige dónde mirar.** Usa **Moderado** para incluir rutas de launchers y registros recientes. Para revisar una sola carpeta, pulsa **Elegir carpeta…** y desmarca **Incluir ubicaciones detectadas**.
2. **Pulsa Analizar.** En **Hallazgos** verás las coincidencias, sus niveles de confianza y los avisos del recorrido.
3. **Abre un hallazgo.** Pulsa **Inspeccionar** para ver su origen y la regla que coincidió. Usa **Exportar…** si quieres guardar los informes HTML y JSON.

[Ver una captura real de Hallazgos con archivos de prueba](.github/assets/ezcatch-results.png)

| Perfil | Alcance |
| --- | --- |
| **Básico** | Ubicaciones habituales, instancias visibles, mods y versiones. |
| **Moderado** | Añade launchers, registros recientes y archivos renombrados o desactivados. |
| **Profundo** | Amplía el recorrido y consulta más campos internos de los JAR. |

### Controles

| Atajo | Acción |
| --- | --- |
| `Ctrl+Enter` | Iniciar el análisis |
| `Ctrl+F` | Buscar en hallazgos |
| `Enter` en la tabla | Inspeccionar el hallazgo seleccionado |
| `Esc` | Volver desde el detalle, los avisos o las instancias |
| `Ctrl+E` | Exportar HTML y JSON |

<a name="qué-significa-un-hallazgo"></a>

## 🧾 Qué significa un hallazgo

![Los JAR, los registros y la consulta opcional a la JVM dan lugar a hallazgos exportables en HTML y JSON](.github/assets/ezcatch-readme-evidence.png)

- 🗃️ **Archivos en disco.** EZCatch compara nombres, hashes y contenido de JAR de Fabric, Quilt, Forge y NeoForge. Los nombres declarados y las clases internas ayudan a identificar archivos renombrados.
- 📜 **Registros.** El informe distingue los rastros históricos de lo que el cargador declaró al arrancar.
- 🔬 **Clases de Java.** Una clase observada en la JVM deja constancia de lo que llegó a cargar Java. Determinar si se usó un módulo durante la partida requiere evidencia adicional.
- 📄 **Informes.** El HTML y el JSON conservan el origen y la regla que coincidió en cada hallazgo.

### Minecraft abierto

Con **Analizar Minecraft en ejecución** activado, se revisan primero las carpetas de los procesos de Minecraft detectados. Al terminar, **Ver instancias** muestra el launcher identificado y si se pudo asociar un registro de arranque a la sesión.

> [!CAUTION]
> La consulta experimental de clases con `jcmd` puede pausar el juego temporalmente. Se activa en **Opciones avanzadas**, requiere una herramienta local compatible y viene desactivada.

**Leer registros de carga de Java** es otra opción, también desactivada al inicio. Lee los eventos de carga que Java ya estuviera registrando. [Compatibilidad, límites y pruebas](docs/MODULOS.md#consulta-directa-experimental-con-jcmd)

<a name="diccionario-externo"></a>

## 🧩 Diccionario externo

**dictionary.json** contiene las reglas, alias y fuentes. Descárgalo manualmente, déjalo junto al ejecutable o selecciónalo con **Importar JSON**. EZCatch valida una copia nueva antes de sustituir la anterior. El análisis y los informes funcionan sin conexión. [Descargar diccionario](https://github.com/saturnus25/EZCatch/releases/latest/download/dictionary.json) · [Esquema](dictionary/schema.json) · [Fuentes y criterios](docs/MODULOS.md)

<a name="cli-de-diagnóstico"></a>

## 🖥️ CLI de diagnóstico

Desde la raíz del repositorio, prueba el motor en PowerShell con los archivos sintéticos. El ejemplo escribe `informe.html` e `informe.json` en `.validation`. La muestra contiene un JAR corrupto para que puedas ver cómo se presenta un aviso.

```powershell
$output = Join-Path '.validation' ('demo-' + [guid]::NewGuid().ToString('N'))
cargo run --locked -p ezcatch-cli -- validate-dictionary dictionary/dictionary.json
cargo run --locked -p ezcatch-cli -- --portable-dir dictionary --data-dir .validation/cli-data scan --profile moderate --root tests/fixtures/minecraft --only-selected --output $output
```

<a name="compilación"></a>

## 🛠️ Compilación

Para compilar desde la raíz usa Windows x64, Rust estable con destino MSVC, las herramientas de compilación C++ de Windows y el SDK de .NET 10. El ZIP y los artefactos con sus sumas SHA-256 quedan en `artifacts/release`.

```powershell
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
dotnet build gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release
powershell -NoProfile -File scripts/package.ps1
```

Al publicar una release estable en GitHub, adjunta el `install.ps1` generado por el empaquetado para que el comando de instalación rápida lo encuentre.

[Versiones](https://github.com/saturnus25/EZCatch/releases/latest) · [Incidencias](https://github.com/saturnus25/EZCatch/issues) · [Cambios por versión](CHANGELOG.md) · [Especificación](docs/ESPECIFICACION.md) · [CI de Windows](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml) · [Avisos de terceros](THIRD-PARTY-NOTICES.txt)

_Se utilizó IA para ayudar a implementar, probar y documentar EZCatch._
