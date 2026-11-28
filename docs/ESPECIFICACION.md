# EZCatch - Minecraft Cheat Scanner

> Especificación del proyecto | Actualizada el 25-11-2026 para EZCatch 0.5.0

La compilación se ejecuta desde la carpeta del repositorio, donde están el workspace de Cargo y el proyecto WPF.

## 1. Objetivo

EZCatch es una aplicación para Windows diseñada para acelerar una revisión de *Screenshare* (SS) de Minecraft. Busca indicios conocidos en archivos, mods, procesos, registros y otros artefactos del sistema; **no sustituye una revisión manual, no es un anticheat en tiempo real y no declara culpabilidad**.

**Principios:** análisis local, transparencia de las evidencias, reversibilidad, mínimos privilegios, resultados reproducibles y privacidad. No recopilar ni enviar información del usuario a un servidor. EZCatch analiza e importa diccionarios localmente. La descarga del diccionario se realiza fuera de la aplicación.

## 2. Tecnologías

- **Motor y lógica de escaneo:** Rust estable; biblioteca nativa con interfaz FFI C ABI, o proceso auxiliar con protocolo JSONL si se justifica técnicamente. Elegir una opción, documentar los compromisos y mantener **todo el análisis en Rust**.
- **GUI:** C# WPF, Windows 10/11 x64 (Windows 11 como plataforma prioritaria). Arquitectura de presentación MVVM o equivalente clara.
- **Informes:** HTML autónomo y JSON estructurado, generados por Rust. Apertura de archivos desde la vista WebView2 de la app mediante puente seguro con WPF.
- **Formato de reglas:** exclusivamente **`dictionary.json` externo**. Nunca integrar, incrustar, compilar ni empaquetar un diccionario de firmas en `EZCatch.exe` o en DLLs. El binario incluye el esquema de validación. Las firmas se distribuyen como JSON independiente.
- **Recursos:** el símbolo oficial identifica la cabecera y el icono de Windows. El ICO contiene tamaños de 16, 24, 32, 48, 64, 128 y 256 px. Los originales están en **assets/branding** y las variantes con contorno para GitHub en **.github/assets**.

## 3. Gestión del diccionario (requisito central)

### Fuente única de reglas

`dictionary.json` es independiente del ejecutable e incorpora las reglas de nombres/alias, expresiones regulares, hashes SHA-256, rutas, tokens de logs, identificadores JAR y sus metadatos de procedencia. La descarga se realiza manualmente desde GitHub. La aplicación usa exclusivamente archivos locales.

### Búsqueda y almacenamiento

1. Comprobar la importación persistente en **%LOCALAPPDATA%\\EZCatch\\dictionary.json**.
2. Si no es utilizable, comprobar **dictionary.json** junto a **EZCatch.exe**.
3. Si no existe una copia local válida con reglas activas, indicar que la búsqueda no está disponible.
4. Mostrar versión, fecha, origen y antigüedad de la copia activa.
5. Validar el JSON antes de importar. Sustituir la copia con una escritura atómica y conservar la anterior ante fallos. «Usar copia portátil» borra la importación seleccionada y vuelve a evaluar la copia junto al EXE.

No se consultan canales ni cachés de transporte de versiones anteriores. La distribución manual permite publicar la nueva versión del diccionario de forma independiente del ejecutable. El esquema valida estructura, expresiones, hash, procedencia declarada y cobertura. El origen de un archivo local se comprueba al descargarlo manualmente desde una publicación confiable.

### Generación de nuevas firmas

Crear una herramienta de mantenimiento separada (por ejemplo `tools/update_dictionary.py` o herramienta Rust) y un workflow programado de GitHub Actions que:

- Consulte fuentes oficiales permitidas y su procedencia (por ejemplo, `https://github.com/MeteorDevelopment/meteor-client` y `https://github.com/Wurst-Imperium/Wurst7`).
- Detecte nuevas versiones/releases o cambios relevantes sin asumir que todas las compilaciones publican JAR descargables.
- Obtenga **artefactos oficiales verificables** si se permite, calcule SHA-256 y extraiga metadatos sin ejecutar nada.
- Genere propuestas de nuevas reglas o una PR; **no incorpore automáticamente hashes no corroborados ni expresiones poco específicas**.
- Mantenga campos `source_url`, `release_tag`, `artifact_name`, `sha256`, `verified_at`, `confidence` y `notes`.
- Registre errores y no invente firmas, URLs, hashes o detecciones. Los hashes de un release solo detectan ese artefacto exacto, no variantes modificadas.

