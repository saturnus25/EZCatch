use super::{Instance, ScanState};
use crate::dictionary::ModuleIndex;
use serde::Serialize;

#[cfg(windows)]
mod windows;

#[derive(Debug, Default, Serialize)]
pub struct Diagnostic {
    pub java_version: Option<String>,
    pub jcmd_version: Option<String>,
    pub command: Option<&'static str>,
    pub status: &'static str,
    pub message: String,
    pub duration_ms: u64,
    pub classes_examined: usize,
    pub module_matches: usize,
}

pub(super) fn scan(instances: &mut [Instance], index: &ModuleIndex, state: &mut ScanState<'_>) {
    if instances.is_empty() {
        state.warn(
            None,
            "jcmd_sin_instancias",
            "jcmd: no se identificó una instancia de Minecraft Java.",
        );
        return;
    }
    #[cfg(windows)]
    windows::scan(instances, index, state);
    #[cfg(not(windows))]
    {
        let _ = index;
        state.warn(
            None,
            "jcmd_no_disponible",
            "La inspección de instancias con jcmd está disponible en Windows.",
        );
    }
}

#[cfg(any(windows, test))]
mod protocol {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum Query {
        Classes,
        Hierarchy,
        Loaders,
    }

    impl Query {
        pub(super) const ORDER: [Self; 3] = [Self::Classes, Self::Hierarchy, Self::Loaders];

        pub(super) fn command(self) -> &'static str {
            match self {
                Self::Classes => "VM.classes",
                Self::Hierarchy => "VM.class_hierarchy",
                Self::Loaders => "VM.classloaders",
            }
        }
    }

    pub(super) fn response(output: &str, pid: u32) -> Option<&str> {
        let (first, body) = output.split_once('\n')?;
        (first.trim().strip_suffix(':')?.parse::<u32>().ok()? == pid).then_some(body)
    }

    pub(super) fn available(body: &str, query: Query) -> bool {
        body.lines().any(|line| line.trim() == query.command())
    }

    pub(super) fn classes(body: &str, query: Query) -> Option<impl Iterator<Item = &str>> {
        let mut lines = body.lines();
        let first = lines.next()?.trim();
        let mut class_block = false;
        match query {
            Query::Classes if first.starts_with("KlassAddr ") && first.ends_with("ClassName") => {}
            Query::Hierarchy if first == "java.lang.Object/null" => lines = body.lines(),
            Query::Loaders if first == "+-- <bootstrap>" => {}
            _ => return None,
        }
        Some(lines.filter_map(move |line| {
            let line = line.trim();
            let name = match query {
                Query::Classes => {
                    let mut fields = line.split_ascii_whitespace();
                    address(fields.next()?)?;
                    fields.next()?.parse::<u64>().ok()?;
                    // Arrays have no state column and "allocated" instances aren't loaded.
                    match fields.next()? {
                        "loaded"
                        | "linked"
                        | "being_initialized"
                        | "fully_initialized"
                        | "initialization_error" => fields.last()?,
                        _ => return None,
                    }
                }
                Query::Hierarchy => {
                    let (name, loader) = line
                        .trim_start_matches(['|', ' ', '-', '+'])
                        .rsplit_once('/')?;
                    if loader != "null" {
                        address(loader)?;
                    }
                    name
                }
                Query::Loaders => {
                    let entry = line.trim_start_matches([' ', '|']);
                    if let Some(name) = entry.strip_prefix("Classes:") {
                        class_block = true;
                        name.trim()
                    } else if entry.is_empty()
                        || entry.starts_with('(')
                        || entry.starts_with("+--")
                        || entry.starts_with("Hidden classes:")
                    {
                        class_block = false;
                        return None;
                    } else if class_block {
                        entry
                    } else {
                        return None;
                    }
                }
            };
            // Keep ordinary binary names. Omit array and generated hidden-class descriptors.
            (name.len() <= 512
                && name.split('.').all(|part| {
                    let mut bytes = part.bytes();
                    bytes
                        .next()
                        .is_some_and(|b| b.is_ascii_alphabetic() || b"_$".contains(&b))
                        && bytes.all(|b| b.is_ascii_alphanumeric() || b"_$".contains(&b))
                }))
            .then_some(name)
        }))
    }

    fn address(value: &str) -> Option<()> {
        let digits = value.strip_prefix("0x")?;
        (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit())).then_some(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn uses_only_listed_commands_and_expected_pid() {
            assert_eq!(Query::ORDER[0], Query::Classes);
            let output = "42:\r\nThe following commands are available:\r\nVM.classes\r\nVM.classloader_stats\r\n";
            let body = response(output, 42).unwrap();
            assert!(response(output, 43).is_none());
            assert!(available(body, Query::Classes));
            assert!(!available(body, Query::Loaders));
        }

        #[test]
        fn separates_class_rows_from_unloaded_and_loader_metadata() {
            let classes_body = concat!(
                "KlassAddr  Size  State  Flags ClassName\n",
                "0x010 58 fully_initialized W a.modules.A\n",
                "0x020 58 allocated a.modules.B\n",
                "0x030 58 loaded a.modules.C\n",
                "0x050 10 [La.modules.D;\n",
                "0x060 58 linked a.modules.C/0x138\n",
            );
            assert_eq!(
                classes(classes_body, Query::Classes)
                    .unwrap()
                    .collect::<Vec<_>>(),
                ["a.modules.A", "a.modules.C"]
            );
            let hierarchy = "java.lang.Object/null\n|  |--a.modules.A/0x00000123\n|--bad/loader\n";
            assert_eq!(
                classes(hierarchy, Query::Hierarchy)
                    .unwrap()
                    .collect::<Vec<_>>(),
                ["java.lang.Object", "a.modules.A"]
            );
            let loaders = "+-- <bootstrap>\n | Classes: java.lang.Object\n | [Ljava.lang.Object;\n | a.modules.A\n | (3 classes)\n +-- app\n a.modules.FakeLoaderField\n";
            assert_eq!(
                classes(loaders, Query::Loaders)
                    .unwrap()
                    .collect::<Vec<_>>(),
                ["java.lang.Object", "a.modules.A"]
            );
            assert!(classes("Unknown diagnostic command", Query::Classes).is_none());
        }
    }
}
