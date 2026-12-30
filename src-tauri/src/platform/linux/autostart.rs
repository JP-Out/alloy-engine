//! Início automático na sessão do usuário (REF-069).
//!
//! A entrada XDG (`~/.config/autostart/<identifier>.desktop`) é o estado
//! efetivo: existe quando o Alloy deve abrir no login. GNOME, KDE e as sessões
//! que ativam `xdg-desktop-autostart.target` (Hyprland pelo uwsm) a leem
//! sozinhas. O Hyprland puro não lê: a pessoa cola uma vez a linha de
//! [`hyprland_line`] na configuração dele, e a execução com [`ARGUMENT`]
//! consulta a mesma entrada para decidir se abre. O Alloy nunca edita os
//! arquivos do Hyprland. Só a Stable instalada se inscreve.

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

use alloy_core::{safety::ReleaseChannel, settings::AutostartSupport};
use gtk::{gio, glib, prelude::*};

use crate::channel::ChannelIdentity;

/// Marca uma abertura feita pela sessão, não pela pessoa.
pub const ARGUMENT: &str = "--autostart";

const TARGET: &str = "xdg-desktop-autostart.target";
const SYSTEMD: &str = "org.freedesktop.systemd1";
/// Criado na primeira abertura pela linha do Hyprland; encerra o aviso.
const LINE_SEEN: &str = "autostart-line";

fn absolute(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

fn config_directory() -> Option<PathBuf> {
    absolute("XDG_CONFIG_HOME").or_else(|| Some(absolute("HOME")?.join(".config")))
}

fn entry_path(config: &Path, identity: ChannelIdentity) -> PathBuf {
    config
        .join("autostart")
        .join(format!("{}.desktop", identity.identifier))
}

/// `launcher`: caminho completo do lançador da instalação sem gerenciador de
/// pacotes, porque a sessão pode não ter `~/.local/bin` no PATH (REF-089).
fn entry(identity: ChannelIdentity, launcher: Option<&Path>) -> String {
    let (command, test) = launcher.map_or_else(
        || ("alloy-engine".to_owned(), "alloy-engine".to_owned()),
        |path| {
            (
                format!("\"{}\"", path.display()),
                path.display().to_string(),
            )
        },
    );
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.5\n\
         Name={}\n\
         Exec={command} {ARGUMENT}\n\
         TryExec={test}\n\
         Icon={}\n\
         Terminal=false\n\
         StartupNotify=false\n\
         X-GNOME-Autostart-enabled=true\n",
        identity.name, identity.identifier
    )
}