### Cobertura prioritaria de clientes

El primer corpus debe contemplar **Boze, Mio y Future** como familias prioritarias, junto con Meteor, Wurst, LiquidBounce, RusherHack, Vape y tantos otros clientes como se puedan documentar con fuentes fiables. Para cada familia, registrar una ficha de cobertura: `verified`, `partial` o `pending`, con fuentes, variantes conocidas, métodos de detección realmente sustentados y huecos pendientes.

Fuentes originales consultadas para identificar las familias (no constituyen por sí solas firmas ni garantizan acceso a binarios):

- Boze: https://boze.dev/
- Mio: https://mioclient.me/ y https://docs.mioclient.me/installation/
- Future: https://www.futureclient.net/

**Criterios de calidad:** evitar regex globales que identifiquen las palabras ambiguas `mio`, `future`, `boze`, etc. en cualquier contexto. Las coincidencias de nombre deben tener límites de palabra y contexto de Minecraft o extensiones concretas; los eventos de logs sin contexto se consideran débiles. Para un hash identificado con seguridad, conservar versión, procedencia del archivo, fecha de verificación y SHA-256 real. Los clientes privados pueden impedir comprobar versiones y hashes oficiales; señalizar esa limitación y no rellenarla con datos inventados.

El requisito de un "diccionario grande" se aborda mediante cobertura amplia **pero auditada**; no está permitido inflar cifras con familias no comprobadas, duplicados o patrones genéricos.

## 4. Esquema sugerido de `dictionary.json`

```json
{
  "schema_version": 1,
  "dictionary_version": "0.1.0",
  "published_at": "2026-11-23T00:00:00Z",
  "sources": [],
  "rules": [
    {
      "id": "example-meteor-jar-name",
      "family": "Meteor Client",
      "category": "filename",
      "pattern_type": "regex",
      "pattern": "(?i)^meteor-client(?:[-_].+)?\\.jar$",
      "locations": ["minecraft_mods"],
      "confidence": "medium",
      "description": "Ejemplo orientativo: requiere validación antes de publicarse",
      "source_url": "https://github.com/MeteorDevelopment/meteor-client",
      "enabled": false
    }
  ]
}
```

**El ejemplo está desactivado y NO es una firma validada.** El repositorio debe mantener un esquema JSON validable y pruebas para cada regla. Agrupar hashes en reglas `sha256`, identificadores de JAR en reglas `jar_metadata` y tokens de logs en reglas `log_pattern`. Rechazar categorías desconocidas de forma explícita.

## 5. Modos de escaneo

| Modo | Alcance | Objetivo |
| --- | --- | --- |
| **Básico** | Rutas de instalaciones detectadas de Minecraft; `mods`, `versions`, configuraciones pertinentes; procesos visibles; comparación de nombres, firmas JAR e hashes solo de archivos candidatos | Respuesta rápida, normalmente segundos; sin promesa de duración fija |
| **Moderado** | Todo lo anterior más launchers frecuentes, logs (`latest.log`, logs históricos recientes), archivos comprimidos soportados y ubicaciones adicionales típicas | Mayor cobertura manteniendo límites de recursos |
| **Profundo** | Todo lo anterior más recorrido ampliado configurable, artefactos accesibles de ejecución (p. ej., Prefetch), temporales y registros históricos pertinentes | Investigación orientativa; no implica análisis de memoria ni borrados recuperables |

Las rutas no deben construirse suponiendo que el usuario usa `C:\Users\...` o que `.minecraft` está siempre en `%APPDATA%`: detectar perfiles, launcher paths y directorios configurables. Evitar seguir symlinks/junctions en bucles; límites de tamaño/profundidad, tiempo y número de archivos; escaneo asíncrono, cancelable y con progreso.

