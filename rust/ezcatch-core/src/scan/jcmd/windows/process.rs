use super::{Tool, protocol};
use crate::scan::Instance;
use chrono::{DateTime, Utc};
use std::ffi::OsString;
use std::io::{self, Read};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED, FILETIME, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::Pipes::PeekNamedPipe;
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW, WaitForSingleObject,
};

const MAX_COMMAND: Duration = Duration::from_secs(6);
const MAX_ERROR_OUTPUT: usize = 8 * 1024;

#[derive(Debug)]
pub(super) struct Failure {
    pub(super) code: &'static str,
    pub(super) detail: String,
}

impl Failure {
    pub(super) fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    fn io(code: &'static str, operation: &str, error: io::Error) -> Self {
        // Display the Windows error category/code, never the raw subprocess output.
        let reason = error.raw_os_error().map_or_else(
            || format!("{:?}", error.kind()),
            |number| format!("error de Windows {number}"),
        );
        Self::new(code, format!("{operation} ({reason})."))
    }

    fn reply(stdout: &str, stderr: &str, success: bool) -> Option<Self> {
        // HotSpot reports rejected options at the start of the body.
        // Class list rows can legitimately name exception classes.
        let stdout_error = if success {
            stdout
                .lines()
                .find(|line| {
                    let line = line.trim();
                    !line.is_empty()
                        && !line
                            .strip_suffix(':')
                            .is_some_and(|pid| pid.parse::<u32>().is_ok())
                })
                .unwrap_or("")
        } else {
            &stdout[..stdout.floor_char_boundary(stdout.len().min(8192))]
        };
        let reply = format!("{stdout_error}\n{stderr}").to_ascii_lowercase();
        let details = if reply.contains("attachnotsupportedexception")
            && (reply.contains("does not support")
                || reply.contains("doesn't support")
                || reply.contains("disabled")
                || reply.contains("not support"))
        {
            (
                "attach_disabled",
                "La JVM tiene desactivado el mecanismo Attach o no lo admite.",
            )
        } else if reply.contains("access is denied")
            || reply.contains("access denied")
            || reply.contains("permission denied")
            || reply.contains("error 5")
        {
            (
                "access_denied",
                "Windows o la JVM denegaron el acceso de diagnóstico. Comprueba que ambos procesos se ejecutan con la misma cuenta y nivel de permisos.",
            )
        } else if reply.contains("unknown diagnostic command")
            || reply.contains("unknown argument")
            || reply.contains("unknown option")
            || reply.contains("illegalargumentexception:")
        {
            (
                "command_rejected",
                "La JVM rechazó el comando o sus opciones.",
            )
        } else if reply.contains("not a hotspot")
            || reply.contains("target vm not loaded")
            || reply.contains("attachnotsupportedexception")
            || reply.contains("could not attach")
        {
            (
                "attach_rejected",
                "jcmd no pudo adjuntarse a la JVM por el mecanismo de diagnóstico normal.",
            )
        } else if !success
            || reply.contains("exception occurred")
            || reply.contains("attach failed")
        {
            (
                "jcmd_failed",
                "jcmd terminó con un error de diagnóstico no reconocido.",
            )
        } else {
            return None;
        };
        Some(Self::new(details.0, details.1))
    }
}

pub(super) fn budget(deadline: Instant, cancel: &AtomicBool) -> Result<(), Failure> {
    if cancel.load(Ordering::Relaxed) {
        Err(Failure::new("cancelled", "Consulta cancelada."))
    } else if Instant::now() >= deadline {
        Err(Failure::new(
            "timeout",
            "Se agotó el tiempo de diagnóstico. Se detuvo la espera de jcmd. La JVM puede seguir procesando una consulta ya recibida.",
        ))
    } else {
        Ok(())
    }
}

pub(super) struct Target {
    pid: u32,
    process: OwnedHandle,
}

