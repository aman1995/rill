use std::{
    env,
    ffi::OsString,
    fmt, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub struct NativeCompiler {
    executable: OsString,
}

impl NativeCompiler {
    pub fn new(executable: impl Into<OsString>) -> Self {
        Self {
            executable: executable.into(),
        }
    }

    pub fn from_env() -> Self {
        Self::new(env::var_os("CC").unwrap_or_else(|| OsString::from("cc")))
    }

    pub fn compile(&self, source: &str, output: &Path) -> Result<(), NativeError> {
        let parent = output
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let temporary = TemporaryOutput::new(parent).map_err(NativeError::Prepare)?;
        let temporary_executable = temporary.0.join("program");
        let mut child = Command::new(&self.executable)
            .args(["-std=c11", "-x", "c", "-", "-o"])
            .arg(&temporary_executable)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|source| NativeError::Spawn {
                executable: self.executable.clone(),
                source,
            })?;
        let write = child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(source.as_bytes());
        let status = child.wait().map_err(NativeError::Wait)?;
        if !status.success() {
            return Err(NativeError::Failed(status));
        }
        write.map_err(NativeError::Write)?;
        fs::rename(&temporary_executable, output).map_err(NativeError::Publish)
    }
}

#[derive(Debug)]
pub enum NativeError {
    Spawn {
        executable: OsString,
        source: io::Error,
    },
    Write(io::Error),
    Wait(io::Error),
    Prepare(io::Error),
    Publish(io::Error),
    Failed(ExitStatus),
}

impl fmt::Display for NativeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn { executable, source } => write!(
                f,
                "could not start C compiler `{}`: {source}",
                executable.to_string_lossy()
            ),
            Self::Write(source) => write!(f, "could not send source to C compiler: {source}"),
            Self::Wait(source) => write!(f, "could not wait for C compiler: {source}"),
            Self::Prepare(source) => write!(f, "could not prepare output: {source}"),
            Self::Publish(source) => write!(f, "could not write output: {source}"),
            Self::Failed(status) => write!(f, "C compiler failed with {status}"),
        }
    }
}

impl std::error::Error for NativeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn { source, .. }
            | Self::Write(source)
            | Self::Wait(source)
            | Self::Prepare(source)
            | Self::Publish(source) => Some(source),
            Self::Failed(_) => None,
        }
    }
}

struct TemporaryOutput(PathBuf);
impl TemporaryOutput {
    fn new(parent: &Path) -> io::Result<Self> {
        for _ in 0..1000 {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(".rillc-{}-{id}", std::process::id()));
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no temporary output directory available",
        ))
    }
}

impl Drop for TemporaryOutput {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