Leer `latest.log` y otros logs **sin ejecutarlos**, detectando tokens o eventos con contexto acotado, número de línea y fecha cuando sea posible; advertir que los nombres en logs pueden ser menciones y no prueba de ejecución. No incluir conversaciones, tokens ni direcciones IP innecesarias en el informe.

### JAR / ZIP

Inspeccionar las entradas del ZIP/JAR sin cargar Java ni ejecutar clases; revisar metadatos como `fabric.mod.json`, `quilt.mod.json`, `META-INF/mods.toml` o manifiestos cuando existan. Proteger contra *zip bombs*, entradas gigantes y rutas maliciosas. Un nombre de clase o token genérico no debe generar confianza alta por sí solo.

## 6. Resultados y nivel de confianza

Separar claramente **identificación del artefacto** y **prueba de uso en partida**. No presentar porcentajes inventados de culpabilidad.

- **Confirmada (identidad):** hash SHA-256 exacto y verificado de un artefacto oficial conocido.
- **Alta:** combinación de identificadores internos específicos y evidencia adicional coherente.
- **Media:** coincidencia específica de ruta/nombre o eventos de log relevantes que requieren revisión.
- **Baja:** coincidencia débil o ambigua; mostrar siempre explicación y riesgo de falso positivo.

Ordenar por confianza y después por relevancia/fecha. Deduplicar un mismo archivo detectado por varias reglas conservando todas las evidencias. Registrar hashes, ruta, archivo, regla, fuente, criterio exacto, marca temporal y limitaciones; no alterar archivos investigados.

## 7. Interfaz WPF

- Pantalla inicial: nombre **EZCatch**, versión de app y de diccionario, estado de la copia local, botón de analizar.
- Tres modos: **Básico**, **Moderado**, **Profundo**; opción de seleccionar carpetas cuando corresponda.
- Durante escaneo: fase, contador, progreso estimativo si se conoce, cancelación y errores de acceso no fatales.
- Resultado: tabla filtrable por confianza, tipo de indicio, ruta y regla; enlace a informe HTML/JSON.
- Historial local opcional, sin telemetría.
- Indicadores claros de escaneo incompleto, permisos insuficientes o diccionario desactualizado.

## 8. Informes HTML / JSON

- HTML **autónomo** sin CDN ni recursos remotos, responsive y legible, con resumen, metodología, límites, fecha, versión de reglas, evidencias, rutas completas y filtros.
- JSON equivalente para análisis posterior.
- Escapar siempre HTML/JS e introducir rutas como datos, nunca código ejecutable.
- Botón **«Abrir ubicación»** en el HTML mostrado **dentro de EZCatch** (WebView2). La app valida que el mensaje venga del informe local confiable, que el identificador apunte a una evidencia del escaneo y que el archivo realmente esté permitido; invoca el Explorador para seleccionar el archivo o abrir su carpeta si desapareció.
- En un HTML autónomo abierto directamente con Edge/Chrome, **no prometer ejecución de Explorer**: ofrecer «Copiar ruta» y mostrar instrucciones alternativas. No introducir servidores HTTP locales, protocolos personalizados o bypasses de seguridad solo por esta función.
- Exportar a una carpeta elegida por el usuario, nunca eliminar el informe al limpiar una ejecución temporal.

## 9. Distribución

### Prioridad A: ejecutable único

`EZCatch.exe`, portátil, x64, Windows. Probar publicación WPF *single-file* con Rust nativo incluido y `IncludeNativeLibrariesForSelfExtract=true`. **Un único archivo de distribución no implica ausencia de extracción temporal interna.** El `dictionary.json` **NUNCA** va dentro del EXE; se obtiene manualmente e importa o se coloca junto al EXE.

### Alternativa B: ZIP portátil

`EZCatch-portable-win-x64.zip` con todos los binarios necesarios, **sin diccionario embebido**. Puede ofrecerse un ZIP separado para diccionario actualizado, por comodidad y uso sin Internet.

### Alternativa C: ejecución temporal desde PowerShell

`run.ps1` descarga desde una release oficial publicada de GitHub, verifica el SHA-256 contra un manifiesto confiable (idealmente firmado), extrae a una carpeta temporal, ejecuta, espera y limpia **solo sus archivos temporales**; conserva el diccionario persistente e informes. No prometer ejecución WPF+Rust totalmente en memoria. Requerir consentimiento y mostrar URL/origen; preferir ofrecer un script inspeccionable frente a depender exclusivamente de `irm | iex`.

