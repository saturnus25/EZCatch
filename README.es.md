<p align="center">
  <img src=".github/assets/EZCatch_logo_text-stroke.png" alt="EZCatch" width="240">
</p>

# EZCatch

**Escáner portátil para revisar indicios de clientes y módulos de Minecraft Java en Windows.** Inspecciona las carpetas del juego, identifica instancias abiertas y exporta las evidencias a HTML y JSON.

[![Última versión](https://img.shields.io/github/v/release/saturnus25/EZCatch?style=for-the-badge&logo=github&label=Release&color=367344)](https://github.com/saturnus25/EZCatch/releases/latest)
[![Windows x64](https://img.shields.io/badge/Portable-Windows%20x64-0078d4?style=for-the-badge)](#abrir-en-windows)
[![Windows CI](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml/badge.svg)](https://github.com/saturnus25/EZCatch/actions/workflows/build.yml)

[Descargar](https://github.com/saturnus25/EZCatch/releases/latest) · [Inicio rápido](#abrir-en-windows) · [Diccionario](#diccionario-externo) · [Compilación](#compilación) · [English](README.md)

![Vista de hallazgos de EZCatch](.github/assets/ezcatch-results.png)

*Captura de un análisis con archivos de prueba sintéticos.*

## Abrir en Windows

1. Descarga **EZCatch-win-x64.zip** de [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest).
2. Extrae el ZIP y abre **EZCatch.exe**. Mantén el archivo externo **dictionary.json** junto al ejecutable.
3. Selecciona un perfil o una carpeta y pulsa **Analizar**.

El visor integrado requiere el runtime Microsoft Edge WebView2 Evergreen. Los informes exportados también pueden abrirse en un navegador. El ejecutable incluye .NET y el motor Rust.

La pantalla muestra la versión, el origen, la antigüedad y el desglose de métodos del diccionario. Los hallazgos se pueden filtrar por método y confianza. El contador indica cuántos coinciden y Limpiar filtros recupera la lista completa. Ver avisos muestra los archivos y rutas omitidos. Selecciona una fila y pulsa Inspeccionar para revisar el criterio y copiar la ruta. En una ventana ancha, el inspector queda junto a la tabla. En una estrecha, Volver a hallazgos recupera la lista con su selección y los filtros. Para probarla con datos sintéticos, elige **tests/fixtures/minecraft**, deja desactivada la búsqueda en ubicaciones detectadas y selecciona **Moderado**. Las muestras se generan con python tests/fixtures/generate.py y solo contienen metadatos de ejemplo. Deben aparecer Meteor Client, Wurst, LiquidBounce y Meteorist. La copia de Meteor con nombre reconocible añade una evidencia por palabra y el JAR sintético de Meteorist produce una coincidencia por regex. El ZIP corrupto produce un aviso y el análisis conserva los demás resultados. Desde **Ver informe** se puede abrir el HTML integrado y pulsar **Abrir ubicación**. **Exportar** guarda HTML y JSON en una carpeta nueva dentro del destino elegido.

## Alcance de los perfiles

| Perfil | Alcance por defecto | Límites de recorrido |
| --- | --- | --- |
| Básico | Instancias activas detectadas, ubicaciones del launcher oficial y variantes de `.tlauncher` con estructura de juego, mods, versiones, configuraciones de instancia, JAR y procesos visibles | profundidad 4, 6.000 entradas, objetivo límite de 30 s |
| Moderado | Lo anterior más ubicaciones habituales de Prism, MultiMC, SKlauncher, Lunar, Feather, Dawn, Modrinth, ATLauncher, Crystal, GDLauncher y CurseForge, Descargas, carpeta personal superficial, caché de Fabric, ZIP, JAR desactivados y logs recientes | profundidad 6, 18.000 entradas, objetivo límite de 90 s |
| Profundo | Recorrido ampliado y configurable, temporales de usuario y nombres de artefactos de Prefetch visibles sin elevación | profundidad 12, 40.000 entradas, objetivo límite de 180 s |

Los perfiles pueden restringirse a una carpeta elegida. Los límites de tiempo son cooperativos. En Opciones avanzadas se pueden elegir 1, 2, 4 u 8 hilos. Automático utiliza hasta cuatro. El motor analiza cada lote en paralelo y combina evidencias y avisos en el orden del recorrido. En CLI, usa --threads 1 a --threads 8. El motor puede tardar más durante operaciones bloqueadas del sistema. Prefetch se enumera por nombre, con reglas explícitas si el diccionario las define. El corpus inicial carece de reglas específicas de procesos y Prefetch. El motor no lee memoria de procesos ni inspecciona mundos, perfiles de autenticación o cachés web. Los logs se limitan a 4 MiB por archivo y 8.192 bytes por línea. Las reglas de registros pueden exigir el contexto de la lista de Fabric o de la tabla de Quilt. Los informes muestran la línea, hora si se reconoce y el criterio, sin copiar el contenido original del registro.

El motor evita enlaces y junctions e inspecciona JAR de Fabric, Quilt, Forge clásico, Forge moderno y NeoForge. Lee sus descriptores, nombres declarados, rutas de clases y paquetes Java, configuraciones de mixins, campos propios del manifiesto, recursos y JAR anidados. Los entrypoints se reconocen en los descriptores de Fabric y Quilt, en el manifiesto y, cuando una regla apunta a la clase, mediante la anotación @Mod de JavaFML. Consulta los límites y campos exactos en la especificación. Moderado y Profundo reconocen archivos ZIP o JAR por su cabecera aunque pierdan la extensión, dentro de carpetas de mods, versiones y caché de Fabric. Los hashes se limitan a candidatos del ámbito de la regla y a 64 MiB por archivo. Los informes guardan avisos y estadísticas por regla. Si aparece un resultado vacío, revisa qué reglas se pudieron comprobar y el alcance aplicado.

## Diccionario externo

El ZIP de cada versión incluye el diccionario como archivo separado. Puedes obtener una copia manualmente desde [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest) o desde el [directorio del diccionario](dictionary/). Guárdala junto a **EZCatch.exe** o pulsa **Importar JSON**.

1. Una importación válida en **%LOCALAPPDATA%\\EZCatch\\dictionary.json** tiene prioridad.
2. Si falta esa importación, no es válida o se pulsa **Usar copia portátil**, se comprueba la versión junto al ejecutable.
3. Si ambas faltan o están dañadas, el motor indica que la búsqueda por firmas no está disponible. **Comprobar copia local** vuelve a validar los archivos disponibles.

El motor valida esquema, regex, procedencia declarada, IDs y presencia de reglas activas antes de sustituir una importación. Una importación fallida conserva la copia anterior. La validación de un archivo local comprueba su estructura, no la autenticidad de su origen. Los JSON anteriores de esquema 1 siguen siendo válidos. Las cachés firmadas del antiguo canal no se seleccionan. Los usuarios de ese canal deben tomar el JSON publicado e importarlo.

**Diccionario 0.5.0** conserva 58 reglas de identidad para 19 familias y añade un catálogo de módulos genéricos. Un módulo puede tener varias categorías y su detección no necesita atribuirse a una familia. Usa **jar_content** con **jar_field** para los nuevos campos. Los nombres declarados admiten coincidencia exacta, alias explícitos, palabras delimitadas y regex ancladas. Los recursos, los paquetes y los campos del manifiesto se comprueban sobre valores concretos. El diccionario y su esquema están en **dictionary/**. Las firmas son externas y pueden actualizarse sin recompilar.

## Minecraft en ejecución

Con las ubicaciones detectadas, **Analizar Minecraft en ejecución** viene marcado en la interfaz. En la CLI se activa con **scan --active-instances**. El motor da prioridad a las carpetas de las instancias activas al buscar en ubicaciones detectadas. Windows proporciona una consulta local de los procesos Java. El motor reconoce clases de arranque conocidas y busca la carpeta y versión con argumentos permitidos. Para wrappers de Prism Launcher y MultiMC con el diseño habitual de carpetas puede usar la ruta de los nativos y consultar **mmc-pack.json**. Cada instancia conserva su PID y hora de inicio. El informe indica cómo se atribuyó el launcher (clase de arranque, proceso padre o ruta), el perfil o cargador disponible y si se pudo correlacionar el registro. Las credenciales y la línea de comandos completa quedan fuera del informe.

- **Cliente encontrado en disco** identifica un artefacto presente, incluidos JAR anidados o desactivados. La asociación a una carpeta de juego solo indica dónde está el archivo.
- **Rastro histórico** indica una coincidencia en un registro sin vínculo verificable con un proceso activo o una traza de Prefetch si existe una regla para ella.
- **Mod declarado en el arranque activo** indica una coincidencia en una lista de Fabric o Quilt correlacionada con el PID y su hora de inicio. Forge y NeoForge tienen identificación de instancia y correlación de arranque cuando el formato es reconocible. Los mensajes de descubrimiento de archivos no se usan como listas de inicio de mods.
- **Evento de carga JVM** indica que un registro ya generado contiene una clase asociable a un PID y su sesión. Activa **Leer registros de carga de Java** en Opciones avanzadas o añade **--read-class-logs**. La opción viene desactivada. El inventario actual de clases, la activación de módulos y su utilización no se comprueban.

- **Clase observada mediante jcmd** indica que la JVM incluyó la clase en una consulta directa. Activa **Opciones avanzadas → Consultar clases con jcmd (experimental)**. En CLI usa `scan --active-instances --inspect-jvm --output <carpeta>`. El juego puede estar abierto desde antes y no requiere opciones de inicio adicionales. La consulta puede provocar una pausa temporal. El informe muestra el resultado por PID, incluida la causa si no se pudo obtener el inventario.

La correlación del registro de arranque requiere una carpeta única y una fecha de inicio coherente. La consulta directa comprueba la identidad del proceso antes de usar jcmd y vuelve a comprobar que siga disponible al recibir la respuesta. Las dos opciones de clase son independientes y vienen desactivadas. [Descubrimiento de Java, comandos y límites](docs/MODULOS.md#consulta-directa-experimental-con-jcmd)

## Compilación

Requiere Windows x64, Rust estable con destino x86_64-pc-windows-msvc, las herramientas C++ de Visual Studio y .NET SDK 10. Desde esta carpeta:

```powershell
rustup component add clippy rustfmt
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
dotnet build gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release
dotnet test gui/EZCatch.Wpf/EZCatch.Wpf.csproj -c Release --no-build
powershell -NoProfile -File scripts/package.ps1
```

El script genera el ZIP para Windows x64, el ejecutable, el diccionario externo y sus sumas SHA-256 en **artifacts/release**.

El proyecto WPF compila y empaqueta el motor Rust. El motor se extrae como EZC.exe a un directorio privado de la sesión. El proceso principal y el título de la ventana se llaman EZCatch. WPF se comunica por JSON Lines, con protocolo 1, eventos de progreso y una señal de cancelación por la entrada estándar. El código de informes y del análisis vive en Rust. El visor WPF sirve solo el HTML generado por el motor desde un origen local asignado al informe, y pide abrir ubicaciones por ID validado. Un informe autónomo mantiene las rutas seleccionables y la opción de copiar.

### CLI de diagnóstico

```powershell
$root = (Resolve-Path tests/fixtures/minecraft).Path
$store = Join-Path $PWD '.validation/cli-data'
$output = Join-Path $PWD ('informe-prueba-' + [guid]::NewGuid().ToString('N'))
cargo run --locked -p ezcatch-cli -- validate-dictionary dictionary/dictionary.json
cargo run --locked -p ezcatch-cli -- --portable-dir dictionary --data-dir $store scan --profile moderate --root $root --only-selected --output $output
```

## Mantenimiento y releases

**tools/update-dictionary/propose.py** comprueba releases de repositorios permitidos, calcula hashes en un archivo temporal y coteja el identificador Fabric. Solo genera propuestas desactivadas para revisión humana. El workflow adjunta el resultado como artefacto. Revisa procedencia, versión, alcance y falsos positivos antes de incorporar propuestas. El proceso de escaneo jamás consulta estos repositorios ni descarga sus JAR.

Los scripts **scripts/run.ps1** y **scripts/install.ps1** reciben la URL de un `EZCatch.exe` de [GitHub Releases](https://github.com/saturnus25/EZCatch/releases/latest) y un SHA-256 obtenido de un canal de confianza. Las sumas de cada versión se publican en **SHA256SUMS.txt**. Ambos scripts requieren **scripts/release.ps1** junto a ellos. La ejecución temporal elimina sus archivos de descarga al terminar. El instalador usa el Escritorio de Windows como destino por defecto y preserva diccionarios e informes del usuario. Usa **-Destination** si quieres instalar en otra carpeta.

### Verificación voluntaria con un perfil real

En la app, elige explícitamente la carpeta de una instancia y ejecuta cada perfil. Conserva los informes solo donde hayas elegido guardarlos. Contrasta los indicios con los artefactos que puedas identificar de forma independiente y registra recuentos de verdaderos positivos, falsos positivos y casos insuficientes. Un cliente usado anteriormente puede haber dejado de aparecer. Para añadir regresiones, recrea únicamente la estructura o el identificador con fixtures sintéticas.

Consulta **docs/ESPECIFICACION.md** para los criterios del proyecto y **CHANGELOG.md** para el alcance de la versión.

Consulta [la revisión de la interfaz](docs/REVISION_GUI.md) para el historial de diseño y [los avisos de terceros](THIRD-PARTY-NOTICES.txt) para las dependencias distribuidas.
