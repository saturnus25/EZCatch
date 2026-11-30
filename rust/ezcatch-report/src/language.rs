use ezcatch_core::{dictionary::Category, scan::ScanResult};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Es,
    En,
}

impl Language {
    pub(crate) fn text<'a>(self, spanish: &'a str, english: &'a str) -> &'a str {
        match self {
            Self::Es => spanish,
            Self::En => english,
        }
    }

    pub(crate) fn engine_label(self, label: &str) -> &str {
        if self == Self::Es {
            return label;
        }
        match label {
            "Básico" => "Basic",
            "Moderado" => "Moderate",
            "Profundo" => "Deep",
            "Baja" => "Low",
            "Media" => "Medium",
            "Alta" => "High",
            "Confirmada" => "Confirmed",
            "portátil" => "portable",
            "importado" => "imported",
            "Cliente encontrado en disco" => "Client artifact on disk",
            "Rastro histórico" => "Historical trace",
            "Mod declarado en el arranque activo" => "Mod declared at active startup",
            "Evento de carga de clase registrado" => "Recorded class-load event",
            "Clase observada en la JVM mediante jcmd" => "JVM class observed through jcmd",
            "Proceso visible" => "Visible process",
            "Nombre declarado" => "Declared name",
            "Clase Java" => "Java class",
            "Paquete Java" => "Java package",
            "Configuración de mixins" => "Mixin configuration",
            "Paquete de mixins" => "Mixin package",
            "Plugin de mixins" => "Mixin plugin",
            "Clase declarada por un mixin" => "Class declared by a mixin",
            "Manifiesto" => "Manifest",
            "Recurso interno" => "Internal resource",
            "Referencia en configuración" => "Reference in configuration",
            "Referencia en recurso" => "Reference in a resource",
            "Referencia en metadatos" => "Reference in metadata",
            "Descriptor de mixin" => "Mixin descriptor",
            "Descriptor de entrypoint" => "Entrypoint descriptor",
            "Clase en el JAR" => "Class in the JAR",
            "Evento de carga JVM" => "JVM class-load event",
            "Clase observada mediante jcmd" => "Class observed through jcmd",
            "Cargador no identificado" => "Unknown loader",
            "Carpeta no identificada o inaccesible" => "Folder unknown or inaccessible",
            "Carpeta compartida entre instancias" => "Folder shared by multiple instances",
            "Arranque sin correlación verificable" => "Startup log could not be matched",
            "Registro de arranque correlacionado" => "Startup log matched",
            "Instancia cerrada durante el análisis" => "Instance closed during the scan",
            "Instancia sin confirmar al finalizar" => "Instance unconfirmed at the end of the scan",
            "El hash identifica esos bytes. Su presencia no demuestra ejecución." => {
                "The hash identifies those bytes. Presence alone does not establish execution."
            }
            "Los campos internos son modificables. Varias señales del mismo JAR comparten origen." => {
                "Internal fields can be modified. Multiple signals from the same JAR share a source."
            }
            "El registro conserva un rastro. No acredita carga ni actividad en partida." => {
                "The log records a trace. Establishing loading or in-game activity requires additional evidence."
            }
            "El nombre del proceso es modificable y no identifica su actividad en partida." => {
                "The process name can be changed and reveals no in-game activity."
            }
            "El nombre o la ruta pueden coincidir con un artefacto ajeno o antiguo." => {
                "The name or path might match a different or older artifact."
            }
            "El cargador incluyó el mod en la lista de arranque de la instancia. Esto no verifica la carga efectiva ni el uso." => {
                "The loader listed the mod at startup. Establishing actual loading or use requires additional evidence."
            }
            "Nombre de entrada de clase en el JAR. La coincidencia no identifica una familia ni acredita carga o uso." => {
                "Class entry name in the JAR. Family attribution, loading, and use require additional evidence."
            }
            "Clase presente cuando la JVM respondió a jcmd. Su nombre es un indicio de módulo genérico. No demuestra activación ni uso." => {
                "The class was present when the JVM answered jcmd. Its name suggests a generic module. Activation and use require additional evidence."
            }
            "El registro de la JVM documenta un evento de carga en esa sesión. La clase puede haberse descargado. No demuestra activación ni uso." => {
                "The JVM logged a class-load event in this session. The class may have since unloaded. Activation and use require additional evidence."
            }
            "Referencia de nombre. No acredita por sí sola la identidad, la carga ni el uso de un módulo." => {
                "Name reference. Module identity, loading, and use require additional evidence."
            }
            _ => label,
        }
    }

    pub(crate) fn criterion(self, value: &str) -> std::borrow::Cow<'_, str> {
        if self == Self::En {
            for (spanish, english) in [
                ("Exacto: ", "Exact: "),
                ("Palabra: ", "Word: "),
                (
                    "Nombre o alias normalizado de ",
                    "Normalized name or alias of ",
                ),
            ] {
                if let Some(detail) = value.strip_prefix(spanish) {
                    return format!("{english}{detail}").into();
                }
            }
        }
        value.into()
    }

    /// Localize display fields consumed by the desktop inspector and JSON export.
    /// Rule descriptions and observations are supplied by the dictionary and scan.
    pub fn localize_evidence(self, result: &mut ScanResult) {
        if self == Self::En {
            for evidence in result
                .findings
                .iter_mut()
                .flat_map(|finding| &mut finding.evidence)
            {
                if evidence.category == Category::Module {
                    evidence.description = self.engine_label(&evidence.description).to_owned();
                }
                evidence.limitation = self.engine_label(evidence.limitation);
                evidence.criterion = self.criterion(&evidence.criterion).into_owned();
            }
        }
    }
}