### Alternativa D: instalador PS1

`install.ps1` descarga y verifica la release, instala en **la carpeta real Escritorio\EZCatch** obtenida con la API de Windows (no asumir `%USERPROFILE%\Desktop`), actualiza instalación sin borrar informes y ofrece inicio al finalizar. No solicitar UAC sin necesidad. Si no hay escritorio escribible, pedir carpeta.

No publicar comandos con URLs inventadas como instrucciones definitivas. Documentar la URL real únicamente cuando el repositorio y la release existan.

## 10. Estructura sugerida

```text
EZCatch/
├── AGENTS.md
├── README.md
├── docs/
│   └── ESPECIFICACION.md
├── dictionary/
│   ├── dictionary.json         # Externo al ejecutable y descargable por separado
│   └── schema.json
├── rust/
│   ├── ezcatch-core/
│   ├── ezcatch-report/
│   └── ezcatch-cli/             # útil para pruebas de integración
├── gui/
│   └── EZCatch.Wpf/
├── scripts/
│   ├── run.ps1
│   └── install.ps1
├── tools/
│   └── update-dictionary/
├── tests/
│   └── fixtures/               # Muestras sintéticas, nunca malware real
└── .github/workflows/
    ├── build.yml
    └── dictionary-update.yml
```

## 11. Seguridad y privacidad

- Todo análisis se hace localmente. Ningún log ni contenido del equipo investigado se sube automáticamente.
- La búsqueda debe ser **solo lectura**; nada de desactivar Defender, modificar políticas, leer credenciales, ejecutar muestras sospechosas ni inyectar en otros procesos.
- No solicitar elevación UAC por defecto; mostrar áreas no accesibles y cómo afectan la cobertura.
- Limitar regex (motor sin backtracking catastrófico, como `regex` de Rust), escaneo de archivos y descompresión.
- No interpretar la mera presencia de un cliente como prueba de infracción; algunos clientes pueden usarse legítimamente o dejar rastros históricos.
- Las firmas de repositorios públicos pueden quedarse obsoletas; ningún escáner de rutas promete detectar clientes ocultos o cargados solo en memoria.

## 12. Pruebas en un equipo real (con consentimiento)

El equipo del usuario ha ejecutado anteriormente varios clientes y servirá para evaluar EZCatch en condiciones reales. No asumir que todos los clientes siguen instalados ni que hay permisos para inspeccionar directorios externos sin seleccionar. El escaneo es siempre de solo lectura y debe realizarse **explícitamente** desde la interfaz.

- Ejecución inicial de los tres modos, registrando cobertura, tiempos reales, permisos denegados y posibles falsos positivos.
- Validación dirigida de Boze, Mio y Future: comprobar qué reglas están realmente disponibles y qué artefactos aparecen, sin convertir menciones casuales en confirmaciones.
- Comparar con evidencias conocidas por el propietario, y clasificar cada hallazgo como verdadero positivo, falso positivo, evidencia insuficiente o no verificable. El hecho de que un cliente se ejecutara en el pasado no garantiza que sobreviva rastro alguno.
- Nunca adjuntar a issues, repositorios o CI los logs originales del jugador, perfiles, rutas personales, IP, tokens ni binarios propietarios. Si se necesita regresión, producir una fixture sintética y desidentificada con permiso.
- No alterar ni borrar archivos de la máquina; si el usuario no autoriza un escaneo, no ejecutarlo. Los reportes se guardarán localmente en ubicación seleccionada.

## 13. Plan de desarrollo y criterios de aceptación

### Fase 1 - MVP funcional

1. Solución WPF con GUI usable y motor Rust conectado.
2. `dictionary.json` externo, schema, validador, importación y comprobación de copias locales.
3. Detección básica de rutas/archivos, hashes en candidatos, metadatos JAR y `latest.log`.
4. Tres modos diferenciados (el profundo puede empezar con un alcance limitado pero real, documentado).
5. Informe JSON + HTML autónomo con ruta y evidencia, y botón «Abrir ubicación» operativo desde WebView2.
6. Tests de parsing JSON, rutas, deduplicación, confidencias, JAR/ZIP y logs con fixtures sintéticas.
7. Publicación single-file probada o alternativa ZIP documentada; scripts `run.ps1` e `install.ps1` que funcionan **solo si existen URL y artefactos reales**.

