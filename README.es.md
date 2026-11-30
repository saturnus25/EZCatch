<a name="ezcatch"></a>

<h1 align="center"><img src=".github/assets/EZCatch_logo_text-stroke.png" alt="EZCatch" width="210"></h1>

<p align="center">
  <strong>Revisa mods y sesiones abiertas de Minecraft Java en Windows.</strong><br>Abre el archivo, registro o clase que originó cada hallazgo.
</p>

<p align="center">
  <a href="https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip"><img src="https://img.shields.io/badge/Descargar-ZIP%20Windows%20x64-367344?style=for-the-badge" alt="Descargar ZIP portátil para Windows x64"></a>
</p>

<p align="center">
  <a href="#instalar-en-windows">⚡ Instalar con PowerShell</a> ·
  <a href="#primer-análisis">🔎 Primer análisis</a> ·
  <a href="#qué-significa-un-hallazgo">🧾 Hallazgos</a> ·
  <a href="#diccionario-externo">🧩 Diccionario</a> ·
  <a href="README.md">🌐 English</a>
</p>

> [!NOTE]
> **Uso de IA.** Codex se utilizó como asistente para desarrollar, probar y documentar EZCatch.

<p align="center">
  <a href=".github/assets/ezcatch-results.png">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset=".github/assets/ezcatch-inspection-dark-centered.png">
      <img src=".github/assets/ezcatch-inspection-light-centered.png" width="905" alt="Captura real de Hallazgos en EZCatch con la lista de resultados y la evidencia del archivo seleccionado">
    </picture>
  </a>
</p>

<p align="center"><sub>EZCatch 0.7.0 revisando archivos de prueba. <a href=".github/assets/ezcatch-results.png">Abrir la captura completa</a></sub></p>

<a name="instalar-en-windows"></a>

## 📦 Instalar en Windows

### ⚡ Instalación rápida con PowerShell

Pega el bloque en Windows PowerShell 5.1 o PowerShell 7. El asistente en inglés te permite elegir dónde instalar EZCatch.

```powershell
& {
    $setup = Join-Path ([IO.Path]::GetTempPath()) "EZCatch-install-$([guid]::NewGuid()).ps1"
    irm 'https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1' -OutFile $setup -ErrorAction Stop
    & $setup
}
```

- **Elige la carpeta.** El asistente propone `%LOCALAPPDATA%\Programs\EZCatch`. Pulsa **Browse...** para cambiarla o marca **Create an EZCatch subfolder**.
- **Indica la ruta en el comando.** Para crear D:\Herramientas\EZCatch, sustituye la última llamada por `& $setup -InstallPath 'D:\Herramientas' -CreateFolder` y confirma el destino.

`-ChoosePath` abre el selector directamente y `-NoLaunch` deja la app cerrada al terminar.

El instalador verifica el tamaño y el SHA-256 del ZIP publicado y conserva el diccionario al actualizar. Si prefieres guardarlo y revisarlo primero, ejecútalo después desde su carpeta con `.\install.ps1`. [Descargar instalador](https://github.com/saturnus25/EZCatch/releases/latest/download/install.ps1) · [Ver código](install.ps1)

### 📦 ZIP portátil

Extrae el [ZIP para Windows x64](https://github.com/saturnus25/EZCatch/releases/latest/download/EZCatch-win-x64.zip) en una carpeta con permisos de escritura y abre **EZCatch.exe**. Deja **dictionary.json** a su lado. El visor integrado requiere WebView2 Evergreen. El HTML exportado también se abre en el navegador. En las compilaciones de este código puedes elegir **Español** o **English** en la barra superior y volver a abrir EZCatch. Los informes HTML nuevos usan el idioma elegido. Las descripciones del diccionario y los detalles técnicos pueden conservar su idioma de origen.

<a name="primer-análisis"></a>

## 🔎 Primer análisis

1. **Prepara el análisis.** Elige **Moderado** para incluir rutas de launchers y registros recientes. Para examinar una carpeta concreta, usa **Elegir carpeta…** y desmarca **Incluir ubicaciones detectadas**.
2. **Pulsa Analizar.** La vista **Hallazgos** muestra las coincidencias, la confianza y los avisos del recorrido.
3. **Abre la evidencia.** Selecciona un resultado y pulsa **Inspeccionar** para ver su origen y la regla que coincidió. Con **Exportar…** puedes guardar el informe en HTML y JSON.

| Perfil | Dónde mira |
| --- | --- |
| **Básico** | Ubicaciones habituales, instancias visibles, mods y versiones. |
| **Moderado** | Añade rutas de launchers, registros recientes y archivos renombrados o desactivados. |
| **Profundo** | Amplía el recorrido y consulta más campos internos de los JAR. |

**Atajos para revisar.** <kbd>Ctrl</kbd> + <kbd>Enter</kbd> analiza · <kbd>Ctrl</kbd> + <kbd>F</kbd> busca · <kbd>Enter</kbd> abre el hallazgo seleccionado · <kbd>Esc</kbd> vuelve · <kbd>Ctrl</kbd> + <kbd>E</kbd> exporta.

<a name="qué-significa-un-hallazgo"></a>

## 🧾 Qué significa un hallazgo

### Un archivo renombrado

La muestra del repositorio se llama `renombrado.jar`. Dentro lleva `fabric.mod.json` con el identificador `meteor-client`, que coincide con una regla del diccionario. En Hallazgos aparece como **Meteor Client** por sus metadatos JAR.

![El archivo sintético renombrado.jar contiene fabric.mod.json con el identificador meteor-client, asociado a la familia Meteor Client](.github/assets/ezcatch-renamed-jar.png)

### 🧭 Qué indica cada origen

- 🗂️ **Archivo en disco.** La regla coincide con el nombre, el hash o un dato interno del JAR. Se revisan archivos de Fabric, Quilt, Forge y NeoForge.
- 📜 **Rastro histórico.** La referencia quedó en un registro anterior.
- 🟢 **Arranque activo.** El cargador declaró un mod al iniciar una instancia identificada.
- 🔬 **Clase observada.** Java registró la carga de una clase o la consulta experimental la encontró en la JVM.

Los informes HTML y JSON conservan el origen y la regla de cada hallazgo. Para determinar si alguien utilizó un módulo durante una partida hace falta evidencia adicional.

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
