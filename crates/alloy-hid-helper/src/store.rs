//! Serialização, limites de frequência e diário do auxiliar.
//!
//! Tudo fica em `/run/alloy-hid/`, criado pelo `systemd-tmpfiles` com
//! `root:alloy-hid 0770`, e em dois arquivos pré-criados `root:alloy-hid 0660`:
//!
//! - `vata.state`: trava (`flock`) que serializa todas as invocações, de
//!   qualquer usuário, o histórico de inícios de operação (relógio
//!   `CLOCK_BOOTTIME`, em ms) para os limites de frequência e o bloqueio da
//!   conexão após uma escrita sem desfecho confirmado ou recusado.
//! - `vata.journal`: diário circular das intenções e resultados.
//!
//! Usuários comuns não pertencem ao grupo e não conseguem nem atravessar o
//! diretório; só o auxiliar, com o GID efetivo `alloy-hid`, abre esses
//! arquivos. O auxiliar nunca cria arquivos: um arquivo criado por ele teria
//! o usuário invocador como dono e poderia ser alterado por esse usuário.
//! Qualquer divergência de dono, grupo, modo, tipo ou formato falha fechada.

use alloy_core::vata::wire::valid_unit;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::Path,
    time::Duration,
};

pub const DIRECTORY: &str = "/run/alloy-hid";
pub const STATE: &str = "vata.state";
pub const JOURNAL: &str = "vata.journal";

const HEADER: &str = "alloy-hid v1";
const MAX_STATE: u64 = 16 * 1024;
pub(crate) const MAX_JOURNAL: u64 = 64 * 1024;
const JOURNAL_LINES: usize = 256;
const MAX_LINE: usize = 240;

/// Intervalo mínimo entre inícios de transação de escrita.
pub const WRITE_INTERVAL_MS: u64 = 500;
/// Intervalo mínimo entre quaisquer operações.
pub const ANY_INTERVAL_MS: u64 = 150;
/// Escritas por minuto e por hora.
pub const WRITES_PER_MINUTE: usize = 20;
pub const WRITES_PER_HOUR: usize = 200;
/// Leituras por minuto.
pub const READS_PER_MINUTE: usize = 120;
/// Espera máxima por um intervalo mínimo antes de recusar.
pub const MAX_WAIT_MS: u64 = 2_000;

const MINUTE: u64 = 60_000;
const HOUR: u64 = 3_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Read,
    Write,
}

/// Inícios de operação registrados e bloqueio da conexão.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub reads: Vec<u64>,
    pub writes: Vec<u64>,
    /// Conexão USB bloqueada (`b<bus>d<dev>:<porta>`, sem o nó hidraw). É
    /// gravada antes de qualquer envio e só sai num desfecho confirmado ou
    /// recusado (nada enviado) e registrado no diário. Um desfecho não
    /// confirmado, não registrado ou uma invocação interrompida a mantêm.
    /// Sobrevive à reenumeração do hidraw; muda ao reconectar (o endereço
    /// muda) e o diretório é apagado no boot, como a quarentena do app.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    Now,
    /// Pode começar depois de esperar este tempo.
    After(u64),
    /// Limite da janela excedido.
    Refuse,
}

impl History {
    pub fn parse(text: &str, now: u64) -> Option<Self> {
        let mut lines = text.lines();
        let mut history = Self::default();
        match lines.next() {
            None => return Some(history),
            Some(HEADER) => {}
            Some(_) => return None,
        }
        for line in lines {
            let (kind, value) = line.split_once(' ')?;
            if kind == "q" {
                if history.blocked.is_some() || !valid_unit(value) {
                    return None;
                }
                history.blocked = Some(value.to_owned());
                continue;
            }
            if value.is_empty() || value.len() > 20 || !value.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let at: u64 = value.parse().ok()?;
            // Um registro no futuro indica relógio ou arquivo inconsistentes.
            if at > now {
                return None;
            }
            match kind {
                "r" => history.reads.push(at),
                "w" => history.writes.push(at),
                _ => return None,
            }
        }
        Some(history)
    }

    pub fn render(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for at in &self.reads {
            text.push_str(&format!("r {at}\n"));
        }
        for at in &self.writes {
            text.push_str(&format!("w {at}\n"));
        }
        if let Some(token) = &self.blocked {
            text.push_str(&format!("q {token}\n"));
        }
        text
    }

