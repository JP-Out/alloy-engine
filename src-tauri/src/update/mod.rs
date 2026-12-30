//! Atualização pelo próprio aplicativo (REF-089).
//!
//! Só a Stable instalada pelo instalador do projeto se atualiza: o pacote de
//! uma distribuição e uma build local ficam em [`UpdatePhase::Unavailable`] e
//! não acessam a rede. O pacote baixado é conferido pela assinatura, extraído
//! ao lado da versão em uso e só vale depois de reiniciar. O lançador volta à
//! versão anterior se a nova não abrir.

mod install;

use std::{
    process::{Command, Stdio},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use alloy_core::{
    CommandError, ErrorCode,
    update::{UpdatePhase, UpdateStatus},
};
use gtk::{gio, prelude::*};
use tauri::{AppHandle, Manager, State, async_runtime::JoinHandle, ipc::Channel};
use tauri_plugin_updater::UpdaterExt;

use install::{Installation, Ready, SYSTEM_PERMISSIONS, newer, valid_version};

/// Chave pública de quem publica. Vazia, a atualização fica indisponível.
const PUBLIC_KEY: &str = match option_env!("ALLOY_UPDATE_PUBKEY") {
    Some(key) => key,
    None => include_str!("../../../packaging/appimage/update.pub"),
};
const ENDPOINT: &str = match option_env!("ALLOY_UPDATE_ENDPOINT") {
    Some(url) => url,
    None => "https://github.com/JP-Out/alloy-engine/releases/latest/download/latest.json",
};
const RELEASES: &str = "https://github.com/JP-Out/alloy-engine/releases/latest";

const FIRST_CHECK: Duration = Duration::from_secs(15);
const INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// Uma resposta que não chega não prende a conferência; o download tem o seu.
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const MAX_NOTES: usize = 3;
const MAX_NOTE: usize = 90;

struct Inner {
    status: UpdateStatus,
    watchers: Vec<Channel<UpdateStatus>>,
    task: Option<JoinHandle<()>>,
    /// Muda a cada operação: o fim de uma cancelada não altera o estado.
    turn: u64,
}

/// Estado gerenciado pelo Tauri.
#[derive(Clone)]
pub struct Updates {
    installation: Option<Arc<Installation>>,
    inner: Arc<Mutex<Inner>>,
}

/// A instalação deste executável, quando veio do instalador do projeto.
fn installation() -> Option<Installation> {
    static INSTALLATION: OnceLock<Option<Installation>> = OnceLock::new();
    INSTALLATION
        .get_or_init(|| {
            (crate::channel::current().channel == alloy_core::safety::ReleaseChannel::Stable)
                .then(|| Installation::of(&std::env::current_exe().ok()?))
                .flatten()
        })
        .clone()
}

pub fn managed() -> bool {
    installation().is_some()
}

/// O que a sessão deve chamar para abrir o Alloy desta instalação.
pub fn launcher() -> Option<std::path::PathBuf> {
    installation().map(|installation| installation.launcher())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Novidades curtas, uma por linha, sem controle nem excesso.
fn notes(value: Option<&serde_json::Value>) -> Vec<String> {
    value
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .lines()
        .map(|line| line.trim_start_matches(['-', '•', '*', ' ']).trim())
        .filter(|line| !line.is_empty() && !line.chars().any(char::is_control))
        .take(MAX_NOTES)
        .map(|line| line.chars().take(MAX_NOTE).collect())
        .collect()
}

impl Updates {
    pub fn new(version: &str) -> Self {
        let installation = installation().filter(|_| !PUBLIC_KEY.trim().is_empty());
        Self::with(installation, version)
    }

    fn with(installation: Option<Installation>, version: &str) -> Self {
        let mut status = UpdateStatus {
            current: version.to_owned(),
            ..Default::default()
        };
        if let Some(installation) = &installation {
            let choices = installation.choices();
            status.phase = UpdatePhase::Current;
            status.automatic = choices.automatic;
            status.checked_at = choices.checked_at;
            let ready = installation.ready(version);
            if let Some(failed) = installation.failed() {
                status.phase = UpdatePhase::Reverted;
                status.version = Some(failed);
            } else if let Some(ready) = ready
                && choices.skipped.as_ref() != Some(&ready.version)
            {
                announce(&mut status, installation, ready);
            }
        }
        Self {
            installation: installation.map(Arc::new),
            inner: Arc::new(Mutex::new(Inner {
                status,
                watchers: Vec::new(),
                task: None,
                turn: 0,
            })),
        }
    }

    fn change(&self, turn: Option<u64>, edit: impl FnOnce(&mut UpdateStatus)) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if turn.is_some_and(|turn| turn != inner.turn) {
            return;
        }
        let before = inner.status.clone();
        edit(&mut inner.status);
        if inner.status != before {
            let status = inner.status.clone();
            inner
                .watchers
                .retain(|watcher| watcher.send(status.clone()).is_ok());
        }
    }

    fn status(&self) -> UpdateStatus {
        self.inner
            .lock()
            .map(|inner| inner.status.clone())
            .unwrap_or_default()
    }

    /// Confere sozinho, com a escolha ligada, enquanto o Alloy estiver aberto.
    pub fn start(&self, app: &AppHandle) {
        if self.installation.is_none() {
            return;
        }
        let (updates, app) = (self.clone(), app.clone());
        tauri::async_runtime::spawn(async move {
            let mut wait = FIRST_CHECK;
            loop {
                pause(wait).await;
                wait = INTERVAL;
                let status = updates.status();
                if status.automatic
                    && matches!(status.phase, UpdatePhase::Current | UpdatePhase::Failed)
                {
                    updates.search(&app, false);
                }
            }
        });
    }

    /// Procura e baixa. Uma operação por vez.
    fn search(&self, app: &AppHandle, asked: bool) {
        let Some(installation) = self.installation.clone() else {
            return;
        };
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if matches!(
            inner.status.phase,
            UpdatePhase::Checking | UpdatePhase::Downloading | UpdatePhase::Applying
        ) {
            return;
        }
        inner.turn += 1;
        let turn = inner.turn;
        // Uma busca automática não mexe na tela: só o resultado aparece.
        let previous = inner.status.clone();
        let (updates, app) = (self.clone(), app.clone());
        inner.task = Some(tauri::async_runtime::spawn(async move {
            if asked {
                updates.change(Some(turn), |status| {
                    status.phase = UpdatePhase::Checking;
                    status.version = None;
                });
            }
            let result = updates.fetch(&app, &installation, turn, asked).await;
            updates.change(Some(turn), |status| {
                status.progress = None;
                match result {
                    Ok(Some(ready)) => announce(status, &installation, ready),
                    Ok(None) => {
                        status.phase = UpdatePhase::Current;
                        status.version = None;
                    }
                    // Com `version`, a busca respondeu e o pacote é que falhou.
                    Err(_) if asked => status.phase = UpdatePhase::Failed,
                    Err(_) => {
                        status.phase = previous.phase;
                        status.version = previous.version;
                    }
                }
            });
        }));
    }

    async fn fetch(
        &self,
        app: &AppHandle,
        installation: &Arc<Installation>,
        turn: u64,
        asked: bool,
    ) -> Result<Option<Ready>, CommandError> {
        let failed = |_| CommandError::from(ErrorCode::PlatformUnavailable);
        let updater = app
            .updater_builder()
            .pubkey(PUBLIC_KEY.trim())
            .timeout(CHECK_TIMEOUT)
            .endpoints(vec![
                ENDPOINT
                    .parse()
                    .map_err(|_| ErrorCode::PlatformUnavailable)?,
            ])
            .and_then(|builder| builder.build())
            .map_err(failed)?;
        let found = updater.check().await.map_err(failed)?;

        let mut choices = installation.choices();
        choices.checked_at = Some(now());
        if asked {
            choices.skipped = None;
        }
        let _ = installation.save_choices(&choices);
        self.change(Some(turn), |status| status.checked_at = choices.checked_at);

        let running = app.package_info().version.to_string();
        let Some(mut update) = found
            .filter(|update| valid_version(&update.version) && newer(&update.version, &running))
        else {
            return Ok(None);
        };
        if choices.skipped.as_ref() == Some(&update.version) {
            return Ok(None);
        }
        if let Some(ready) = installation
            .ready(&running)
            .filter(|ready| ready.version == update.version)
        {
            return Ok(Some(ready));
        }
        let ready = Ready {
            version: update.version.clone(),
            notes: notes(update.raw_json.get("notes")),
            notes_en: notes(update.raw_json.get("notes_en")),
        };
        self.change(Some(turn), |status| {
            status.phase = UpdatePhase::Downloading;
            status.version = Some(ready.version.clone());
        });
        update.timeout = Some(DOWNLOAD_TIMEOUT);
        let mut received = 0u64;
        // `download` confere a assinatura antes de devolver os bytes.
        let image = update
            .download(
                |chunk, total| {
                    received += chunk as u64;
                    let progress = total
                        .filter(|total| *total > 0)
                        .map(|total| (received * 100 / total).min(100) as u8);
                    self.change(Some(turn), |status| status.progress = progress);
                },
                || {},
            )
            .await
            .map_err(failed)?;
        let (target, staged) = (installation.clone(), ready.clone());
        tauri::async_runtime::spawn_blocking(move || target.stage(&image, &staged))
            .await
            .map_err(|_| ErrorCode::FileFailure)?
            .map_err(|_| ErrorCode::FileFailure)?;
        Ok(Some(ready))
    }

    fn cancel(&self) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if !matches!(
            inner.status.phase,
            UpdatePhase::Checking | UpdatePhase::Downloading
        ) {
            return;
        }
        inner.turn += 1;
        if let Some(task) = inner.task.take() {
            task.abort();
        }
        drop(inner);
        self.change(None, |status| {
            status.phase = UpdatePhase::Current;
            status.version = None;
            status.progress = None;
        });
    }

    /// Troca de versão. Nada muda antes de a senha, quando pedida, ser aceita.
    fn apply(&self, app: &AppHandle) -> Result<(), CommandError> {
        let refused = ErrorCode::PlatformUnavailable;
        let installation = self.installation.as_ref().ok_or(refused)?;
        let running = app.package_info().version.to_string();
        let ready = installation.ready(&running).ok_or(refused)?;
        let system = std::path::Path::new(SYSTEM_PERMISSIONS);
        if installation.needs_password(&ready.version, system) {
            let granted = Command::new("pkexec")
                .arg("/bin/sh")
                .arg(installation.permissions_script(&ready.version))
                .stdin(Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            if !granted || installation.needs_password(&ready.version, system) {
                return Err(refused.into());
            }
        }
        app.state::<crate::commands::Preferences>()
            .access(|store| store.copy_to(&installation.rollback()))
            .ok_or(ErrorCode::BackupFailure)?;
        let file = |_| CommandError::from(ErrorCode::FileFailure);
        installation
            .switch(&running, &ready.version)
            .map_err(file)?;
        // O lançador espera este processo terminar: o nome da instância única
        // e os aparelhos precisam estar livres.
        let launched = Command::new(installation.launcher())
            .env("ALLOY_WAIT_PID", std::process::id().to_string())
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if launched.is_err() {
            let _ = installation.undo_switch(&running);
            return Err(ErrorCode::FileFailure.into());
        }
        Ok(())
    }
}

fn announce(status: &mut UpdateStatus, installation: &Installation, ready: Ready) {
    status.phase = UpdatePhase::Ready;
    status.needs_password =
        installation.needs_password(&ready.version, std::path::Path::new(SYSTEM_PERMISSIONS));
    status.version = Some(ready.version);
    status.notes_en = if ready.notes_en.is_empty() {
        ready.notes.clone()
    } else {
        ready.notes_en
    };
    status.notes = ready.notes;
}

async fn pause(duration: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(duration)).await;
}

