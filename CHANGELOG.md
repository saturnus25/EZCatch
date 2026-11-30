# Cambios

## Sin publicar

- Selector persistente de español e inglés en WPF e informes HTML en el idioma elegido. La CLI admite el parámetro de análisis `--language es|en`.

## 0.7.1

- Instalador de Windows en inglés. La instalación rápida descarga el script incluido en la última release estable de GitHub.

## 0.7.0

- Instalador autocontenido para PowerShell con selector de carpeta, verificación del ZIP publicado y conservación del diccionario al actualizar.
- Motor separado en módulos de recorrido, registros y modelo de resultados. El diagnóstico de Windows separa la consulta de la captura del proceso.
- Ventana WPF organizada por preparación del análisis y revisión de resultados. El repositorio incorpora empaquetado reproducible y documentación en inglés y español.
- Consulta directa y optativa de clases JVM con jcmd en Minecraft abierto. Usa un diagnóstico compatible por instancia y admite tres formatos de inventario.
- Diagnóstico por PID en WPF, HTML y JSON con versión de Java, comando, duración y causas de omisión. El filtro de clases incluye tanto las consultas como los registros.
- Corrección de la precisión de la hora de inicio que Windows proporciona en WMI.

## 0.6.0

- Catálogo externo de módulos genéricos con alias normalizados, categorías múltiples y evidencia correlacionada por JAR.
- Procesamiento por índice de firmas, consulta central de JAR grandes y análisis selectivo de anotaciones en Profundo.
- Prioridad para el directorio real de una sesión activa y cobertura adicional de carpetas de launchers.
- Lectura opcional de registros de carga de Java y filtros específicos en WPF y HTML.

## 0.5.3

- Cabecera con el icono y el nombre EZCatch centrados en la misma línea.

## 0.5.2

- Símbolo oficial en la cabecera e icono multirresolución para las ventanas y el ejecutable.
- Tema verde inspirado en el logo, con los colores de confianza y avisos diferenciados.

## 0.5.1

- Tooltips con texto ajustado al ancho y colores de EZCatch en los controles y las celdas.
- Recorte redondeado en el panel de hallazgos para contener las filas, las cabeceras y las barras de desplazamiento.

## 0.5.0 · 25 de noviembre de 2026

- Distribución manual del diccionario desde GitHub. La GUI y la CLI comprueban e importan solo archivos locales. Se retiraron el canal HTTPS y sus dependencias.
- Detección por nombres declarados, paquetes y clases, mixins, manifiestos, recursos, entrypoints y JAR anidados con límites de tamaño, profundidad y tiempo.
- Correlación opcional de varias instancias de Minecraft Java con su carpeta y registro de arranque. Los informes distinguen presencia en disco, rastros históricos y declaraciones en el arranque activo. La carga efectiva de clases figura como no verificable en esta versión.
- Compatibilidad con diccionarios de esquema 1 y nuevas reglas de contenido en el diccionario externo 0.4.0.

## 0.4.0 · 25 de noviembre de 2026

- Nueva interfaz de escritorio con controles de tema oscuro y una tabla orientada al artefacto.
- Evidencias y avisos disponen de su propio panel. En ventanas estrechas se abren a ancho completo y volver conserva los filtros y la selección.
- Resumen de resultados por estado, copia de ruta y confirmaciones visibles desde cualquier vista.

## 0.3.0 · 24 de noviembre de 2026

- Análisis paralelo con lotes limitados y número de hilos configurable. El progreso y el informe JSON indican el número usado.
- Soporte de Forge clásico, archivos renombrados y recuperación de metadatos válidos de un archivo parcialmente dañado.
- Seis familias verificadas adicionales y 45 reglas activas.
- Interfaz adaptable con filtros restablecibles, avisos accesibles y protección para informes sin exportar.

## 0.2.0 · 23 de noviembre de 2026

- Reglas por palabra delimitada para nombres y listas de mods de Fabric. Nuevos patrones de nombre y 36 reglas activas en el diccionario externo.
- Interfaz con colores para confianza y estado, filtro por método y criterios visibles al seleccionar un hallazgo.
- La ventana mantiene el título EZCatch y ejecuta el motor auxiliar como EZC.exe.

## 0.1.0 · 23 de noviembre de 2026

- Primera versión de Windows con interfaz WPF y motor Rust conectado por JSON Lines.
- Tres perfiles de análisis, cancelación cooperativa, errores parciales y deduplicación.
- Diccionario separado del ejecutable, cobertura por familia, importación y canal HTTPS con firma Ed25519 y ETag.
- Informes HTML y JSON sin conexión. Búsqueda, filtros, orden y selección de ubicaciones desde WebView2.
- Reglas verificadas de clientes abiertos y complementos, señales de configuración publicadas y cuatro hashes de BleachHack contrastados con sus artefactos.
- Fixtures inertes y validación en Windows. La infraestructura de distribución y el canal oficial quedan configurables.