    /// A conexão `token` está bloqueada por uma escrita anterior.
    /// O bloqueio vale para a conexão USB inteira, qualquer que seja o nó
    /// hidraw dela. Um bloqueio gravado no formato anterior (token completo,
    /// com `major:minor`) continua valendo para a mesma conexão.
    pub fn blocks(&self, connection: &str) -> bool {
        self.blocked.as_deref().is_some_and(|blocked| {
            blocked == connection
                || blocked
                    .strip_prefix(connection)
                    .is_some_and(|rest| rest.starts_with(':'))
        })
    }

    /// Descarta o que saiu das janelas.
    pub fn prune(&mut self, now: u64) {
        self.reads.retain(|at| now - at < MINUTE);
        self.writes.retain(|at| now - at < HOUR);
    }

    pub fn admit(&self, kind: Kind, now: u64) -> Admission {
        let within = |list: &[u64], span| list.iter().filter(|at| now - **at < span).count();
        let last = |list: &[u64]| list.iter().copied().max();
        let wait_from =
            |at: Option<u64>, interval: u64| at.map_or(0, |at| (at + interval).saturating_sub(now));
        let any = wait_from(last(&self.reads).max(last(&self.writes)), ANY_INTERVAL_MS);
        let wait = match kind {
            Kind::Read => {
                if within(&self.reads, MINUTE) >= READS_PER_MINUTE {
                    return Admission::Refuse;
                }
                any
            }
            Kind::Write => {
                if within(&self.writes, MINUTE) >= WRITES_PER_MINUTE
                    || within(&self.writes, HOUR) >= WRITES_PER_HOUR
                {
                    return Admission::Refuse;
                }
                any.max(wait_from(last(&self.writes), WRITE_INTERVAL_MS))
            }
        };
        match wait {
            0 => Admission::Now,
            wait if wait <= MAX_WAIT_MS => Admission::After(wait),
            _ => Admission::Refuse,
        }
    }

    pub fn record(&mut self, kind: Kind, now: u64) {
        match kind {
            Kind::Read => self.reads.push(now),
            Kind::Write => self.writes.push(now),
        }
    }
}

/// Dono e grupo exigidos (root e o GID efetivo em produção).
#[derive(Debug, Clone, Copy)]
pub struct Expect {
    pub uid: u32,
    pub gid: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    /// Instalação ausente ou divergente.
    Unsafe,
    /// Outra invocação detém a trava além do prazo.
    Busy,
    /// Conteúdo ilegível.
    Corrupt,
    Io,
}

fn open_at(dir: &OwnedFd, name: &str, expect: Expect) -> Result<File, StoreError> {
    let name = std::ffi::CString::new(name).map_err(|_| StoreError::Unsafe)?;
    // SAFETY: descritor de diretório válido e nome terminado em NUL.
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDWR | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NOCTTY,
        )
    };
    if fd < 0 {
        return Err(StoreError::Unsafe);
    }
    // SAFETY: `fd` acabou de ser aberto e pertence só a este File.
    let file = unsafe { File::from_raw_fd(fd) };
    let meta = file.metadata().map_err(|_| StoreError::Io)?;
    if !meta.is_file()
        || meta.uid() != expect.uid
        || meta.gid() != expect.gid
        || meta.mode() & 0o7777 != 0o660
        || meta.nlink() != 1
    {
        return Err(StoreError::Unsafe);
    }
    Ok(file)
}

/// Diretório e arquivos verificados, com a trava mantida até o `drop`.
pub struct Store {
    state: File,
    journal: File,
}