/// Uma entrada presente pode ter sido desligada pelo ambiente gráfico.
fn entry_enabled(content: &str) -> bool {
    content
        .lines()
        .skip_while(|line| line.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .filter_map(|line| line.split_once('='))
        .all(|(key, value)| match key.trim() {
            "Hidden" => value.trim() != "true",
            "X-GNOME-Autostart-enabled" => value.trim() != "false",
            _ => true,
        })
}

fn enabled_in(config: &Path, identity: ChannelIdentity) -> bool {
    std::fs::read_to_string(entry_path(config, identity))
        .is_ok_and(|content| entry_enabled(&content))
}

fn set_in(config: &Path, identity: ChannelIdentity, enabled: bool) -> io::Result<()> {
    let path = entry_path(config, identity);
    if !enabled {
        return match std::fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    if enabled_in(config, identity) {
        return Ok(());
    }
    let directory = config.join("autostart");
    std::fs::create_dir_all(&directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(entry(identity, crate::update::launcher().as_deref()).as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// A inscrição chama `alloy-engine` pelo PATH: uma build fora do pacote
/// registraria outro binário, ou nenhum.
fn installed(channel: ReleaseChannel, executable: &Path) -> bool {
    channel == ReleaseChannel::Stable && executable.parent() == Some(Path::new("/usr/bin"))
}

/// Se este processo pode mudar a inscrição.
pub fn available() -> bool {
    crate::update::managed()
        || std::env::current_exe()
            .is_ok_and(|path| installed(crate::channel::current().channel, &path))
}

pub fn enabled(identity: ChannelIdentity) -> bool {
    config_directory().is_some_and(|config| enabled_in(&config, identity))
}

pub fn set(enabled: bool) -> io::Result<()> {
    let config = config_directory().ok_or(io::ErrorKind::NotFound)?;
    set_in(&config, crate::channel::current(), enabled)
}

/// Como a sessão trata a pasta de início automático.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// Lê a entrada sozinha.
    Session,
    /// Hyprland sem uwsm: precisa da linha na configuração dele.
    Hyprland,
    Unknown,
}

fn reader(desktops: &str, hyprland: bool, target_active: bool) -> Reader {
    // O alvo ativo é a evidência direta, inclusive no Hyprland com uwsm.
    if target_active {
        return Reader::Session;
    }
    let mut names = desktops.split(':').map(|name| name.trim().to_lowercase());
    if hyprland || names.clone().any(|name| name == "hyprland") {
        return Reader::Hyprland;
    }
    if names.any(|name| {
        matches!(
            name.as_str(),
            "gnome"
                | "kde"
                | "xfce"
                | "x-cinnamon"
                | "cinnamon"
                | "mate"
                | "lxqt"
                | "lxde"
                | "budgie"
                | "unity"
                | "pantheon"
        )
    }) {
        return Reader::Session;
    }
    Reader::Unknown
}

fn support_for(available: bool, reader: Reader, line_seen: bool) -> AutostartSupport {
    match reader {
        _ if !available => AutostartSupport::Unavailable,
        Reader::Session => AutostartSupport::Ready,
        Reader::Hyprland if line_seen => AutostartSupport::Ready,
        Reader::Hyprland => AutostartSupport::Hyprland,
        Reader::Unknown => AutostartSupport::Unconfirmed,
    }
}

fn call(path: &str, interface: &str, method: &str, body: &glib::Variant) -> Option<glib::Variant> {
    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .ok()?
        .call_sync(
            Some(SYSTEMD),
            path,
            interface,
            method,
            Some(body),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            500,
            gio::Cancellable::NONE,
        )
        .ok()
}

fn target_active() -> bool {
    let state = || {
        let unit = call(
            "/org/freedesktop/systemd1",
            "org.freedesktop.systemd1.Manager",
            "GetUnit",
            &(TARGET,).to_variant(),
        )?;
        let unit = unit.try_child_value(0)?;
        let reply = call(
            unit.str()?,
            "org.freedesktop.DBus.Properties",
            "Get",
            &("org.freedesktop.systemd1.Unit", "ActiveState").to_variant(),
        )?;
        super::unbox_property(&reply)?.get::<String>()
    };
    state().is_some_and(|state| matches!(state.as_str(), "active" | "activating"))
}

fn session_reader() -> Reader {
    reader(
        &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some(),
        target_active(),
    )
}

/// Consulta o D-Bus: chamar fora da thread gráfica.
pub fn support(data: Option<&Path>) -> AutostartSupport {
    if !available() {
        return AutostartSupport::Unavailable;
    }
    let seen = data.is_some_and(|data| data.join(LINE_SEEN).exists());
    support_for(true, session_reader(), seen)
}

/// Registra que o Hyprland abriu o Alloy pela linha colada. Se a sessão já lê
/// a pasta, a abertura não prova nada sobre a linha.
pub fn note_launch(data: PathBuf) {
    std::thread::spawn(move || {
        if session_reader() == Reader::Hyprland {
            let _ = std::fs::write(data.join(LINE_SEEN), b"");
        }
    });
}

fn line_in(config: &Path, launcher: Option<&Path>) -> String {
    let command = launcher.map_or_else(
        || "alloy-engine".to_owned(),
        |path| format!("'{}'", path.display()),
    );
    let hypr = config.join("hypr");
    if hypr.join("hyprland.conf").exists() && !hypr.join("hyprland.lua").exists() {
        format!("exec-once = {command} {ARGUMENT}")
    } else {
        format!("hl.on(\"hyprland.start\", function() hl.exec_cmd(\"{command} {ARGUMENT}\") end)")
    }
}

/// Linha para a configuração do Hyprland, no formato que ele usa.
pub fn hyprland_line() -> String {
    line_in(
        &config_directory().unwrap_or_default(),
        crate::update::launcher().as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel::{DEVELOPMENT, STABLE};

    #[test]
    fn only_sessions_that_ignore_the_folder_need_a_step_from_the_user() {
        use AutostartSupport::{Hyprland, Ready, Unconfirmed};
        for (desktops, signature, target, expected) in [
            ("Hyprland", true, false, Hyprland),
            ("", true, false, Hyprland),
            // Hyprland pelo uwsm: o systemd lê a pasta.
            ("Hyprland", true, true, Ready),
            ("GNOME", false, true, Ready),
            ("ubuntu:GNOME", false, false, Ready),
            ("KDE", false, false, Ready),
            ("XFCE", false, false, Ready),
            ("X-Cinnamon", false, false, Ready),
            ("sway", false, false, Unconfirmed),
            ("sway", false, true, Ready),
            ("", false, false, Unconfirmed),
        ] {
            let reader = reader(desktops, signature, target);
            assert_eq!(
                support_for(true, reader, false),
                expected,
                "{desktops:?} {signature} {target}"
            );
            assert_eq!(
                support_for(false, reader, true),
                AutostartSupport::Unavailable
            );
        }
    }

    #[test]
    fn the_hyprland_step_ends_after_the_first_launch_by_the_line() {
        assert_eq!(
            support_for(true, Reader::Hyprland, true),
            AutostartSupport::Ready
        );
        // A marca não confirma uma sessão desconhecida.
        assert_eq!(
            support_for(true, Reader::Unknown, true),
            AutostartSupport::Unconfirmed
        );
    }

    #[test]
    fn only_the_installed_stable_registers() {
        let package = Path::new("/usr/bin/alloy-engine");
        assert!(installed(ReleaseChannel::Stable, package));
        // Depois de atualizar o pacote com o Alloy aberto.
        assert!(installed(
            ReleaseChannel::Stable,
            Path::new("/usr/bin/alloy-engine (deleted)")
        ));
        assert!(!installed(ReleaseChannel::Development, package));
        assert!(!installed(
            ReleaseChannel::Stable,
            Path::new("/home/a/alloy-engine/target/release/alloy-engine")
        ));
    }

    #[test]
    fn the_entry_is_written_and_removed_without_touching_others() {
        let config = tempfile::tempdir().unwrap();
        assert!(!enabled_in(config.path(), STABLE));
        // Desligar sem entrada não é um erro.
        set_in(config.path(), STABLE, false).unwrap();
        set_in(config.path(), STABLE, true).unwrap();
        assert!(enabled_in(config.path(), STABLE));
        assert!(!enabled_in(config.path(), DEVELOPMENT));

        let other = config.path().join("autostart/outro.desktop");
        std::fs::write(&other, "[Desktop Entry]\n").unwrap();
        let written = std::fs::read_to_string(entry_path(config.path(), STABLE)).unwrap();
        assert!(written.contains("\nExec=alloy-engine --autostart\n"));
        set_in(config.path(), STABLE, false).unwrap();
        assert!(!enabled_in(config.path(), STABLE));
        assert!(other.exists());
        assert_eq!(
            std::fs::read_dir(config.path().join("autostart"))
                .unwrap()
                .count(),
            1
        );
    }

    #[test]
    fn an_entry_disabled_by_the_desktop_counts_as_off_and_can_be_turned_on() {
        let config = tempfile::tempdir().unwrap();
        for line in ["Hidden=true", "X-GNOME-Autostart-enabled=false"] {
            set_in(config.path(), STABLE, true).unwrap();
            let path = entry_path(config.path(), STABLE);
            std::fs::write(
                &path,
                format!("[Desktop Entry]\nType=Application\n{line}\n"),
            )
            .unwrap();
            assert!(!enabled_in(config.path(), STABLE), "{line}");
            set_in(config.path(), STABLE, true).unwrap();
            assert!(enabled_in(config.path(), STABLE), "{line}");
        }
    }

    #[test]
    fn a_folder_that_cannot_be_created_reports_the_failure() {
        let config = tempfile::tempdir().unwrap();
        std::fs::write(config.path().join("autostart"), b"").unwrap();
        assert!(set_in(config.path(), STABLE, true).is_err());
        assert!(!enabled_in(config.path(), STABLE));
    }

    #[test]
    fn the_line_follows_the_format_of_the_hyprland_configuration() {
        let config = tempfile::tempdir().unwrap();
        let lua =
            r#"hl.on("hyprland.start", function() hl.exec_cmd("alloy-engine --autostart") end)"#;
        assert_eq!(line_in(config.path(), None), lua);
        let hypr = config.path().join("hypr");
        std::fs::create_dir(&hypr).unwrap();
        std::fs::write(hypr.join("hyprland.conf"), b"").unwrap();
        assert_eq!(
            line_in(config.path(), None),
            "exec-once = alloy-engine --autostart"
        );
        std::fs::write(hypr.join("hyprland.lua"), b"").unwrap();
        assert_eq!(line_in(config.path(), None), lua);
    }

    /// Sem o pacote, `alloy-engine` pode não estar no PATH da sessão (REF-089).
    #[test]
    fn the_self_updating_installation_uses_the_full_path_of_its_launcher() {
        let launcher = Path::new("/home/a b/.local/share/alloy-engine/alloy-engine");
        let entry = entry(STABLE, Some(launcher));
        assert!(
            entry.contains(
                "\nExec=\"/home/a b/.local/share/alloy-engine/alloy-engine\" --autostart\n"
            )
        );
        assert!(entry.contains("\nTryExec=/home/a b/.local/share/alloy-engine/alloy-engine\n"));
        let config = tempfile::tempdir().unwrap();
        assert_eq!(
            line_in(config.path(), Some(launcher)),
            r#"hl.on("hyprland.start", function() hl.exec_cmd("'/home/a b/.local/share/alloy-engine/alloy-engine' --autostart") end)"#
        );
    }
}
