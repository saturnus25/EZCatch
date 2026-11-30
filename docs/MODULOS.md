# Detección de módulos en EZCatch

El diccionario 0.6.2 incluye 74 reglas de identidad, 133 entradas de módulo activas y 13 candidatos desactivados a falta de evidencia suficiente. InvMove y GuiMove son alias de InventoryMove. Los diccionarios anteriores de esquema 1 siguen siendo válidos. La importación valida el JSON y preserva la copia anterior si falla. La autenticidad depende de la publicación de origen. El motor funciona con archivos locales.

## Coincidencias

- El índice exacto se construye una vez al cargar el JSON. Admite 10.000 entradas y hasta 4 MiB por diccionario. Los alias ambiguos entre IDs activos se rechazan. Mayúsculas, espacios, guiones y guiones bajos se normalizan. Se evalúan prefijos, sufijos y clases internas. El informe conserva el nombre original.
- Las categorías son etiquetas múltiples. El nombre del paquete o de una sección de configuración no restringe la categoría atribuida al módulo.
- Se consultan clases y paquetes del directorio central ZIP sin descomprimir bytecode. También se revisan nombres de recursos, campos propios de metadatos y manifiestos, entrypoints, configuraciones y declaraciones de mixins y JAR anidados. La inspección de anotaciones JavaFML se reserva para Profundo.
- Se mantienen los límites de 64 MiB por ZIP, 4 MiB de directorio central, dos niveles de anidamiento, 16 MiB expandidos y 750 ms cooperativos por artefacto. Se admiten hasta 40.000 entradas por ZIP y 48.000 acumuladas por artefacto.
- Los JSON o TOML de configuración se leen de forma acotada en Moderado y Profundo, hasta 128 KiB. Se consultan nombres en contenedores de módulos definidos por el diccionario, con hasta un nivel de agrupación. Hasta cuatro configuraciones internas reconocibles pueden aportar contexto por JAR. No se copian valores privados.
- Dos nombres distintivos en clases separadas del mismo JAR y al menos una señal de contexto producen un indicio. Tres pueden dar confianza media. Varias representaciones del mismo módulo o ramas de una misma clase exterior no aumentan el umbral. Las referencias y los términos ambiguos aportan contexto. Dos claves distintivas en un mismo archivo de configuración pueden aparecer como referencia textual de confianza baja.
- Los JAR anidados se evalúan individualmente. La coexistencia en una JVM no atribuye las clases a un mismo cliente. Los módulos genéricos carecen de familia comercial.

La versión 0.6.0 añade cobertura para LiquidBounce Legacy, ForgeWurst, FDPClient y Ares. En Ares, el identificador corto y el paquete de mixins conservan confianza baja. AutoDrop, AutoReconnect, AutoRespawn, AutoTool y NameProtect solo aportan contexto al correlacionar módulos.

## Procedencia

Cada entrada enlaza sus fuentes en **module_detection.entries[].sources**. Un catálogo oficial verifica el nombre visible. Una ruta de código fuente fija verifica la forma Java. Las firmas genéricas no atribuyen el paquete ni la familia de un binario privado.