/// Estado atual e as mudanças. A primeira chamada vem da página já montada:
/// é a prova de que esta versão abre.
#[tauri::command]
pub async fn watch_updates(
    updates: State<'_, Updates>,
    changes: Channel<UpdateStatus>,
) -> Result<(), CommandError> {
    let mut inner = updates
        .inner
        .lock()
        .map_err(|_| ErrorCode::PlatformUnavailable)?;
    if let Some(installation) = &updates.installation {
        let _ = installation.confirm(&inner.status.current);
    }
    // Pelo mesmo canal das mudanças, para nenhuma chegar fora de ordem.
    if changes.send(inner.status.clone()).is_ok() {
        inner.watchers.push(changes);
    }
    Ok(())
}

#[tauri::command]
pub fn unwatch_updates(updates: State<'_, Updates>, id: u32) {
    if let Ok(mut inner) = updates.inner.lock() {
        inner.watchers.retain(|watcher| watcher.id() != id);
    }
}

#[tauri::command]
pub fn search_updates(app: AppHandle, updates: State<'_, Updates>) {
    updates.search(&app, true);
}

#[tauri::command]
pub fn cancel_update(updates: State<'_, Updates>) {
    updates.cancel();
}

#[tauri::command]
pub async fn set_automatic_updates(
    updates: State<'_, Updates>,
    automatic: bool,
) -> Result<(), CommandError> {
    let installation = updates
        .installation
        .as_ref()
        .ok_or(ErrorCode::PlatformUnavailable)?;
    let mut choices = installation.choices();
    choices.automatic = automatic;
    installation
        .save_choices(&choices)
        .map_err(|_| ErrorCode::FileFailure)?;
    updates.change(None, |status| status.automatic = automatic);
    Ok(())
}