### Fase 2 - Ampliación de corpus

1. Tooling de actualización de firmas de fuentes verificadas.
2. GitHub Actions para proponer firmas con revisión humana y publicar el diccionario por separado.
3. Más launchers, rutas y artefactos históricos, con regresión de falsos positivos.
4. Rendimiento, accesibilidad, firma de código opcional y UX refinada.

### Definición de terminado

- Compila desde cero en Windows x64 y se puede iniciar.
- Ninguna regla de detección se encuentra en el binario.
- Sin un diccionario utilizable, el motor indica que no puede ejecutar la búsqueda de firmas.
- Sin Internet pero con JSON válido: escaneo correcto e indicación de antigüedad.
- Un archivo renombrado con hash oficial se identifica; un archivo inocuo con nombre ambiguo **no** se presenta como confirmación.
- Desde la app, «Abrir ubicación» funciona para una evidencia válida; desde HTML externo existe fallback no ejecutable.
- Un fallo de permiso, archivo corrupto o ZIP malformado no derriba todo el escaneo.
- El informe explica inequívocamente que son indicios y que requiere revisión humana.

## 14. Fuentes técnicas de referencia

- Meteor: https://github.com/MeteorDevelopment/meteor-client
- Wurst7: https://github.com/Wurst-Imperium/Wurst7
- Boze: https://boze.dev/
- Mio: https://mioclient.me/ y https://docs.mioclient.me/installation/
- Future: https://www.futureclient.net/
- .NET single-file: https://learn.microsoft.com/en-us/dotnet/core/deploying/single-file/overview
- Seguridad WebView2: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security

*Estas URLs sirven para verificar orígenes y técnicas, no implican que haya firmas ya generadas ni un repositorio EZCatch publicado.*

## 15. Implementación de la versión 0.1.0

El proyecto implementado vive en la subcarpeta app del directorio de desarrollo. Como frontera Windows se eligió un proceso Rust auxiliar con protocolo JSON Lines versión 1. La GUI WPF extrae el motor integrado a su carpeta temporal de sesión. Los detalles de configuración, precedencia del diccionario, límites y empaquetado están en el README. El esquema vigente está en dictionary/schema.json y requiere fichas de cobertura y fechas de verificación. El ejemplo orientativo de la sección 4 conserva su valor ilustrativo.

El corpus inicial combina identificadores Fabric, listas de mods contextualizadas, nombres y marcadores de configuración, con hashes de cuatro artefactos de un proyecto abierto. Se enumeran procesos visibles y, en Profundo, nombres de entradas de Prefetch accesibles. El corpus de esta versión deja pendientes firmas específicas para esos dos ámbitos. El canal de descarga que existía entonces se retiró en 0.5.0.

### Actualización 0.2.0

El esquema v1 añade el tipo opcional word a los métodos de coincidencia. Las palabras de nombre exigen extensiones declaradas. En registros se evalúan sobre identificadores presentes en una lista de mods de Fabric Loader. Se etiquetan como evidencia de confianza baja. Los informes siguen usando el esquema 1 y exponen pattern_type en cada evidencia.


### Actualización 0.3.0

El motor mantiene un recorrido de carpetas acotado y analiza archivos en lotes paralelos. El coordinador conserva el orden de recorrido, la cancelación, los límites globales y la deduplicación. El informe JSON añade el número de hilos. El corpus verifica nuevos identificadores de Fabric y Forge clásico y los perfiles Moderado y Profundo reconocen cabeceras ZIP en carpetas de mods, versiones y caché de Fabric.

## 16. Plan previo para detectar instancias activas

EZCatch ya comprueba identificadores internos de mods en sus JAR y entradas de listas de mods de Fabric en registros. El identificador de un JAR se conserva al cambiar el nombre del archivo. Por ejemplo, la regla para Meteor Client reconoce el valor meteor-client en el campo id de fabric.mod.json. La enumeración actual de procesos comprueba el nombre y la ruta del ejecutable. En 0.4.0 la asociación de esos hallazgos con la instancia activa estaba pendiente. La sección siguiente describe la implementación.

