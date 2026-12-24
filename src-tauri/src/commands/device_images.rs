//! Escolha da imagem de um periférico (REF-066). O caminho do arquivo fica no
//! Rust: a interface recebe só o andamento, o nome e um identificador opaco.

use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use alloy_core::{
    CommandError,
    settings::{DevicePictureEvent, DevicePictureRefusal},
};
use tauri::{DragDropEvent, Manager, WebviewWindow, ipc::Channel};

use super::settings::get_settings;
use crate::{
    device_images::{DeviceImages, FILE_LIMIT, convert},
    platform::{FileKind, choose_file, language_is_english},
};

/// Janela Editar dispositivo aberta em Imagem personalizada. Sem ela, soltar um
/// arquivo não faz nada.
#[derive(Default)]
pub struct PictureTarget(Mutex<Option<Channel<DevicePictureEvent>>>);

impl PictureTarget {
    fn set(&self, events: Option<Channel<DevicePictureEvent>>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = events;
    }

    fn get(&self) -> Option<Channel<DevicePictureEvent>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[tauri::command]
pub fn watch_device_picture(app: tauri::AppHandle, events: Channel<DevicePictureEvent>) {
    app.state::<PictureTarget>().set(Some(events));
}

/// Para de aceitar arquivos soltos. O rascunho continua.
#[tauri::command]
pub fn unwatch_device_picture(app: tauri::AppHandle) {
    app.state::<PictureTarget>().set(None);
}

/// Descarta o rascunho e interrompe a importação, se houver.
#[tauri::command]
pub fn discard_device_picture(app: tauri::AppHandle) {
    app.state::<DeviceImages>().discard();
}

#[tauri::command]
pub async fn choose_device_picture(
    window: WebviewWindow,
    events: Channel<DevicePictureEvent>,
) -> Result<(), CommandError> {
    let app = window.app_handle().clone();
    let language = get_settings(app.clone()).await?.settings.language;
    let turn = app.state::<DeviceImages>().begin();
    let path = choose_file(window, None, language_is_english(language), FileKind::Image).await?;
    if let Some(path) = path
        // A janela fechou com o seletor aberto.
        && app.state::<DeviceImages>().is_current(turn)
    {
        import(app, path, events);
    }
    Ok(())
}

/// Arquivos arrastados sobre a janela do aplicativo.
pub fn dragged(app: &tauri::AppHandle, event: &DragDropEvent) {
    let Some(events) = app.state::<PictureTarget>().get() else {
        return;
    };
    let _ = match event {
        DragDropEvent::Enter { .. } => events.send(DevicePictureEvent::Over),
        DragDropEvent::Leave => events.send(DevicePictureEvent::Leave),
        DragDropEvent::Drop { paths, .. } => match paths.as_slice() {
            [path] => {
                import(app.clone(), path.clone(), events);
                Ok(())
            }
            [] => events.send(DevicePictureEvent::Leave),
            _ => refuse_multiple(&app.state::<DeviceImages>(), &events),
        },
        _ => Ok(()),
    };
}

/// A recusa interrompe a importação em andamento: a imagem dela não pode
/// aparecer depois do erro. A que já estava no rascunho continua.
fn refuse_multiple(
    images: &DeviceImages,
    events: &Channel<DevicePictureEvent>,
) -> tauri::Result<()> {
    images.begin();
    events.send(DevicePictureEvent::Refused {
        reason: DevicePictureRefusal::Multiple,
    })
}

fn import(app: tauri::AppHandle, path: PathBuf, events: Channel<DevicePictureEvent>) {
    let turn = app.state::<DeviceImages>().begin();
    let _ = events.send(DevicePictureEvent::Importing);
    tauri::async_runtime::spawn_blocking(move || {
        let images = app.state::<DeviceImages>();
        let result = read(&path).and_then(|file| convert(&file));
        let event = match result {
            Ok(picture) => {
                let name = display_name(&path);
                images
                    .finish(turn, name.clone(), picture)
                    .map(|id| DevicePictureEvent::Imported { id, name })
            }
            Err(reason) => images
                .is_current(turn)
                .then_some(DevicePictureEvent::Refused { reason }),
        };
        if let Some(event) = event {
            let _ = events.send(event);
        }
    });
}

fn read(path: &Path) -> Result<Vec<u8>, DevicePictureRefusal> {
    let unreadable = |_| DevicePictureRefusal::Unreadable;
    // Antes de abrir: um FIFO prenderia a leitura.
    if !path.metadata().map_err(unreadable)?.is_file() {
        return Err(DevicePictureRefusal::Unreadable);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(unreadable)?
        .take(FILE_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    Ok(bytes)
}

/// Nome do arquivo para mostrar, sem caminho nem caracteres de controle.
fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .filter(|character| !character.is_control())
        .take(255)
        .collect()
}

/// Responde a `alloy-image://localhost/<id>`: só a imagem registrada.
pub fn serve(app: &tauri::AppHandle, path: &str) -> tauri::http::Response<Vec<u8>> {
    let picture = path.strip_prefix('/').and_then(|id| {
        app.try_state::<DeviceImages>()
            .and_then(|images| images.serve(id))
    });
    let response = tauri::http::Response::builder()
        .header("X-Content-Type-Options", "nosniff")
        .header("Cache-Control", "no-store");
    match picture {
        Some(picture) => response
            .header("Content-Type", picture.mime)
            .body(picture.bytes),
        None => response.status(404).body(Vec::new()),
    }
    .expect("cabeçalhos fixos")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device_images::Picture;

    #[test]
    fn two_files_interrupt_the_import_and_keep_the_previous_image() {
        let images = DeviceImages::new(None);
        let picture = || Picture {
            bytes: vec![1],
            mime: "image/png",
        };
        let kept = images
            .finish(images.begin(), "a.png".into(), picture())
            .unwrap();
        let running = images.begin();
        let (sender, received) = std::sync::mpsc::channel();
        let events = Channel::new(move |body| {
            sender
                .send(body.deserialize::<serde_json::Value>()?)
                .unwrap();
            Ok(())
        });
        refuse_multiple(&images, &events).unwrap();
        assert_eq!(
            received.try_recv().unwrap(),
            serde_json::json!({ "kind": "refused", "reason": "multiple" })
        );
        assert_eq!(images.finish(running, "b.png".into(), picture()), None);
        assert!(images.serve(&kept).is_some());
    }

    #[test]
    fn a_file_is_read_up_to_the_limit_and_named_without_its_path() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("minha\nfoto.png");
        std::fs::write(&path, vec![0; FILE_LIMIT + 10]).unwrap();
        assert_eq!(read(&path).unwrap().len(), FILE_LIMIT + 1);
        assert_eq!(display_name(&path), "minhafoto.png");
        for refused in [directory.path(), &directory.path().join("ausente.png")] {
            assert_eq!(read(refused), Err(DevicePictureRefusal::Unreadable));
        }
    }
}
