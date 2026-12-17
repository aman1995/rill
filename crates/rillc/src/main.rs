use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::{SystemTime, UNIX_EPOCH},
};

const USAGE: &str = "Rill compiler\n\nUsage:\n  rillc check <file>\n  rillc emit-c <file>\n  rillc build <file> [-o <output>]\n  rillc run <file>\n";

fn main() -> ExitCode {
    match execute() {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn execute() -> Result<u8, String> {
    let mut args = env::args_os().skip(1);
    let command = match args.next() {
        Some(arg) if arg == "--help" || arg == "-h" => {
            print!("{USAGE}");
            return Ok(0);
        }
        Some(arg) if arg == "--version" || arg == "-V" => {
            println!("rillc {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
        Some(arg) => arg,
        None => return Err(USAGE.into()),
    };
    if !["check", "emit-c", "build", "run"]
        .iter()
        .any(|c| command == *c)
    {
        return Err(format!(
            "unknown command `{}`\n\n{USAGE}",
            command.to_string_lossy()
        ));
    }
    let source_path = PathBuf::from(
        args.next()
            .ok_or_else(|| format!("missing input file\n\n{USAGE}"))?,
    );
    let mut output = None;
    if let Some(arg) = args.next() {
        if command != "build" || arg != "-o" {
            return Err(format!(
                "unexpected argument `{}`\n\n{USAGE}",
                arg.to_string_lossy()
            ));
        }
        output = Some(PathBuf::from(args.next().ok_or("missing path after `-o`")?));
    }
    if let Some(arg) = args.next() {
        return Err(format!("unexpected argument `{}`", arg.to_string_lossy()));
    }
    let source = fs::read_to_string(&source_path)
        .map_err(|e| format!("could not read {}: {e}", source_path.display()))?;
    let program =
        rill::analyze(&source).map_err(|d| d.render(&source_path.to_string_lossy(), &source))?;
    if command == "check" {
        println!("checked {}", source_path.display());
        return Ok(0);
    }
    let c = rill::codegen::generate(&program);
    if command == "emit-c" {
        print!("{c}");
        return Ok(0);
    }
    if command == "build" {
        let output = output.unwrap_or_else(|| {
            PathBuf::from(
                source_path
                    .file_stem()
                    .unwrap_or_else(|| std::ffi::OsStr::new("rill-program")),
            )
        });
        if same_file(&source_path, &output) {
            return Err("output path must differ from the input file".into());
        }
        rill::native::NativeCompiler::from_env()
            .compile(&c, &output)
            .map_err(|error| error.to_string())?;
        println!("built {}", output.display());
        return Ok(0);
    }
    let temporary = TemporaryDirectory::new()?;
    let executable = temporary.0.join("program");
    rill::native::NativeCompiler::from_env()
        .compile(&c, &executable)
        .map_err(|error| error.to_string())?;
    let status = Command::new(&executable)
        .status()
        .map_err(|e| format!("could not run program: {e}"))?;
    Ok(status
        .code()
        .and_then(|c| u8::try_from(c).ok())
        .unwrap_or(1))
}

fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(a), Ok(b)) = (fs::metadata(a), fs::metadata(b)) {
            if a.dev() == b.dev() && a.ino() == b.ino() {
                return true;
            }
        }
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

struct TemporaryDirectory(PathBuf);
impl TemporaryDirectory {
    fn new() -> Result<Self, String> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        for attempt in 0..100 {
            let path =
                env::temp_dir().join(format!("rill-{}-{timestamp}-{attempt}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("could not create temporary directory: {e}")),
            }
        }
        Err("could not find an available temporary directory".into())
    }
}
impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