impl Store {
    /// Abre e trava. `wait_lock` limita a espera pela trava de outra invocação.
    pub fn open(directory: &Path, expect: Expect, wait_lock: Duration) -> Result<Self, StoreError> {
        let path = std::ffi::CString::new(directory.as_os_str().as_bytes())
            .map_err(|_| StoreError::Unsafe)?;
        // SAFETY: caminho terminado em NUL.
        let fd = unsafe {
            libc::open(
                path.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(StoreError::Unsafe);
        }
        // SAFETY: descritor recém-aberto, de posse única.
        let dir = unsafe { OwnedFd::from_raw_fd(fd) };
        let meta = File::from(dir.try_clone().map_err(|_| StoreError::Io)?)
            .metadata()
            .map_err(|_| StoreError::Io)?;
        if !meta.is_dir()
            || meta.uid() != expect.uid
            || meta.gid() != expect.gid
            || meta.mode() & 0o7777 != 0o770
        {
            return Err(StoreError::Unsafe);
        }
        let state = open_at(&dir, STATE, expect)?;
        let journal = open_at(&dir, JOURNAL, expect)?;
        let deadline = std::time::Instant::now() + wait_lock;
        loop {
            // SAFETY: descritor válido de `state`.
            if unsafe { libc::flock(state.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                break;
            }
            if std::io::Error::last_os_error().raw_os_error() != Some(libc::EWOULDBLOCK) {
                return Err(StoreError::Io);
            }
            if std::time::Instant::now() >= deadline {
                return Err(StoreError::Busy);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(Self { state, journal })
    }

    fn read_all(file: &mut File, limit: u64) -> Result<String, StoreError> {
        file.seek(SeekFrom::Start(0)).map_err(|_| StoreError::Io)?;
        let mut text = String::new();
        file.take(limit + 1)
            .read_to_string(&mut text)
            .map_err(|_| StoreError::Corrupt)?;
        if text.len() as u64 > limit {
            return Err(StoreError::Corrupt);
        }
        Ok(text)
    }

    fn replace(file: &mut File, text: &str) -> Result<(), StoreError> {
        file.seek(SeekFrom::Start(0)).map_err(|_| StoreError::Io)?;
        file.write_all(text.as_bytes())
            .map_err(|_| StoreError::Io)?;
        file.set_len(text.len() as u64)
            .map_err(|_| StoreError::Io)?;
        file.flush().map_err(|_| StoreError::Io)
    }

    pub fn history(&mut self, now: u64) -> Result<History, StoreError> {
        let text = Self::read_all(&mut self.state, MAX_STATE)?;
        let mut history = History::parse(&text, now).ok_or(StoreError::Corrupt)?;
        history.prune(now);
        Ok(history)
    }

    pub fn save(&mut self, history: &History) -> Result<(), StoreError> {
        Self::replace(&mut self.state, &history.render())
    }

    /// Acrescenta uma linha ao diário circular. Só texto ASCII imprimível.
    pub fn journal(&mut self, line: &str) -> Result<(), StoreError> {
        let clean: String = line
            .chars()
            .filter(|c| c.is_ascii_graphic() || *c == ' ')
            .take(MAX_LINE)
            .collect();
        let text = Self::read_all(&mut self.journal, MAX_JOURNAL)?;
        let mut lines: Vec<&str> = text.lines().collect();
        lines.push(&clean);
        let start = lines.len().saturating_sub(JOURNAL_LINES);
        let mut rendered = lines[start..].join("\n");
        rendered.push('\n');
        Self::replace(&mut self.journal, &rendered)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    pub(crate) fn me() -> Expect {
        // SAFETY: sem pré-condições.
        unsafe {
            Expect {
                uid: libc::getuid(),
                gid: libc::getegid(),
            }
        }
    }

    pub(crate) fn installed() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o770)).unwrap();
        for name in [STATE, JOURNAL] {
            let path = dir.path().join(name);
            fs::write(&path, "").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o660)).unwrap();
        }
        dir
    }

    #[test]
    fn writes_respect_the_interval_and_the_windows() {
        let mut history = History::default();
        assert_eq!(history.admit(Kind::Write, 10_000), Admission::Now);
        history.record(Kind::Write, 10_000);
        assert_eq!(history.admit(Kind::Write, 10_100), Admission::After(400));
        assert_eq!(history.admit(Kind::Read, 10_100), Admission::After(50));
        assert_eq!(history.admit(Kind::Write, 10_500), Admission::Now);
        // 20 escritas no mesmo minuto esgotam a janela, com intervalo respeitado.
        let mut busy = History::default();
        for index in 0..WRITES_PER_MINUTE as u64 {
            busy.record(Kind::Write, 100_000 + index * 600);
        }
        assert_eq!(busy.admit(Kind::Write, 120_000), Admission::Refuse);
        assert_eq!(
            busy.admit(Kind::Write, 100_000 + MINUTE + 1),
            Admission::Now
        );
        let mut hour = History::default();
        for index in 0..WRITES_PER_HOUR as u64 {
            hour.record(Kind::Write, 1_000_000 + index * 15_000);
        }
        let later = 1_000_000 + 199 * 15_000 + MINUTE;
        assert_eq!(hour.admit(Kind::Write, later), Admission::Refuse);
        let mut reads = History::default();
        for index in 0..READS_PER_MINUTE as u64 {
            reads.record(Kind::Read, 5_000 + index * 200);
        }
        assert_eq!(reads.admit(Kind::Read, 5_000 + 30_000), Admission::Refuse);
    }