- [Módulos de Boze 2.0.7](https://boze.dev/features)
- [Meteor](https://github.com/MeteorDevelopment/meteor-client), [Wurst](https://github.com/Wurst-Imperium/Wurst7), [LiquidBounce](https://github.com/CCBlueX/LiquidBounce) y [ThunderHack Recode](https://github.com/Pan4ur/ThunderHack-Recode)
- [BleachHack](https://github.com/BleachDev/BleachHack), [Lambda](https://github.com/Lambda-Client/lambda), [KAMI Blue](https://github.com/kami-blue/client), [Earthhack](https://github.com/3arthqu4ke/3arthh4ck), [SalHack](https://github.com/ionar2/salhack) y [FDPClient](https://github.com/SkidderMC/FDPClient)
- [Documentación de Mio](https://docs.mioclient.me/faq/), [Future](https://futureclient.net/), [Vape](https://www.vape.gg/changelog/v4) y [Slinky](https://docs.slinky.gg/modules/combat/aim-assist/)

Pendientes: AutoBurrow, TotemAura, WaterWalk, AntiFall, FastMine, AntiSpectator, BedNuker, EntityESP, BedESP, OreESP, WallHack, SilentAim, SilentRotation. RusherHack, Raven, Inertia, Phobos, Rise, Augustus y Prestige conservan huecos sin corpus adicional verificable en esta entrega.


### Ampliación 0.6.1

- **Aristois.** Se reconoce el patrón de ruta del perfil de versión. La señal es de confianza baja. El framework EMC y el nombre del JAR comunitario carecen de regla de atribución al cliente original. [Wiki de Aristois](https://gitlab.com/Dyiing/aristois-wiki/-/wikis/how-to-modify-aristois/diff?version_id=de6ee3345a896d168e2fcca7bb5dd1fb7bf23fcf&view=inline) · [Descriptor generado por el instalador comunitario](https://github.com/Dxrmy/aristois-opensource/blob/4f63d897d0b5671384f2170072af1aabec3c32fb/installer/install.py)
- **Doomsday.** El nombre exacto del cargador publicado en su sitio aporta una señal de confianza baja en Descargas o en una carpeta seleccionada. La cobertura de binarios renombrados, hashes, clases y actividad de ejecución queda pendiente. [Página pública del proyecto](https://doomsdayclient.com/features)
- **Impact.** Se reconoce el formato de nombre de sus JAR versionados, de confianza baja. [Publicaciones de Impact Development](https://github.com/ImpactDevelopment/ImpactReleases/releases)
- **Seppuku, Momentum y KAMI.** Se reconocen los identificadores de sus descriptores originales. [Seppuku](https://github.com/seppukudevelopment/seppuku/blob/7956c5d6f74fac43e04e3f6466c4e7d236096e78/src/main/resources/mcmod.info) · [Momentum](https://github.com/momentumdevelopment/momentum/blob/6bede8ff300f3348a4eaf903ec3898481f7fe4ed/src/main/resources/mcmod.info) · [KAMI](https://github.com/zeroeightysix/KAMI/blob/7195851c1c319cdd0b79ff5618fde7e2f1b7ab5a/src/main/resources/fabric.mod.json)

La ampliación se verificó con descriptores públicos y archivos sintéticos, sin descargar ni ejecutar los clientes.


### Baritone y el fork de Meteor

- **Baritone.** Fabric declara el ID <code>baritone</code>. Los descriptores de Forge y NeoForge declaran <code>baritoe</code>. Una sola regla cubre ese ID compartido para que los alias del cargador no dupliquen la evidencia. [Fabric](https://github.com/cabaletta/baritone/blob/2264210f943d32f88f667cb3d4874c045ce963d4/fabric/src/main/resources/fabric.mod.json) · [Forge](https://github.com/cabaletta/baritone/blob/2264210f943d32f88f667cb3d4874c045ce963d4/forge/src/main/resources/META-INF/mods.toml) · [NeoForge](https://github.com/cabaletta/baritone/blob/2264210f943d32f88f667cb3d4874c045ce963d4/neoforge/src/main/resources/META-INF/neoforge.mods.toml)
- **Baritone (fork de Meteor).** Se reconoce el ID <code>baritone-meteor</code> en Fabric y, como señal de confianza baja, el descriptor <code>mixins.baritone-meteor.json</code> presente y válido dentro del archivo. Se requiere evidencia propia de Meteor Client para atribuir ese cliente. [Descriptor Fabric](https://github.com/MeteorDevelopment/baritone/blob/1cdb177f196fb49d11b59367a526b237e34dda97/fabric/src/main/resources/fabric.mod.json) · [Configuración de mixins](https://github.com/MeteorDevelopment/baritone/blob/1cdb177f196fb49d11b59367a526b237e34dda97/src/launch/resources/mixins.baritone-meteor.json)

Los nombres de archivo y las referencias en dependencias se excluyen de estas reglas. Las pruebas usan JAR sintéticos con metadatos mínimos.

## Minecraft abierto y otros launchers

Con ubicaciones detectadas, WPF consulta Minecraft en ejecución por defecto. La CLI usa **--active-instances**. El modo de carpeta exclusiva mantiene su alcance. La carpeta real de cada PID se incorpora antes de las demás raíces. Se utiliza el directorio explícito de la JVM cuando está disponible. Un wrapper desconocido requiere además argumentos de recursos y versión coherentes y marcadores locales de juego. La atribución del launcher puede venir del entrypoint, del proceso padre o de la ruta. El registro indica el origen de la atribución.

Además de .minecraft se prueban variantes de .tlauncher con estructura de juego. Moderado y Profundo añaden .minecraft/instances y candidatos de Prism, MultiMC, Lunar, Feather, Dawn, Modrinth, ATLauncher, Crystal, GDLauncher y CurseForge. Los candidatos se añaden como instalaciones cuando presentan marcadores de juego. Un launcher que oculte la carpeta, un proceso inaccesible, un proceso padre que haya terminado o un arranque solo con archivo de argumentos pueden quedar sin atribución.

- [Carpetas personalizadas en TLauncher](https://tlauncher.org/en/settings.html)
- [Directorios de SKlauncher](https://docs.skmedix.pl/faq/launcher-related)
- [Instancias separadas de Lunar](https://www.lunarclient.com/news/lunar-client-monthly-recap-june-2026)
- [Migración de Feather a Dawn](https://feathermc.com/)

## Registros de carga de Java

**Opciones avanzadas → Leer registros de carga de Java** está desactivado al inicio y funciona con cualquier perfil. En CLI usa **--active-instances --read-class-logs**. Se admite un registro que HotSpot ya genere mediante una opción como esta:

```text
-Xlog:class+load=info:file=logs/ezcatch-classes-%p.log:utctime,uptimemillis,pid,level,tags
```

La ruta se resuelve dentro del juego. El formato pide PID, hora UTC y uptime para correlacionar cada evento con esa sesión. Los límites son ocho registros, 8 MiB, 200.000 líneas y hasta 48 hallazgos por archivo, con seis segundos de trabajo cooperativo total. Se preserva el nombre de clase y el nombre base del JAR si Java lo declaró. Un evento permite afirmar que se registró una carga y no que la clase siguiera cargada, que el módulo se activara o que se utilizara. El JSON conserva el valor **verified_loaded** para el evento corroborado y usa **class_events_only** en la capacidad de verificación.

- [Registro unificado de clases](https://docs.oracle.com/en/java/javase/25/docs/specs/man/java.html)

## Consulta directa experimental con jcmd

Activa **Consultar clases con jcmd (experimental)** dentro de **Opciones avanzadas** con el análisis de instancias activas habilitado. En CLI usa `scan --active-instances --inspect-jvm --output <carpeta>`. La JVM puede llevar tiempo abierta. Si también quieres cotejar el historial de carga, activa **Leer registros de carga de Java** o añade `--read-class-logs`.

El motor comprueba el PID y la fecha de creación de Windows, identifica el Java de cada proceso por la instalación y busca un `jcmd.exe` de la **misma versión principal y arquitectura**. Examina el directorio del ejecutable activo, `JAVA_HOME`, `JDK_HOME`, `PATH`, ubicaciones habituales de JDK y runtimes del launcher oficial. Acepta herramientas verificables mediante Authenticode sin conexión y los runtimes sin firma del launcher oficial que coinciden con su estructura e inventario local. Si el runtime del juego contiene la herramienta, se puede usar esa copia. Se comprueba la versión informada por `VM.version` cuando la JVM anuncia ese comando.

La selección depende de `jcmd PID help` en cada JVM, porque la disponibilidad puede variar entre distribuciones de la misma versión de Java. EZCatch prueba estos inventarios en orden y pasa al siguiente que haya anunciado el proceso si no puede utilizar la respuesta:

1. `VM.classes`, sin modo detallado. Descarta las entradas marcadas solo como asignadas.
2. `VM.class_hierarchy`, sin pedir el detalle de interfaces.
3. `VM.classloaders show-classes=true fold=false`. Incluye la lista de clases sin agrupar cargadores equivalentes.

Ejecuta **un jcmd cada vez**, con un máximo de cuatro instancias, 6 segundos por comando y 22 segundos para la fase completa, dentro del tiempo del perfil. Admite hasta 16 MiB de listado, 64 KiB en consultas auxiliares, 8 KiB de errores, 200.000 filas de clase y 48 coincidencias reportadas por instancia. Si expira un comando, se detiene el cliente de diagnóstico y no se consulta otra JVM en ese análisis. La JVM puede seguir procesando un comando recibido. Los informes guardan la causa por PID y las coincidencias del diccionario, sin volcar el listado completo.

**Impacto en Windows.** EZCatch ejecuta la herramienta de diagnóstico normal y nunca implementa su propio attach ni intenta forzarlo. El attach estándar de algunas distribuciones de OpenJDK en Windows sí usa internamente escritura y un hilo remoto. La consulta puede producir una pausa y su coste depende de las clases cargadas. El resultado da una vista puntual de los nombres que proporcionó la JVM. Un nombre coincidente no atribuye por sí solo el cliente o JAR de origen ni acredita el uso de sus funciones.

- [jcmd de JDK 25](https://docs.oracle.com/en/java/javase/25/docs/specs/man/jcmd.html)
- [jcmd de JDK 21](https://docs.oracle.com/en/java/javase/21/docs/specs/man/jcmd.html)
- [Conexión de OpenJDK en Windows](https://github.com/openjdk/jdk/blob/master/src/jdk.attach/windows/native/libattach/VirtualMachineImpl.c#L450-L485)
- [Módulo de diagnósticos jdk.jcmd](https://docs.oracle.com/en/java/javase/25/docs/api/jdk.jcmd/module-summary.html)

### Pruebas en Windows

Minecraft vanilla 1.21.11 se lanzó en un directorio aislado, con el volumen maestro a cero y sin opciones de registro de clases. Se hicieron cinco consultas después de arrancar el cliente con cada runtime.

| Java | Comando anunciado y utilizado | Clases examinadas | Mediana de la consulta completa |
| --- | --- | ---: | ---: |
| 21.0.7 del launcher oficial | `VM.classes` | 11.968 | 1.094 ms |
| Temurin 25.0.5.1 | `VM.classes` | 12.129 | 860 ms |

Las diez consultas terminaron sin coincidencias genéricas. El juego seguía ejecutándose después de las cinco consultas en cada runtime. El tiempo incluye la preparación y las consultas auxiliares. No se midieron los tiempos de fotograma ni la pausa interna de Minecraft.

Una JVM de prueba cargó una clase vacía llamada `KillAura`. EZCatch la reconoció con el diccionario externo y otra JVM con el mecanismo Attach desactivado devolvió un diagnóstico independiente. Se obtuvieron respuestas reales de `VM.class_hierarchy` y `VM.classloaders show-classes=true fold=false` y se probaron los analizadores de esos formatos. En Temurin 8u512, `help` respondió sin anunciar inventarios compatibles y EZCatch informó ese motivo.


## Pruebas y rendimiento

Tres ejecuciones por caso en Windows con cuatro hilos, perfil Moderado y carpetas sintéticas seleccionadas. El total incluye inicio del proceso, lectura del diccionario, escaneo y generación de ambos informes. El tiempo de inspección se mide dentro del lector de JAR antes de la generación del informe. El porcentaje de CPU se expresa respecto a un núcleo lógico y puede exceder el 100 % con varios hilos.

| Datos de prueba | Tiempo 0.5.3 | Tiempo 0.6.0 | Tiempo 0.6.0 con 10.000 firmas | Pico RAM con 10.000 | CPU con 10.000 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Un JAR con 6.002 clases | 0,150 s | 0,153 s | 0,185 s | 127,2 MiB | 96 % |
| Un JAR con 30.002 clases | Rechazado por el límite anterior | 0,313 s | 0,348 s | 134,8 MiB | 95 % |
| 20 JAR con 120.040 clases | 0,371 s | 0,407 s | 0,421 s | 128,9 MiB | 287 % |

En el lote de 20 JAR con 10.000 firmas, la mediana fue de 55,7 ms de inspección media por JAR, 284.821 clases por segundo de extremo a extremo y 4,09 ms de construcción del índice. Se detectaron los veinte JAR positivos sintéticos. Las fixtures negativas de nombres por subcadena, artefactos separados, módulos repetidos, accesibilidad y texto libre quedaron fuera de los hallazgos esperados.

Se confirmó el formato real del registro con Temurin HotSpot 25 y el enlace de dos procesos sintéticos a directorios TLauncher y Dawn mediante WMI, con detección del perfil SKlauncher adicional, prioridad de raíces activas y rechazo de eventos con otro PID. No se midieron pausas ni impacto en una sesión real de Minecraft. Esa prueba necesitaría una sesión autorizada y datos de rendimiento separados. La función entrega eventos ya producidos y no envía comandos a la JVM.