/// Fecha o aviso da versão que não abriu; ela só volta por **Buscar agora**.
#[tauri::command]
pub async fn dismiss_failed_update(updates: State<'_, Updates>) -> Result<(), CommandError> {
    let Some(installation) = &updates.installation else {
        return Ok(());
    };
    let mut choices = installation.choices();
    choices.skipped = installation.failed();
    let saved = installation
        .save_choices(&choices)
        .and_then(|()| installation.forget_failure());
    updates.change(None, |status| {
        if status.phase == UpdatePhase::Reverted {
            status.phase = UpdatePhase::Current;
            status.version = None;
        }
    });
    saved.map_err(|_| ErrorCode::FileFailure.into())
}

#[tauri::command]
pub async fn apply_update(app: AppHandle, updates: State<'_, Updates>) -> Result<(), CommandError> {
    let previous = {
        let mut inner = updates
            .inner
            .lock()
            .map_err(|_| ErrorCode::PlatformUnavailable)?;
        if !matches!(
            inner.status.phase,
            UpdatePhase::Ready | UpdatePhase::Reverted
        ) {
            return Err(ErrorCode::PlatformUnavailable.into());
        }
        inner.turn += 1;
        inner.status.phase
    };
    updates.change(None, |status| status.phase = UpdatePhase::Applying);
    let (worker, handle) = (updates.inner().clone(), app.clone());
    let result = tauri::async_runtime::spawn_blocking(move || worker.apply(&handle))
        .await
        .unwrap_or(Err(ErrorCode::PlatformUnavailable.into()));
    match result {
        Ok(()) => app.exit(0),
        Err(_) => updates.change(None, |status| status.phase = previous),
    }
    result
}