    #[test]
    fn the_state_format_is_strict() {
        let mut history = History::default();
        history.record(Kind::Read, 5);
        history.record(Kind::Write, 7);
        assert_eq!(History::parse(&history.render(), 10), Some(history.clone()));
        history.blocked = Some("b3d7:3-3:243:1".into());
        assert_eq!(History::parse(&history.render(), 10), Some(history.clone()));
        assert!(history.blocks("b3d7:3-3:243:1"));
        assert!(!history.blocks("b3d8:3-3:243:1"));
        assert_eq!(History::parse("", 10), Some(History::default()));
        for bad in [
            "garbage\n",
            "alloy-hid v1\nw 99\n",
            "alloy-hid v1\nx 1\n",
            "alloy-hid v1\nw -1\n",
            "alloy-hid v1\nw\n",
            "alloy-hid v1\nq \n",
            "alloy-hid v1\nq b3d7 x\n",
            "alloy-hid v1\nq b3d7/../x\n",
            "alloy-hid v1\nq b3d7:3-3:243:1\nq b3d8:3-3:243:1\n",
        ] {
            assert_eq!(History::parse(bad, 10), None, "{bad}");
        }
    }

    #[test]
    fn the_installation_is_checked_and_the_lock_serializes() {
        let dir = installed();
        let mut store = Store::open(dir.path(), me(), Duration::from_millis(50)).unwrap();
        let mut history = store.history(100).unwrap();
        history.record(Kind::Write, 90);
        store.save(&history).unwrap();
        assert_eq!(store.history(100).unwrap().writes, [90]);
        // Outra invocação espera a trava e desiste no prazo.
        assert!(matches!(
            Store::open(dir.path(), me(), Duration::from_millis(60)),
            Err(StoreError::Busy)
        ));
        drop(store);
        assert!(Store::open(dir.path(), me(), Duration::from_millis(10)).is_ok());

        let wrong_mode = installed();
        fs::set_permissions(
            wrong_mode.path().join(STATE),
            fs::Permissions::from_mode(0o666),
        )
        .unwrap();
        assert!(matches!(
            Store::open(wrong_mode.path(), me(), Duration::ZERO),
            Err(StoreError::Unsafe)
        ));
        let open_dir = installed();
        fs::set_permissions(open_dir.path(), fs::Permissions::from_mode(0o775)).unwrap();
        assert!(Store::open(open_dir.path(), me(), Duration::ZERO).is_err());
        let wrong_owner = installed();
        let other = Expect {
            uid: me().uid + 1,
            gid: me().gid,
        };
        assert!(Store::open(wrong_owner.path(), other, Duration::ZERO).is_err());
        // Link simbólico no lugar do arquivo.
        let linked = installed();
        fs::remove_file(linked.path().join(JOURNAL)).unwrap();
        std::os::unix::fs::symlink(linked.path().join(STATE), linked.path().join(JOURNAL)).unwrap();
        assert!(Store::open(linked.path(), me(), Duration::ZERO).is_err());
        // Arquivo ausente: o auxiliar nunca o cria.
        let missing = installed();
        fs::remove_file(missing.path().join(STATE)).unwrap();
        assert!(Store::open(missing.path(), me(), Duration::ZERO).is_err());
        assert!(!missing.path().join(STATE).exists());
    }

    #[test]
    fn the_journal_is_circular_and_printable() {
        let dir = installed();
        let mut store = Store::open(dir.path(), me(), Duration::ZERO).unwrap();
        for index in 0..JOURNAL_LINES + 10 {
            store
                .journal(&format!("{index} op=read\u{7}\nresult=ok"))
                .unwrap();
        }
        let text = fs::read_to_string(dir.path().join(JOURNAL)).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), JOURNAL_LINES);
        assert!(lines[0].starts_with("10 op=read"));
        assert!(
            text.chars()
                .all(|c| c.is_ascii_graphic() || c == ' ' || c == '\n')
        );
    }
}
