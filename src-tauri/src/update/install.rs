//! Pasta da instalação que se atualiza sozinha (REF-089).
//!
//! ```text
//! ~/.local/share/alloy-engine/
//!   alloy-engine        lançador (packaging/appimage/alloy-engine.sh)
//!   versions/<versão>/  AppImage extraído, sem depender do FUSE
//!   current, previous   versão em uso e a anterior
//!   trial               versão nova que ainda não provou que abre
//!   failed              versão que não abriu
//!   rollback.sqlite3    preferências de antes da troca
//!   ready.json          versão baixada, com as novidades
//!   updates.json        escolha da pessoa e última conferência
//! ```
//!
//! O lançador lê os arquivos de uma linha. Quem os muda é este módulo, sempre
//! por troca atômica.

use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    time::Duration,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub const LAUNCHER: &str = "alloy-engine";
/// Partes do Alloy dentro do AppImage que não são o próprio programa.
pub const PARTS: &str = "usr/lib/alloy-engine";
/// Identidade das permissões instaladas pelo root.
pub const SYSTEM_PERMISSIONS: &str = "/var/lib/alloy-engine/permissions.id";
/// Espera pelo pacote recém-gravado: até 2 s.
const BUSY_RETRIES: u32 = 40;
const BUSY_PAUSE: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    pub version: String,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub notes_en: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choices {
    pub automatic: bool,
    pub checked_at: Option<u64>,
    /// Versão que não abriu e que a pessoa dispensou.
    pub skipped: Option<String>,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            automatic: true,
            checked_at: None,
            skipped: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Installation {
    root: PathBuf,
}

/// Só números e pontos: a versão vira nome de pasta e linha lida pelo lançador.
pub fn valid_version(version: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            (1..=5).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn order(version: &str) -> Option<[u32; 3]> {
    valid_version(version).then(|| {
        let mut parts = version.split('.').map(|part| part.parse().unwrap_or(0));
        [(); 3].map(|()| parts.next().unwrap_or(0))
    })
}

pub fn newer(candidate: &str, than: &str) -> bool {
    matches!((order(candidate), order(than)), (Some(a), Some(b)) if a > b)
}

impl Installation {
    /// A instalação dona deste executável, em
    /// `<raiz>/versions/<versão>/usr/bin/alloy-engine`.
    pub fn of(executable: &Path) -> Option<Self> {
        let version = executable.ancestors().nth(3)?;
        let versions = version.parent()?;
        let root = versions.parent()?;
        (versions.file_name()? == "versions"
            && valid_version(version.file_name()?.to_str()?)
            && root.join(LAUNCHER).is_file())
        .then(|| Self {
            root: root.to_owned(),
        })
    }

    pub fn launcher(&self) -> PathBuf {
        self.root.join(LAUNCHER)
    }

    pub fn rollback(&self) -> PathBuf {
        self.root.join("rollback.sqlite3")
    }

    fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn version_directory(&self, version: &str) -> PathBuf {
        self.versions().join(version)
    }

    fn line(&self, name: &str) -> Option<String> {
        let text = fs::read_to_string(self.root.join(name)).ok()?;
        let line = text.trim();
        valid_version(line).then(|| line.to_owned())
    }

    fn write(&self, name: &str, content: &[u8]) -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(&self.root)?;
        file.write_all(content)?;
        file.as_file().sync_all()?;
        file.persist(self.root.join(name))?;
        Ok(())
    }

    fn write_line(&self, name: &str, version: &str) -> io::Result<()> {
        self.write(name, format!("{version}\n").as_bytes())
    }

    fn remove(&self, name: &str) -> io::Result<()> {
        match fs::remove_file(self.root.join(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn json<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        serde_json::from_slice(&fs::read(self.root.join(name)).ok()?).ok()
    }

    pub fn choices(&self) -> Choices {
        self.json("updates.json").unwrap_or_default()
    }

    pub fn save_choices(&self, choices: &Choices) -> io::Result<()> {
        self.write("updates.json", &serde_json::to_vec(choices)?)
    }

    /// A versão baixada, enquanto for mais nova que a em execução.
    pub fn ready(&self, running: &str) -> Option<Ready> {
        self.json::<Ready>("ready.json").filter(|ready| {
            newer(&ready.version, running)
                && self
                    .version_directory(&ready.version)
                    .join("AppRun")
                    .is_file()
        })
    }

    pub fn failed(&self) -> Option<String> {
        self.line("failed")
    }

    pub fn forget_failure(&self) -> io::Result<()> {
        self.remove("failed")
    }

    /// Extrai o AppImage já conferido e só então o anuncia como pronto. A
    /// versão declarada dentro dele tem de ser a anunciada: um pacote antigo,
    /// com assinatura válida, não passa por novo.
    pub fn stage(&self, image: &[u8], ready: &Ready) -> io::Result<()> {
        if !valid_version(&ready.version) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        fs::create_dir_all(self.versions())?;
        let work = tempfile::Builder::new()
            .prefix(".nova-")
            .tempdir_in(self.versions())?;
        let package = work.path().join("alloy.AppImage");
        {
            let mut file = fs::File::create(&package)?;
            file.write_all(image)?;
            file.set_permissions(fs::Permissions::from_mode(0o700))?;
            file.sync_all()?;
        }
        let done = extract(&package, work.path())?;
        let extracted = work.path().join("squashfs-root");
        let declared = fs::read_to_string(extracted.join(PARTS).join("version"))?;
        if !done.success()
            || declared.trim() != ready.version
            || !extracted.join("AppRun").is_file()
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let destination = self.version_directory(&ready.version);
        if destination.exists() {
            fs::remove_dir_all(&destination)?;
        }
        fs::rename(&extracted, &destination)?;
        self.write("ready.json", &serde_json::to_vec(ready)?)
    }

    pub fn permissions_script(&self, version: &str) -> PathBuf {
        self.version_directory(version)
            .join(PARTS)
            .join("permissoes.sh")
    }

    /// A versão pede permissões diferentes das instaladas pelo root.
    pub fn needs_password(&self, version: &str, system: &Path) -> bool {
        let wanted = fs::read_to_string(
            self.version_directory(version)
                .join(PARTS)
                .join("permissions.id"),
        )
        .unwrap_or_default();
        let installed = fs::read_to_string(system).unwrap_or_default();
        wanted.trim().is_empty() || wanted.trim() != installed.trim()
    }

    /// Aponta para a versão nova. `trial` vem primeiro: se algo cortar aqui no
    /// meio, o lançador ainda trata a versão nova como não provada.
    pub fn switch(&self, from: &str, to: &str) -> io::Result<()> {
        self.remove("failed")?;
        // Um registro de outra prova faria o lançador voltar sem abrir a nova.
        self.remove("trial.started")?;
        self.write_line("previous", from)?;
        self.write_line("trial", to)?;
        self.write_line("current", to)
    }

    /// Desfaz [`Self::switch`] quando o lançador não pôde ser chamado.
    pub fn undo_switch(&self, from: &str) -> io::Result<()> {
        self.write_line("current", from)?;
        self.remove("trial")?;
        self.remove("trial.started")
    }

    /// A versão em execução abriu a janela: encerra a prova antes de tudo, ou
    /// o lançador fecharia um Alloy em uso, e apaga as versões que não são
    /// esta nem a anterior.
    pub fn confirm(&self, running: &str) -> io::Result<()> {
        if self.line("current").as_deref() != Some(running) {
            return Ok(());
        }
        if self.line("trial").as_deref() == Some(running) {
            self.remove("trial")?;
            for file in ["trial.started", "ready.json", "rollback.sqlite3"] {
                let _ = self.remove(file);
            }
            let kept = [Some(running.to_owned()), self.line("previous")];
            for entry in fs::read_dir(self.versions())?.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if valid_version(&name) && !kept.contains(&Some(name)) {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
        self.renew_launcher(running)
    }

    /// O lançador é o da versão em uso. Fora da prova, para que uma falha aqui
    /// se repita na próxima abertura.
    fn renew_launcher(&self, running: &str) -> io::Result<()> {
        let script = fs::read(
            self.version_directory(running)
                .join(PARTS)
                .join("alloy-engine.sh"),
        )?;
        if fs::read(self.launcher()).ok().as_deref() == Some(&script) {
            return Ok(());
        }
        let mut file = tempfile::NamedTempFile::new_in(&self.root)?;
        file.write_all(&script)?;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o755))?;
        file.as_file().sync_all()?;
        file.persist(self.launcher())?;
        Ok(())
    }
}

/// Um processo aberto por outra parte do Alloy enquanto o pacote era gravado
/// herda o arquivo por um instante, e o Linux recusa executá-lo até lá.
fn extract(package: &Path, directory: &Path) -> io::Result<ExitStatus> {
    let mut attempts = 0;
    loop {
        let result = Command::new(package)
            .arg("--appimage-extract")
            .current_dir(directory)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match result {
            Err(error)
                if error.kind() == io::ErrorKind::ExecutableFileBusy && attempts < BUSY_RETRIES =>
            {
                attempts += 1;
                std::thread::sleep(BUSY_PAUSE);
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installation() -> (tempfile::TempDir, Installation) {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().to_owned();
        fs::write(root.join(LAUNCHER), "#!/bin/sh\n").unwrap();
        for version in ["0.4.0", "0.5.0"] {
            let bin = root.join("versions").join(version).join("usr/bin");
            fs::create_dir_all(&bin).unwrap();
            fs::write(root.join("versions").join(version).join("AppRun"), "").unwrap();
        }
        let installation = Installation::of(&root.join("versions/0.5.0/usr/bin/alloy-engine"));
        (directory, installation.unwrap())
    }

    /// Um "AppImage" de teste: o script responde a `--appimage-extract`.
    fn image(version: &str) -> Vec<u8> {
        format!(
            "#!/bin/sh\nset -e\nmkdir -p squashfs-root/{PARTS}\n\
             echo {version} >squashfs-root/{PARTS}/version\n\
             echo abc >squashfs-root/{PARTS}/permissions.id\n\
             echo novo >squashfs-root/{PARTS}/alloy-engine.sh\n\
             : >squashfs-root/AppRun\n"
        )
        .into_bytes()
    }

    fn ready(version: &str) -> Ready {
        Ready {
            version: version.into(),
            notes: vec!["Novidade".into()],
            notes_en: vec![],
        }
    }

    #[test]
    fn only_the_managed_layout_updates_itself() {
        let (directory, _) = installation();
        for path in [
            "/usr/bin/alloy-engine".into(),
            "/repo/target/release/alloy-engine".into(),
            directory.path().join("versions/nova/usr/bin/alloy-engine"),
            directory.path().join("outra/0.5.0/usr/bin/alloy-engine"),
        ] {
            assert!(Installation::of(&path).is_none(), "{}", path.display());
        }
        fs::remove_file(directory.path().join(LAUNCHER)).unwrap();
        let path = directory.path().join("versions/0.5.0/usr/bin/alloy-engine");
        assert!(Installation::of(&path).is_none());
    }

    #[test]
    fn versions_compare_by_number_and_never_escape_the_folder() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(!newer("0.5.0", "0.5.0"));
        for bad in [
            "",
            "..",
            "0.6",
            "0.6.0-rc1",
            "0.6.0/..",
            "../0.6.0",
            "1.2.3.4",
        ] {
            assert!(!valid_version(bad), "{bad}");
            assert!(!newer(bad, "0.5.0"), "{bad}");
        }
    }

    #[test]
    fn a_package_is_ready_only_after_its_own_version_matches() {
        let (_directory, installation) = installation();
        assert!(
            installation
                .stage(&image("0.4.9"), &ready("0.6.0"))
                .is_err()
        );
        assert_eq!(installation.ready("0.5.0"), None);
        assert!(!installation.version_directory("0.6.0").exists());

        installation
            .stage(&image("0.6.0"), &ready("0.6.0"))
            .unwrap();
        assert_eq!(installation.ready("0.5.0"), Some(ready("0.6.0")));
        assert_eq!(installation.ready("0.6.0"), None);
        let leftovers = fs::read_dir(installation.versions())
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with('.'))
            .count();
        assert_eq!(leftovers, 0);
    }

    #[test]
    fn a_package_still_held_for_writing_is_tried_again() {
        let directory = tempfile::tempdir().unwrap();
        let package = directory.path().join("alloy.AppImage");
        let mut file = fs::File::create(&package).unwrap();
        file.write_all(&image("0.6.0")).unwrap();
        file.set_permissions(fs::Permissions::from_mode(0o700))
            .unwrap();
        // Presa o tempo todo: desiste, em vez de esperar para sempre.
        let error = extract(&package, directory.path()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ExecutableFileBusy);
        let holder = std::thread::spawn(move || {
            std::thread::sleep(BUSY_PAUSE * 3);
            drop(file);
        });
        assert!(extract(&package, directory.path()).unwrap().success());
        assert!(directory.path().join("squashfs-root/AppRun").is_file());
        holder.join().unwrap();
    }

    #[test]
    fn the_password_depends_only_on_the_permissions() {
        let (directory, installation) = installation();
        installation
            .stage(&image("0.6.0"), &ready("0.6.0"))
            .unwrap();
        let system = directory.path().join("permissions.id");
        assert!(installation.needs_password("0.6.0", &system));
        fs::write(&system, "outra\n").unwrap();
        assert!(installation.needs_password("0.6.0", &system));
        fs::write(&system, "abc\n").unwrap();
        assert!(!installation.needs_password("0.6.0", &system));
        // Sem identidade no pacote, não se supõe que nada mudou.
        assert!(installation.needs_password("0.5.0", &system));
    }

    #[test]
    fn confirming_keeps_this_version_and_the_previous_one() {
        let (_directory, installation) = installation();
        installation
            .stage(&image("0.6.0"), &ready("0.6.0"))
            .unwrap();
        installation.switch("0.5.0", "0.6.0").unwrap();
        fs::write(installation.rollback(), "banco").unwrap();
        // Outra versão em execução não encerra a prova.
        installation.confirm("0.5.0").unwrap();
        assert_eq!(installation.line("trial").as_deref(), Some("0.6.0"));

        installation.confirm("0.6.0").unwrap();
        assert_eq!(installation.line("trial"), None);
        assert_eq!(installation.line("current").as_deref(), Some("0.6.0"));
        assert!(!installation.rollback().exists());
        assert!(installation.version_directory("0.5.0").exists());
        assert!(!installation.version_directory("0.4.0").exists());
        assert_eq!(
            fs::read_to_string(installation.launcher()).unwrap(),
            "novo\n"
        );
        let mode = fs::metadata(installation.launcher())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[test]
    fn a_new_trial_starts_without_the_record_of_another() {
        let (directory, installation) = installation();
        let record = directory.path().join("trial.started");
        fs::write(&record, "1 2 boot").unwrap();
        installation.switch("0.5.0", "0.6.0").unwrap();
        assert!(!record.exists());
        fs::write(&record, "1 2 boot").unwrap();
        installation.undo_switch("0.5.0").unwrap();
        assert!(!record.exists());
        assert_eq!(installation.line("trial"), None);
        assert_eq!(installation.line("current").as_deref(), Some("0.5.0"));
    }

    #[test]
    fn the_trial_ends_even_when_the_launcher_cannot_be_renewed() {
        let (directory, installation) = installation();
        installation
            .stage(&image("0.6.0"), &ready("0.6.0"))
            .unwrap();
        installation.switch("0.5.0", "0.6.0").unwrap();
        // Uma pasta no lugar do lançador recusa a troca do arquivo.
        let launcher = directory.path().join(LAUNCHER);
        fs::remove_file(&launcher).unwrap();
        fs::create_dir(&launcher).unwrap();
        assert!(installation.confirm("0.6.0").is_err());
        assert_eq!(installation.line("trial"), None);
        // Na abertura seguinte, sem prova, o lançador é renovado.
        fs::remove_dir(&launcher).unwrap();
        installation.confirm("0.6.0").unwrap();
        assert_eq!(fs::read_to_string(&launcher).unwrap(), "novo\n");
    }

    #[test]
    fn a_damaged_choice_file_falls_back_to_the_default() {
        let (directory, installation) = installation();
        assert!(installation.choices().automatic);
        let choices = Choices {
            automatic: false,
            checked_at: Some(7),
            skipped: Some("0.6.0".into()),
        };
        installation.save_choices(&choices).unwrap();
        assert_eq!(installation.choices(), choices);
        fs::write(directory.path().join("updates.json"), "{").unwrap();
        assert_eq!(installation.choices(), Choices::default());
    }
}