### Asociar una instancia activa con su carpeta

1. Añadir la opción «Instancia en ejecución». Consultar el PID, la hora de inicio, la ruta del ejecutable y los argumentos de lanzamiento disponibles desde Windows. Identificar Minecraft Java mediante señales de arranque y usar el argumento de carpeta del juego cuando esté disponible. Un proceso javaw por sí solo no identifica una instancia.
2. Leer solamente los datos de lanzamiento necesarios para asociar la instancia. Extraer la carpeta y la versión de una lista explícita de argumentos permitidos. Excluir la línea de comandos original y credenciales como --accessToken de registros, diagnósticos e informes.
3. Examinar los JAR de la carpeta asociada y buscar una lista de mods del cargador correspondiente al arranque actual. Correlacionar el registro con la carpeta y la hora de inicio del proceso. Cuando la sesión no se pueda distinguir de otra, informar que la correlación no está disponible. Tratar permisos insuficientes y procesos que terminan durante el análisis como limitaciones de cobertura.
4. Mostrar la diferencia entre «JAR en disco» y «Mod listado en el arranque», indicando la carpeta o el registro que respalda cada hallazgo. Una lista de arranque identifica un mod declarado por el cargador para esa sesión. Comprobar el uso de sus funciones quedaría fuera de esa evidencia.
5. Mantener la consulta externa y de solo lectura. Utilizar los datos que ofrece Windows y los archivos de la instancia, sin adjuntar herramientas de diagnóstico a la JVM, leer su memoria, inyectar código, suspender hilos ni pedir elevación.

### Ampliar los campos de identificación de los JAR

Mantener la coincidencia exacta por identificador y admitir reglas de diccionario por palabras o expresiones regulares sobre el nombre declarado por el mod, como el campo name de Fabric o displayName de Forge. Registrar el campo y la regla que dieron la coincidencia. Usar alias verificados y considerar el nombre como indicio de baja confianza cuando es la única señal. Una mención en una descripción o dependencia identifica una referencia al otro mod y no debe atribuir su identidad al JAR que la contiene.

### Criterios de aceptación

- Detectar un JAR renombrado por su identificador y uno sin identificador conocido por un alias verificado en el nombre declarado.
- Evitar que un complemento de Meteor se atribuya a Meteor Client solo por mencionarlo como dependencia o en su descripción.
- Probar dos instancias de Minecraft en carpetas distintas y un proceso Java ajeno al juego. Un registro de un arranque anterior no debe convertirse en evidencia de la sesión actual.
- Verificar que un permiso insuficiente o el cierre del juego durante la consulta no interrumpen el resto del análisis. Confirmar que el informe no incluye tokens ni argumentos de lanzamiento sin filtrar.

Fuentes para el diseño

