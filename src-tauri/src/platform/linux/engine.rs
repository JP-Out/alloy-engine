//! REF-097: o AppImage leva o próprio WebKitGTK, para abrir em qualquer
//! distribuição, mas ele envelhece e se mistura ao driver de vídeo do sistema.
//! Com um WebKitGTK do sistema igual ou mais novo, o mesmo executável recomeça
//! com as bibliotecas do sistema, sem as variáveis do pacote. Sem ele, ou se
//! alguma biblioteca faltar, nada muda.

use std::{
    ffi::{OsStr, OsString},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// Pergunta feita ao próprio executável, já com as bibliotecas do sistema.
const CHECK: &str = "--conferir-motor";
/// `pacote` mantém o motor do pacote, para comparar ou contornar um defeito.
const CHOICE: &str = "ALLOY_MOTOR";
const RESTARTED: &str = "ALLOY_MOTOR_SISTEMA";
const LIBRARY: &str = "libwebkit2gtk-4.1.so.0";
/// A pasta de 64 bits vem antes: no Fedora, `/usr/lib` tem as de 32.
const PLACES: [&str; 3] = ["/usr/lib64", "/usr/lib/x86_64-linux-gnu", "/usr/lib"];
const CHECK_LIMIT: Duration = Duration::from_secs(3);

/// O que o AppRun e o gancho do GTK definem só para as bibliotecas do pacote.
pub(crate) const PACKAGE_VARIABLES: [&str; 10] = [
    "APPDIR",
    "GDK_PIXBUF_MODULE_FILE",
    "GIO_MODULE_DIR",
    "GI_TYPELIB_PATH",
    "GSETTINGS_SCHEMA_DIR",
    "GTK_DATA_PREFIX",
    "GTK_EXE_PREFIX",
    "GTK_IM_MODULE_FILE",
    "GTK_PATH",
    "GTK_THEME",
];
/// Definidas pelo AppRun mesmo quando não existiam antes.
const RUNNER_VARIABLES: [&str; 2] = ["PYTHONHOME", "PYTHONDONTWRITEBYTECODE"];
/// Listas em que o AppRun põe pastas do pacote na frente das que já existiam.
const LISTS: [&str; 8] = [
    "PATH",
    "XDG_DATA_DIRS",
    "PYTHONPATH",
    "PERLLIB",
    "QT_PLUGIN_PATH",
    "GST_PLUGIN_SYSTEM_PATH",
    "GST_PLUGIN_SYSTEM_PATH_1_0",
    "LD_LIBRARY_PATH",
];

type Version = [u32; 3];

#[link(name = "webkit2gtk-4.1")]
unsafe extern "C" {
    fn webkit_get_major_version() -> u32;
    fn webkit_get_minor_version() -> u32;
    fn webkit_get_micro_version() -> u32;
}

fn loaded() -> Version {
    // SAFETY: funções sem argumentos que devolvem constantes da biblioteca.
    unsafe {
        [
            webkit_get_major_version(),
            webkit_get_minor_version(),
            webkit_get_micro_version(),
        ]
    }
}

fn parse(text: &str) -> Option<Version> {
    let mut parts = text.split('.').map(|part| part.parse().ok());
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

/// Uma lista de pastas sem as do pacote; `None` se não sobrar nenhuma.
fn without_package(list: &OsStr, package: &Path) -> Option<OsString> {
    let kept: Vec<PathBuf> = std::env::split_paths(list)
        .filter(|entry| !entry.as_os_str().is_empty() && !entry.starts_with(package))
        .collect();
    (!kept.is_empty())
        .then(|| std::env::join_paths(kept).ok())
        .flatten()
}

/// O executável com o ambiente de antes do pacote e as bibliotecas de `place`.
fn with_system(executable: &Path, package: &Path, place: &str) -> Command {
    let mut command = Command::new(executable);
    for name in PACKAGE_VARIABLES.iter().chain(&RUNNER_VARIABLES) {
        command.env_remove(name);
    }
    for name in LISTS {
        match std::env::var_os(name).and_then(|list| without_package(&list, package)) {
            Some(list) => command.env(name, list),
            None => command.env_remove(name),
        };
    }
    command.env("LD_LIBRARY_PATH", place);
    command
}

/// O motor do sistema carrega inteiro e não é mais velho que o do pacote.
fn usable(mut command: Command, bundled: Version) -> bool {
    let Ok(mut child) = command
        .arg(CHECK)
        .arg(bundled.map(|part| part.to_string()).join("."))
        .env("LD_BIND_NOW", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = Instant::now() + CHECK_LIMIT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Primeira coisa do `main`, antes de o GTK abrir e de existir outra thread.
/// Só volta quando este processo é o que deve seguir.
pub(crate) fn prefer_system() {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().as_deref() == Some(OsStr::new(CHECK)) {
        let bundled = arguments.next().and_then(|text| parse(text.to_str()?));
        std::process::exit(i32::from(bundled.is_none_or(|bundled| loaded() < bundled)));
    }
    if std::env::var_os(RESTARTED).is_some() {
        // O carregador já leu a lista; os programas que o Alloy abrir não
        // devem herdá-la.
        // SAFETY: ainda não há outra thread neste processo.
        unsafe {
            std::env::remove_var(RESTARTED);
            std::env::remove_var("LD_LIBRARY_PATH");
        }
        return;
    }
    if std::env::var_os(CHOICE).is_some_and(|choice| choice == "pacote") {
        return;
    }
    let (Some(package), Ok(executable)) = (
        std::env::var_os("APPDIR").and_then(|path| Path::new(&path).canonicalize().ok()),
        std::env::current_exe(),
    ) else {
        return;
    };
    // Um APPDIR herdado de outro AppImage não é o deste executável.
    if !executable.starts_with(&package) {
        return;
    }
    let Some(place) = PLACES
        .into_iter()
        .find(|place| Path::new(place).join(LIBRARY).exists())
    else {
        return;
    };
    if usable(with_system(&executable, &package, place), loaded()) {
        // `exec` mantém o PID, que o lançador vigia durante uma atualização.
        let failure = with_system(&executable, &package, place)
            .args(std::env::args_os().skip(1))
            .env(RESTARTED, "1")
            .exec();
        eprintln!("Motor do sistema não iniciado, segue o do pacote: {failure}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(parse("2.52.6"), Some([2, 52, 6]));
        assert!(parse("2.54.0") > parse("2.52.6"));
        assert!(parse("2.52.10") > parse("2.52.6"));
        for wrong in ["", "2.52", "2.52.6.1", "2.x.6"] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn only_the_folders_of_the_package_leave_a_list() {
        let package = Path::new("/casa/versions/0.6.1");
        let clean = |list: &str| without_package(OsStr::new(list), package);
        assert_eq!(
            clean("/casa/versions/0.6.1/usr/bin/:/usr/bin::/casa/versions/0.6.10/x"),
            Some("/usr/bin:/casa/versions/0.6.10/x".into())
        );
        assert_eq!(clean("/casa/versions/0.6.1/usr/share/:"), None);
    }

    #[test]
    fn an_engine_that_does_not_load_is_refused() {
        assert!(usable(Command::new("/bin/true"), [2, 52, 6]));
        assert!(!usable(Command::new("/bin/false"), [2, 52, 6]));
        assert!(!usable(Command::new("/nao/existe"), [2, 52, 6]));
    }
}
