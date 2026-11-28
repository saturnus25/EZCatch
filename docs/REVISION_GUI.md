# Revisión de la interfaz de EZCatch

## Contexto y navegación

EZCatch es una utilidad local de Windows para analizar carpetas y revisar indicios. El flujo principal une preparación y hallazgos en una ventana. Mantener ambas áreas en el mismo flujo conserva filtros, selección y lectura de resultados al ajustar el alcance. En ventana estrecha, dos selectores con nombre muestran Preparar análisis o Hallazgos. Ambos paneles conservan los mismos controles, datos y selección al cambiar de vista.

En una ventana ancha, la vista dividida mantiene resultado y estado juntos. En una ventana estrecha, alternar los paneles permite dedicar toda la altura a la tabla o a la preparación. El informe sigue siendo una ventana aparte con un retorno explícito a los hallazgos.

## Inventario y mapa funcional

| Función | Entrada 0.2.0 | Entrada actual | Recuperación y comprobación |
| --- | --- | --- | --- |
| Ver diccionario y métodos | Tarjeta izquierda | Panel Diccionario | Estado, versión y disponibilidad permanecen visibles. |
| Actualizar, importar y volver al canal | Acciones del diccionario | Mismo panel | Error de JSON o red conserva la copia anterior. |
| Seleccionar perfil, carpeta o ubicaciones detectadas | Nuevo análisis | Preparación del análisis | Se puede quitar la carpeta o volver a elegirla. |
| Analizar y cancelar | Botones bajo los controles | Acciones de preparación | Progreso por fase, archivos e hilos. Cancelar conserva los resultados parciales. |
| Elegir hilos | Automático implícito | Opciones avanzadas de preparación | Automático, 1, 2, 4 u 8. |
| Buscar, ordenar y filtrar | Tabla de hallazgos | Filtros sobre la misma tabla | Contador visible, limpiar filtros y atajo Ctrl+F. |
| Revisar un hallazgo y abrir ubicación | Detalle de selección | Detalle bajo la tabla | Comparte la validación de rutas del informe. |
| Ver avisos del análisis | Informe HTML o JSON | Avisos en hallazgos e informe | Lista expandible con mensaje y ruta cuando existe. |
| Ver informe y volver | Ver informe y cerrar la ventana | Ver informe y Volver a hallazgos | La ventana principal conserva estado de revisión. |
| Exportar HTML y JSON | Selector de destino | Exportar informes | Confirmación de ubicación tras copiar ambos archivos. |
| Cerrar y comenzar otro análisis | Acciones de ventana y análisis | Mismos controles | Aviso si se perdería un informe sin exportar o un análisis en curso. |

## Flujos representativos

1. Primer uso. Abrir EZCatch y comprobar el diccionario. Elegir perfil o carpeta y analizar. Si faltan reglas, importar el JSON o actualizar.
2. Analizar una carpeta conocida. Elegir el alcance y seguir archivos e hilos. Cancelar si hace falta y consultar los resultados parciales.
3. Revisar. Buscar familia o regla, filtrar por método, seleccionar una fila y consultar criterio, origen o ubicación. Limpiar filtros si la tabla queda vacía.
4. Consultar avisos. Expandir la lista en el resultado, identificar la ruta omitida y repetir el análisis con la carpeta pertinente si procede.
5. Entregar. Abrir el informe, volver al mismo hallazgo y exportar. La app confirma el destino. Si un intento falla, el informe sigue disponible.

## Incidencias

| Prioridad | Problema | Cambio |
| --- | --- | --- |
| P1 | Repetir o cerrar podía descartar un informe temporal sin aviso. | Confirmación contextual para informes sin exportar. |
| P1 | Los resultados parciales indicaban un número de avisos sin mostrarlos en la ventana principal. | Lista expandible junto a los hallazgos. |
| P2 | Una ventana estrecha reservaba ancho fijo para preparación y recortaba la tabla. | Selector visible de panel con los mismos controles y la misma selección. |
| P2 | Para eliminar filtros había que resetear tres controles. | Una acción visible, más el recuento filtrado. |

Las comprobaciones de esta versión se registran al final de esta revisión.

## Validación

- La prueba WPF ejecutó una sesión real contra siete archivos sintéticos mediante el proceso EZC. Probó el diccionario local, un intento de importación inválida y la recuperación para un análisis a cuatro hilos.
- Produjo seis hallazgos y un aviso por un JAR corrupto. Se verificaron el estado parcial, el acceso al aviso, los filtros, el vaciado y restablecimiento de la tabla, la selección al cambiar de ancho y la exportación byte a byte de HTML y JSON.
- Se renderizó WPF fuera de pantalla a 1200 × 800 y 720 × 650. Se revisaron jerarquía, legibilidad, colores informativos, recorrido de paneles y columnas. A 720 × 650 la tabla conservó 115 unidades de alto con el detalle y los avisos disponibles.
- Pasaron 16 pruebas de Rust, el formato y Clippy. Los casos nuevos comprueban el reconocimiento Forge clásico, los JAR renombrados, los metadatos parcialmente válidos, la paridad serial/paralela y la cancelación durante un lote.
- Medición local con caché caliente y tres repeticiones por modo sobre 64 JAR sintéticos de 256 MiB en total. La mediana total del CLI fue 0,277 s con un hilo y 0,145 s con cuatro. Cada ejecución devolvió los mismos 64 hallazgos.
- La prueba de la interfaz fue fuera de pantalla y no reabrió Computer Use. El teclado físico, el lector de pantalla, el escalado del monitor y otros equipos quedan pendientes de verificación manual.


## Rediseño 0.4.0

La tabla prioriza el nombre del artefacto, su carpeta próxima, familia, método y confianza. El tema WPF reúne la superficie, el contraste de controles, los estados y la selección en colores semánticos de App.xaml. El inspector muestra la ruta completa y el criterio de cada coincidencia. En ancho amplio se ve junto a la tabla. En ancho compacto, Inspeccionar y Ver avisos abren paneles completos. Volver recupera la selección y los filtros.

Se verificaron una ejecución sintética en WPF, el filtro por método, la búsqueda, la vuelta desde evidencias, la lista de avisos y la exportación HTML y JSON. Se revisaron renders fuera de pantalla a 824 × 688, 720 × 625 y 1390 × 850. La validación de contraste cubre texto y estados en la paleta usada. El teclado físico, el lector de pantalla y los diálogos de sistema quedan fuera de la prueba automatizada.