/// Abre a página da versão no navegador da pessoa, sem as variáveis que o
/// AppImage prepara para as próprias bibliotecas.
#[tauri::command]
pub fn open_release_notes() -> Result<(), CommandError> {
    let context = gio::AppLaunchContext::new();
    for name in [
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
    ] {
        context.unsetenv(name);
    }
    gio::AppInfo::launch_default_for_uri(RELEASES, Some(&context))
        .map_err(|_| ErrorCode::PlatformUnavailable.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_outside_the_installer_never_updates() {
        let updates = Updates::with(None, "0.5.0");
        let status = updates.status();
        assert_eq!(status.phase, UpdatePhase::Unavailable);
        assert_eq!(status.current, "0.5.0");
        updates.cancel();
        assert_eq!(updates.status(), status);
    }

    #[test]
    fn notes_are_short_lines() {
        let text = serde_json::json!("- Uma\n\n• Duas\n* Três\nQuatro");
        assert_eq!(notes(Some(&text)), ["Uma", "Duas", "Três"]);
        assert!(notes(None).is_empty());
        let long = serde_json::json!("é".repeat(300));
        assert_eq!(notes(Some(&long))[0].chars().count(), MAX_NOTE);
    }

    #[test]
    fn a_late_answer_does_not_undo_a_cancel() {
        let updates = Updates::with(None, "0.5.0");
        updates.inner.lock().unwrap().status.phase = UpdatePhase::Downloading;
        updates.cancel();
        updates.change(Some(0), |status| status.phase = UpdatePhase::Ready);
        assert_eq!(updates.status().phase, UpdatePhase::Current);
    }
}