- [Propiedades de proceso disponibles en Windows](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-process)
- [Campos de identidad y dependencias en Fabric](https://docs.fabricmc.net/develop/loader/fabric-mod-json)
- [Descriptor de Meteor Client usado por el diccionario](https://github.com/MeteorDevelopment/meteor-client/blob/4f662b0470469f83ac1724fa7d52a4a121343fc2/src/main/resources/fabric.mod.json)

## 17. Implementación 0.5.0

### Diccionario local e identidad del artefacto

La aplicación, el motor y la CLI importan y validan el JSON local. La importación conserva la copia anterior si falla y los JSON del esquema 1 siguen funcionando. El código de mantenimiento de propuestas permanece separado del escaneo. La opción de GitHub corresponde a una descarga manual del usuario. Las firmas de clientes viven en el diccionario externo.

**jar_metadata** conserva las reglas exactas de ID. **jar_content** exige **jar_field**. El archivo de origen y, si corresponde, el miembro interno se incluyen en el informe.

| Campo | Valor consultado |
| --- | --- |
| name | Nombre propio del descriptor. Exacto con alias opcionales, palabra delimitada o regex anclada |
| class, package | Nombre Java derivado de la entrada .class regular del ZIP, incluidas secciones multi-release. No acredita que la JVM haya podido cargarla |
| mixin_config, mixin_package, mixin_plugin | Ruta de la configuración JSON reconocida, paquete o plugin declarados |
| manifest | Atributos de identidad permitidos en la sección principal, como implementation-title y automatic-module-name, expresados como clave=valor |
| resource | Ruta interna normalizada. La presencia de la ruta no autentica el contenido del recurso |
| entrypoint | FQCN en Fabric o Quilt, Main-Class, FMLCorePlugin o TweakClass del manifiesto. La clase debe figurar en el mismo JAR. En Forge y NeoForge, una regla de entrypoint puede examinar la anotación de clase @Mod de JavaFML si el ID está presente en el descriptor |

Fabric usa **fabric.mod.json**. Quilt usa **quilt.mod.json** con **quilt_loader.metadata.name** y sus descriptores de entrada. Forge clásico acepta **mcmod.info** como lista directa o bajo **modList**. Forge moderno y NeoForge usan **META-INF/mods.toml** o **META-INF/neoforge.mods.toml** según versión. El segundo admite el namespace **neoforge** y las reglas **forge** anteriores conservan su compatibilidad. Los mixins pueden proceder de descriptores, **[[mixins]]**, **MixinConfigs** del manifiesto o un JSON con nombre de mixins y estructura reconocida. Los JAR anidados declarados en Fabric, Quilt y **META-INF/jarjar/metadata.json** se priorizan. También se revisan entradas internas con extensión **.jar** dentro de los límites. Cada miembro se identifica por separado.

No se buscan firmas en descripciones, dependencias, textos de recursos ni referencias del constant pool. Una señal por nombre, paquete, manifiesto o recurso es de confianza baja. Las demás señales estáticas, excepto un SHA-256 validado por el diccionario, se limitan a confianza media. El máximo del artefacto es la confianza de su señal más fiable. Varios campos del mismo JAR comparten procedencia.

### Límites de inspección

El análisis es de solo lectura y la expansión se realiza en memoria. Un ZIP externo tiene un máximo de 64 MiB. Por cada archivo se aceptan directorios centrales de hasta 4 MiB, 8.192 entradas por ZIP y 16.384 acumuladas. Se rechazan directorios divididos, ZIP64, nombres duplicados y entradas fuera de los límites. Las rutas relativas peligrosas, enlaces y entradas cifradas no aportan señales. Se retienen hasta 24.576 señales acotadas.

Se permiten dos niveles de JAR internos, 12 miembros anidados y hasta 4 MiB por miembro. El límite total expandido es 16 MiB por archivo externo, con un tamaño máximo de 64 KiB para un descriptor, 256 KiB para una clase examinada por @Mod y una relación declarada de hasta 128:1. El tamaño comprimido también queda acotado por el límite de su tipo de entrada más 64 KiB. Se comprueban hasta 32 descriptores y 32 clases candidatas. El plazo por JAR es cooperativo y de 750 ms, sujeto al límite de perfil. La lectura por bloques comprueba tiempo y cancelación. Una operación del sistema bloqueada puede tardar más en devolver el control. Se registran omisiones y los otros archivos pueden seguir analizándose.

### Correlación de instancias y límites de JVM

La opción **Analizar Minecraft en ejecución** consulta **Win32_Process** mediante WMI local, con dos consultas acotadas de hasta cuatro segundos y hasta 64 procesos Java. El motor usa clases de lanzamiento, argumentos de carpeta y versión y convenciones de Prism o MultiMC cuando son verificables. Para esos wrappers puede tomar componentes de **mmc-pack.json** y mostrar la versión como dato de perfil. Un proceso **javaw.exe** por sí solo es insuficiente. Los argumentos completos y tokens no se exportan. La inspección de instancias activas requiere incluir ubicaciones detectadas.

El motor asocia cada PID al momento de inicio y una carpeta local con marcadores de Minecraft. Abre **logs/latest.log** y exige una cabecera de arranque reconocida, una hora local dentro de los primeros cinco minutos del proceso y un archivo modificado después de su inicio. Puede reconocer cabeceras de Fabric, Quilt y formatos concretos de Forge y NeoForge. Las declaraciones de mods se obtienen solo de la lista de Fabric o tabla de Quilt acompañadas de un arranque correlacionado. Una carpeta compartida, un inventario de JVM parcial o una fecha de inicio no confirmada impiden la atribución al PID. Al finalizar se vuelve a comprobar que el PID tenga la misma fecha de creación. La asociación depende de lo que reportan el cargador y Windows y no autentica el archivo de registro.

El JSON conserva **schema_version 1** y añade **runtime_checked**, **instances**, **effective_load_verification** y **instance_pids** para los artefactos en carpetas asociadas. Cada evidencia incluye **status**. Los valores principales son **disk**, **historical**, **active_startup** y el reservado **verified_loaded**. **visible_process** se usa para reglas de nombre de proceso. Una coincidencia histórica conserva la línea y el marcador acotado cuando existe. Cualquier estado describe una observación y no demuestra el uso de funciones del cliente.

Oracle documenta comandos **jcmd** que consultan clases de una JVM en ejecución. Requieren acceso de diagnóstico a la JVM y su impacto depende del volumen de clases. **-Xlog:class+load** y una grabación JFR configurada desde el inicio solo registran los eventos disponibles en esa sesión. Requerirían una configuración previa y vincular el registro y cada clase con su proceso y artefacto. No ofrecen una consulta universal y pasiva sobre una JVM ya iniciada. EZCatch deja la verificación efectiva como **not_supported**. La consulta implementada se limita a los datos de Windows y a los archivos de la instancia.

Referencias de implementación

- [Formato de metadatos de Fabric](https://docs.fabricmc.net/develop/loader/fabric-mod-json)
- [Formato publicado de Quilt](https://github.com/QuiltMC/rfcs/blob/main/specification/0002-quilt.mod.json.md)
- [Tabla de mods de Quilt Loader](https://github.com/QuiltMC/quilt-loader/blob/develop/src/main/java/org/quiltmc/loader/impl/QuiltLoaderImpl.java)
- [Descriptores de Forge](https://docs.minecraftforge.net/en/latest/gettingstarted/modfiles/)
- [Descriptores y entrypoints de NeoForge](https://docs.neoforged.net/docs/gettingstarted/modfiles/)
- [Arranque Java de Prism Launcher](https://github.com/PrismLauncher/PrismLauncher/blob/develop/launcher/minecraft/launch/LauncherPartLaunch.cpp)
- [Inventario de procesos de Windows](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-process)
- [Formato binario de clases JVM](https://docs.oracle.com/javase/specs/jvms/se25/html/jvms-4.html)
- [Comandos de diagnóstico de jcmd](https://docs.oracle.com/en/java/javase/25/docs/specs/man/jcmd.html)
- [Registro de eventos de carga de clases](https://docs.oracle.com/en/java/javase/25/docs/specs/man/java.html)


## 18. Implementación 0.6.0

La sección 17 describe la base 0.5.0. La versión 0.6.0 amplía la investigación a nombres de módulos genéricos sin atribuir familias por coincidencia de nombre. La selección de reglas, su índice, los umbrales, las exclusiones y la evidencia se documentan en [Detección de módulos](MODULOS.md). El orden de recorrido prioriza el directorio de una instancia activa. Los eventos de carga de clase son optativos y proceden de archivos ya generados por Java.

## 19. Implementación 0.7.0

La opción experimental de jcmd se ejecuta únicamente al solicitarla. El motor confirma el PID y la hora de creación con derechos limitados de consulta, identifica el Java en ejecución y utiliza una herramienta local de la misma versión principal y arquitectura. Envía solo comandos de diagnóstico de clases anunciados por la propia JVM. La consulta puede causar una pausa. El escaneo convencional y la lectura pasiva siguen disponibles.

Los informes conservan el esquema 1 y añaden `jcmd_requested`, `class_logs_requested` y `instances[].jcmd`. El estado de evidencia `jvm_snapshot` y el tipo `jcmd_class` identifican una clase que figuró en un inventario directo. `verified_loaded` sigue reservado para un evento de los registros de Java. El informe solo conserva clases coincidentes con el diccionario, la versión de Java, el comando y el resultado del diagnóstico. Consulta [detección y límites de jcmd](MODULOS.md#consulta-directa-experimental-con-jcmd).