impl Target {
    pub(super) fn open(instance: &Instance) -> Result<Self, Failure> {
        // Limited query and wait rights only. Hold the identity across all jcmd calls.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE,
                0,
                instance.pid,
            )
        };
        if handle.is_null() {
            return Err(Failure::io(
                "process_unavailable",
                "No se pudo abrir el proceso Java para confirmar su identidad",
                io::Error::last_os_error(),
            ));
        }
        let process = unsafe { OwnedHandle::from_raw_handle(handle) };
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if unsafe {
            GetProcessTimes(
                process.as_raw_handle(),
                &mut creation,
                &mut exit,
                &mut kernel,
                &mut user,
            )
        } == 0
        {
            return Err(Failure::io(
                "process_unavailable",
                "No se pudo comprobar la hora de inicio de Java",
                io::Error::last_os_error(),
            ));
        }
        let ticks = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
        let birth = DateTime::<Utc>::from_timestamp(
            (ticks / 10_000_000) as i64 - 11_644_473_600,
            ((ticks % 10_000_000) * 100) as u32,
        );
        if birth.is_none_or(|time| {
            (time - instance.started_at)
                .num_microseconds()
                .is_none_or(|us| us.unsigned_abs() > 1)
        }) {
            return Err(Failure::new(
                "process_changed",
                "El PID ya no corresponde a la instancia de Minecraft detectada.",
            ));
        }
        let target = Self {
            pid: instance.pid,
            process,
        };
        target.check_alive()?;
        Ok(target)
    }

    fn check_alive(&self) -> Result<(), Failure> {
        if unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) } == WAIT_TIMEOUT {
            Ok(())
        } else {
            Err(Failure::new(
                "process_ended",
                "La instancia se cerró o dejó de estar disponible durante el diagnóstico.",
            ))
        }
    }

    pub(super) fn image_path(&self) -> Result<PathBuf, Failure> {
        let mut path = vec![0_u16; 32_768];
        let mut length = path.len() as u32;
        if unsafe {
            QueryFullProcessImageNameW(
                self.process.as_raw_handle(),
                0,
                path.as_mut_ptr(),
                &mut length,
            )
        } == 0
        {
            return Err(Failure::io(
                "process_unavailable",
                "No se pudo conocer la ruta del Java en ejecución",
                io::Error::last_os_error(),
            ));
        }
        let path = PathBuf::from(OsString::from_wide(&path[..length as usize]));
        if path.file_name().is_some_and(|name| {
            name.eq_ignore_ascii_case("java.exe") || name.eq_ignore_ascii_case("javaw.exe")
        }) {
            Ok(path)
        } else {
            Err(Failure::new(
                "process_changed",
                "La imagen del proceso ya no corresponde a un ejecutable Java reconocido.",
            ))
        }
    }

    pub(super) fn query(
        &self,
        tool: &Tool,
        args: &[&str],
        maximum: usize,
        deadline: Instant,
        cancel: &AtomicBool,
    ) -> Result<String, Failure> {
        let deadline = deadline.min(Instant::now() + MAX_COMMAND);
        budget(deadline, cancel)?;
        self.check_alive()?;
        let bin = tool.exe.parent().expect("herramienta con directorio");
        let mut command = Command::new(&tool.exe);
        command
            .current_dir(bin)
            .env("PATH", bin)
            .arg(self.pid.to_string())
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);
        for var in [
            "JAVA_TOOL_OPTIONS",
            "JDK_JAVA_OPTIONS",
            "_JAVA_OPTIONS",
            "CLASSPATH",
            "JDK_ALTERNATE_VM",
            "IBM_JAVA_OPTIONS",
            "OPENJ9_JAVA_OPTIONS",
            "JAVA_OPTIONS",
        ] {
            command.env_remove(var);
        }
        let mut child = command
            .spawn()
            .map_err(|err| Failure::io("spawn_error", "No se pudo ejecutar jcmd", err))?;
        let mut out = child.stdout.take().expect("stdout canalizado");
        let mut err = child.stderr.take().expect("stderr canalizado");
        let result = (|| {
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            loop {
                budget(deadline, cancel)?;
                let status = child.try_wait().map_err(capture_failed)?;
                let count = read_available(&mut out, &mut stdout, maximum)?
                    + read_available(&mut err, &mut stderr, MAX_ERROR_OUTPUT)?;
                if count == 0 {
                    if let Some(status) = status {
                        self.check_alive()?;
                        let stdout = String::from_utf8_lossy(&stdout);
                        let stderr = String::from_utf8_lossy(&stderr);
                        if let Some(error) = Failure::reply(&stdout, &stderr, status.success()) {
                            return Err(error);
                        }
                        return protocol::response(&stdout, self.pid)
                            .map(str::to_owned)
                            .ok_or_else(|| {
                                Failure::new(
                                    "response_format",
                                    "jcmd no devolvió una cabecera con el PID solicitado.",
                                )
                            });
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        })();
        if result.is_err() {
            // This is the diagnostic child only. Never signal the target process.
            let _ = child.kill();
            let _ = child.wait();
        }
        result
    }
}

fn capture_failed(error: io::Error) -> Failure {
    Failure::io(
        "capture_error",
        "Falló la lectura de la respuesta de jcmd",
        error,
    )
}

fn read_available(
    pipe: &mut (impl Read + AsRawHandle),
    data: &mut Vec<u8>,
    maximum: usize,
) -> Result<usize, Failure> {
    let mut available = 0;
    let ok = unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            &mut available,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error().map(|code| code as u32) {
            Some(ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED) => Ok(0),
            _ => Err(capture_failed(error)),
        };
    }
    if available == 0 {
        return Ok(0);
    }
    if data.len().saturating_add(available as usize) > maximum {
        return Err(Failure::new(
            "output_limit",
            "La respuesta de jcmd superó el límite de salida. El inventario parcial se descartó.",
        ));
    }
    let mut buffer = [0_u8; 8192];
    let count = (available as usize).min(buffer.len());
    let read = pipe.read(&mut buffer[..count]).map_err(capture_failed)?;
    data.extend_from_slice(&buffer[..read]);
    Ok(read)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn handles_attach_errors_without_mistaking_class_names_for_errors() {
        let denial = Failure::reply("42:\n", "com.sun.tools.attach.AttachNotSupportedException: The VM does not support the attach mechanism", false).unwrap();
        assert_eq!(denial.code, "attach_disabled");
        let rejected = Failure::reply(
            "42:\njava.lang.IllegalArgumentException: Unknown argument",
            "",
            true,
        )
        .unwrap();
        assert_eq!(rejected.code, "command_rejected");
        assert!(Failure::reply("42:\nKlassAddr Size State Flags ClassName\n0x42 64 fully_initialized java.lang.IllegalArgumentException\n", "", true).is_none());
    }

    #[test]
    fn enforces_deadline_cancellation_and_pipe_output_limit() {
        let cancel = AtomicBool::new(false);
        assert_eq!(budget(Instant::now(), &cancel).unwrap_err().code, "timeout");
        cancel.store(true, Ordering::Relaxed);
        assert_eq!(
            budget(Instant::now(), &cancel).unwrap_err().code,
            "cancelled"
        );

        let (mut stdout, mut writer) = std::io::pipe().unwrap();
        writer.write_all(b"class_inventory").unwrap();
        drop(writer);
        let mut bytes = Vec::new();
        assert_eq!(
            read_available(&mut stdout, &mut bytes, 8).unwrap_err().code,
            "output_limit"
        );
        assert!(bytes.is_empty());
    }
}
