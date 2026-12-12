//! Sessão local ativa do usuário que invoca o auxiliar.
//!
//! O auxiliar só altera o teclado para quem tem uma sessão gráfica local e
//! ativa no assento `seat0`, o mesmo critério que a tag `uaccess` usaria, sem
//! conceder acesso bruto ao nó. Usuários remotos (SSH), sessões em segundo
//! plano e contas de serviço são recusados.
//!
//! Fonte: os arquivos de estado do `systemd-logind` em `/run/systemd/sessions`,
//! do root e sem escrita por outros. O formato é interno ao systemd: qualquer
//! divergência falha fechada (sem sessão).

use std::{
    fs,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub const SESSIONS: &str = "/run/systemd/sessions";
const MAX_SESSIONS: usize = 256;
const MAX_FILE: u64 = 16 * 1024;
const SEAT: &str = "seat0";

/// Critérios de um arquivo de sessão, sobre o texto `CHAVE=valor`.
pub fn qualifies(text: &str, uid: u32) -> bool {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
    };
    value("UID") == Some(uid.to_string().as_str())
        && value("SEAT") == Some(SEAT)
        && value("ACTIVE") == Some("1")
        && value("STATE") == Some("active")
        && value("REMOTE") == Some("0")
        && value("CLASS") == Some("user")
}

/// Existe uma sessão de `uid` que atende aos critérios em `directory`.
/// `owner` é o dono exigido dos arquivos (root em produção).
pub fn active_local(directory: &Path, uid: u32, owner: u32) -> bool {
    let Ok(meta) = fs::symlink_metadata(directory) else {
        return false;
    };
    if !meta.is_dir() || meta.uid() != owner || meta.mode() & 0o022 != 0 {
        return false;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return false;
    };
    for entry in entries.take(MAX_SESSIONS).flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
            continue;
        }
        let Ok(mut file) = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(entry.path())
        else {
            continue;
        };
        let Ok(meta) = file.metadata() else { continue };
        if !meta.is_file() || meta.uid() != owner || meta.mode() & 0o022 != 0 {
            continue;
        }
        let mut text = String::new();
        if (&mut file).take(MAX_FILE).read_to_string(&mut text).is_ok() && qualifies(&text, uid) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const LOCAL: &str = "UID=1000\nUSER=usuario\nACTIVE=1\nSTATE=active\nREMOTE=0\nTYPE=wayland\nCLASS=user\nSEAT=seat0\n";

    #[test]
    fn only_an_active_local_session_on_seat0_qualifies() {
        assert!(qualifies(LOCAL, 1000));
        assert!(!qualifies(LOCAL, 1001));
        for (from, to) in [
            ("ACTIVE=1", "ACTIVE=0"),
            ("STATE=active", "STATE=online"),
            ("REMOTE=0", "REMOTE=1"),
            ("CLASS=user", "CLASS=manager"),
            ("SEAT=seat0", "SEAT=seat1"),
            ("SEAT=seat0\n", ""),
            ("UID=1000", "UID=10000"),
        ] {
            assert!(!qualifies(&LOCAL.replace(from, to), 1000), "{to}");
        }
        // Prefixo parecido não conta como a chave.
        assert!(!qualifies(&LOCAL.replace("UID=1000", "XUID=1000"), 1000));
    }

    #[test]
    fn files_must_belong_to_the_owner_and_not_be_writable_by_others() {
        let dir = tempfile::tempdir().unwrap();
        let me = rustix_uid();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
        let session = dir.path().join("2");
        fs::write(&session, LOCAL).unwrap();
        fs::set_permissions(&session, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(active_local(dir.path(), 1000, me));
        // Dono diferente do exigido (root em produção).
        assert!(!active_local(dir.path(), 1000, me + 1));
        // Gravável pelo grupo: ignorado.
        fs::set_permissions(&session, fs::Permissions::from_mode(0o664)).unwrap();
        assert!(!active_local(dir.path(), 1000, me));
        fs::set_permissions(&session, fs::Permissions::from_mode(0o644)).unwrap();
        // Link simbólico não é seguido.
        fs::remove_file(&session).unwrap();
        let elsewhere = tempfile::NamedTempFile::new().unwrap();
        fs::write(elsewhere.path(), LOCAL).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), &session).unwrap();
        assert!(!active_local(dir.path(), 1000, me));
        assert!(!active_local(&dir.path().join("missing"), 1000, me));
    }

    fn rustix_uid() -> u32 {
        // SAFETY: getuid não falha e não tem pré-condições.
        unsafe { libc::getuid() }
    }
}
