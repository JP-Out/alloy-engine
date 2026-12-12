//! Leitura do VATA PRO pela interface 01 (Etapas 07.3 e 07.4).
//!
//! Só a unidade com veredito `Compatible` chega aqui, e o nó é reverificado
//! (VID/PID, revisão, interface 01, fingerprint do descritor e o inode do
//! `hidraw`) antes e durante a sessão. Somente as consultas `03` e `05` do
//! núcleo são enviadas. A interface 01 também transporta o teclado NKRO
//! (report `01`): qualquer relatório diferente de `04` é zerado e descartado
//! sem ser examinado, registrado ou contado por conteúdo. O nó fica aberto só
//! durante uma leitura.
//!
//! Exclusão: a trava por dispositivo da raiz de segurança compartilhada
//! (Stable e Dev) e um `flock` no próprio nó. As duas são cooperativas: o
//! `hidraw` não oferece abertura exclusiva contra outros processos.

use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Write},
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use alloy_core::vata::{
    identity::{self, IdentityVerdict},
    protocol::REPORT_SIZE,
    reading::{ReadFailure, ReportTransport, TransportError, read_raw},
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{Access, AtFlags, CWD, FlockOperation, Mode, OFlags, accessat, flock, open},
    io::Errno,
};

use super::a50_hid::{NodePath, NodeSpec, VerifiedNode};
use crate::{
    inventory::{
        Published,
        vata::{Outcome, ReadKey, ReadMode},
    },
    platform::linux::safety::{DeviceGuard, HardwareSafety, Refusal},
};

/// Prazo de cada troca `pedido → resposta`.
const EXCHANGE_TIMEOUT: Duration = Duration::from_millis(500);
/// Relatórios alheios tolerados numa troca (digitação durante a consulta).
const MAX_FOREIGN_REPORTS: usize = 512;
/// Espera pela preparação da segurança física antes de recusar.
const SAFETY_WAIT: Duration = Duration::from_secs(10);

const VATA_NODE: NodeSpec = NodeSpec {
    vendor: "0c45",
    product: "5004",
    bcd: "0105",
    interface: "01",
    descriptor: identity::DESCRIPTOR_SHA256,
};

/// Metadados passivos de uma unidade `0c45:5004`, observados pelo scanner.
#[derive(Debug, Clone)]
pub(super) struct VataUnit {
    pub key: String,
    pub verdict: IdentityVerdict,
    pub revision: Option<u16>,
    pub interface: Option<u8>,
    pub collection: bool,
    pub fingerprint: bool,
    pub port: Option<String>,
    pub accessible: bool,
    /// Caminhos do nó de controle, só para a unidade compatível.
    pub path: Option<NodePath>,
}

/// Unidade que pode ser lida nesta geração.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Target {
    pub key: ReadKey,
    pub path: NodePath,
    pub usb_token: String,
}

/// `hidraw` da interface 01 verificado, aberto só durante uma leitura.
struct VataHidraw {
    node: VerifiedNode,
    file: File,
    _guard: Option<DeviceGuard>,
}

fn transport_error(error: io::Error) -> TransportError {
    match error.raw_os_error().map(Errno::from_raw_os_error) {
        Some(Errno::ACCESS | Errno::PERM) => TransportError::PermissionDenied,
        Some(Errno::NODEV | Errno::NOENT | Errno::NXIO | Errno::PIPE | Errno::SHUTDOWN) => {
            TransportError::Disconnected
        }
        _ => TransportError::Io,
    }
}

impl VataHidraw {
    fn open(target: &Target, guard: Option<DeviceGuard>) -> Result<Self, ReadFailure> {
        // Nunca como root: o acesso vem da ACL/permissão aprovada do usuário.
        if rustix::process::geteuid().as_raw() == 0 {
            return Err(ReadFailure::PermissionDenied);
        }
        let node = VerifiedNode::pin(
            target.path.clone(),
            target.usb_token.clone(),
            &target.path.hid_token,
            &VATA_NODE,
        )
        .ok_or(ReadFailure::Stale)?;
        // GET é enviado como relatório de saída: o nó precisa de leitura e escrita.
        let fd = open(
            node.raw(),
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )
        .map_err(|error| ReadFailure::from(transport_error(error.into())))?;
        let file = File::from(fd);
        flock(&file, FlockOperation::NonBlockingLockExclusive).map_err(|error| {
            if error == Errno::WOULDBLOCK {
                ReadFailure::Busy
            } else {
                ReadFailure::Io
            }
        })?;
        if !node.matches_fd(&file) {
            return Err(ReadFailure::Stale);
        }
        let mut this = Self {
            node,
            file,
            _guard: guard,
        };
        this.discard_pending()?;
        Ok(this)
    }

    /// Descarta o que chegou entre a abertura e o primeiro pedido.
    fn discard_pending(&mut self) -> Result<(), ReadFailure> {
        let mut buffer = [0u8; REPORT_SIZE + 1];
        for _ in 0..MAX_FOREIGN_REPORTS {
            let result = (&self.file).read(&mut buffer);
            buffer.fill(0);
            match result {
                Ok(0) => return Err(ReadFailure::Disconnected),
                Ok(_) => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(transport_error(error).into()),
            }
        }
        Err(ReadFailure::Io)
    }
}

impl ReportTransport for VataHidraw {
    fn exchange(&mut self, request: &[u8; REPORT_SIZE]) -> Result<Vec<u8>, TransportError> {
        if !matches!(request[3], 0x03 | 0x05) {
            // Defesa em profundidade: o núcleo não codifica outros comandos.
            return Err(TransportError::Io);
        }
        accessat(
            CWD,
            self.node.raw(),
            Access::READ_OK | Access::WRITE_OK,
            AtFlags::EACCESS,
        )
        .map_err(|error| transport_error(error.into()))?;
        if !self.node.matches_fd(&self.file) {
            return Err(TransportError::Disconnected);
        }
        let deadline = Instant::now() + EXCHANGE_TIMEOUT;
        match (&self.file).write(request) {
            Ok(REPORT_SIZE) => {}
            Ok(_) => return Err(TransportError::Io),
            Err(error) => return Err(transport_error(error)),
        }
        let mut buffer = [0u8; REPORT_SIZE + 1];
        let mut foreign = 0;
        loop {
            let wait = deadline
                .checked_duration_since(Instant::now())
                .ok_or(TransportError::Timeout)?;
            let timeout = Timespec {
                tv_sec: wait.as_secs() as i64,
                tv_nsec: wait.subsec_nanos().into(),
            };
            let mut ready = [PollFd::new(&self.file, PollFlags::IN)];
            match poll(&mut ready, Some(&timeout)) {
                Ok(0) => return Err(TransportError::Timeout),
                Ok(_)
                    if ready[0]
                        .revents()
                        .intersects(PollFlags::ERR | PollFlags::HUP | PollFlags::NVAL) =>
                {
                    return Err(TransportError::Disconnected);
                }
                Ok(_) => {}
                Err(Errno::INTR) => continue,
                Err(_) => return Err(TransportError::Io),
            }
            match (&self.file).read(&mut buffer) {
                Ok(0) => return Err(TransportError::Disconnected),
                Ok(length) if buffer[0] == identity::REPORT_ID => {
                    if !self.node.matches_fd(&self.file) {
                        return Err(TransportError::Disconnected);
                    }
                    return Ok(buffer[..length].to_vec());
                }
                Ok(_) => {
                    // Outro report (teclas, multimídia): zerado sem exame.
                    buffer.fill(0);
                    foreign += 1;
                    if foreign > MAX_FOREIGN_REPORTS {
                        return Err(TransportError::Io);
                    }
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) => {}
                Err(error) => return Err(transport_error(error)),
            }
        }
    }
}

/// Fila de leituras: uma por unidade, a mais recente substitui a anterior.
#[derive(Default)]
struct Queue {
    targets: Vec<Target>,
    pending: VecDeque<ReadKey>,
    stop: bool,
}

/// Acesso à fila a partir de outras threads (descoberta e comandos).
#[derive(Clone)]
pub(super) struct Handle(Arc<(Mutex<Queue>, Condvar)>);

pub(super) struct Reader {
    pub(super) handle: Handle,
    thread: Option<JoinHandle<()>>,
}

impl Reader {
    pub(super) fn start(
        shared: Arc<Mutex<Published>>,
        safety: Option<Arc<HardwareSafety>>,
        mode: ReadMode,
    ) -> Option<Self> {
        if mode == ReadMode::Disabled {
            return None;
        }
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let worker = queue.clone();
        let thread = thread::Builder::new()
            .name("alloy-vata-read".into())
            .spawn(move || run(&worker, &shared, safety, mode))
            .ok()?;
        Some(Self {
            handle: Handle(queue),
            thread: Some(thread),
        })
    }
}

impl Handle {
    pub(super) fn replace(&self, targets: Vec<Target>) {
        let (lock, _) = &*self.0;
        let mut queue = lock.lock().unwrap();
        queue
            .pending
            .retain(|key| targets.iter().any(|target| target.key == *key));
        queue.targets = targets;
    }

    pub(super) fn submit(&self, key: ReadKey) {
        let (lock, wake) = &*self.0;
        let mut queue = lock.lock().unwrap();
        queue.pending.retain(|pending| pending.id != key.id);
        queue.pending.push_back(key);
        wake.notify_one();
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        {
            let (lock, wake) = &*self.handle.0;
            lock.lock().unwrap().stop = true;
            wake.notify_one();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    queue: &(Mutex<Queue>, Condvar),
    shared: &Mutex<Published>,
    safety: Option<Arc<HardwareSafety>>,
    mode: ReadMode,
) {
    let (lock, wake) = queue;
    loop {
        let (key, target) = {
            let mut state = lock.lock().unwrap();
            loop {
                if state.stop {
                    return;
                }
                if let Some(key) = state.pending.pop_front() {
                    let target = state.targets.iter().find(|t| t.key == key).cloned();
                    break (key, target);
                }
                state = wake.wait(state).unwrap();
            }
        };
        let outcome = match target {
            None => Outcome::Read(Err(ReadFailure::Stale)),
            Some(target) => read(&target, safety.as_deref(), mode),
        };
        shared.lock().unwrap().vata_complete(&key, outcome);
    }
}

fn read(target: &Target, safety: Option<&HardwareSafety>, mode: ReadMode) -> Outcome {
    match mode {
        ReadMode::Disabled => Outcome::Read(Err(ReadFailure::Stale)),
        // Evidência de bancada por transporte falso: nenhum nó é aberto.
        ReadMode::BenchFixture => Outcome::Read(read_raw(&mut bench::Transport::spectrum())),
        ReadMode::Device => {
            let Some(safety) = safety else {
                return Outcome::SafetyUnavailable;
            };
            let started = Instant::now();
            let guard = loop {
                match safety.acquire(&target.usb_token) {
                    Ok(guard) => break guard,
                    Err(Refusal::InUse(channel)) => return Outcome::InUse(channel),
                    Err(Refusal::Unavailable(alloy_core::safety::PhysicalSafety::Preparing))
                        if started.elapsed() < SAFETY_WAIT =>
                    {
                        thread::sleep(Duration::from_millis(100));
                    }
                    Err(_) => return Outcome::SafetyUnavailable,
                }
            };
            let result =
                VataHidraw::open(target, Some(guard)).and_then(|mut hidraw| read_raw(&mut hidraw));
            Outcome::Read(result)
        }
    }
}

/// Transporte falso com a evidência de bancada, só para o modo explícito
/// `ALLOY_VATA_READ=bench-fixture` do canal Dev.
pub(crate) mod bench {
    use alloy_core::vata::{
        protocol::{INFO_LENGTH, Query, RECORD_LENGTH, REPORT_SIZE, SLOT_BYTE, Slot},
        reading::{ReportTransport, TransportError},
    };

    pub(crate) struct Transport {
        slot0: [u8; 8],
    }

    impl Transport {
        /// Spectrum, brilho 5, velocidade 3 (RESULTADOS.md, 1º de dezembro).
        pub(crate) fn spectrum() -> Self {
            Self {
                slot0: [0x04, 0x05, 0x03, 0xff, 0x00, 0xff, 0x00, 0x00],
            }
        }
    }

    impl ReportTransport for Transport {
        fn exchange(&mut self, request: &[u8; REPORT_SIZE]) -> Result<Vec<u8>, TransportError> {
            let query = match (request[3], request[5]) {
                (0x03, 0) => Query::Info,
                (0x05, offset) if offset % RECORD_LENGTH == 0 => {
                    Query::Lighting(Slot::new(offset / RECORD_LENGTH).ok_or(TransportError::Io)?)
                }
                _ => return Err(TransportError::Io),
            };
            if query.encode() != *request {
                return Err(TransportError::Io);
            }
            let mut response = request.to_vec();
            let payload = &mut response[8..];
            match query {
                Query::Info => {
                    payload[..usize::from(INFO_LENGTH)].fill(0);
                    payload[SLOT_BYTE] = 0;
                }
                Query::Lighting(slot) if slot.index() == 0 => {
                    payload[..8].copy_from_slice(&self.slot0);
                }
                Query::Lighting(_) => {
                    payload[..8].copy_from_slice(&[0x01, 0x05, 0x03, 0x00, 0xff, 0xff, 0xff, 0xff]);
                }
            }
            Ok(response)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::vata::reading::{EffectReading, interpret};

    #[test]
    fn the_bench_fixture_answers_only_the_read_queries() {
        let raw = read_raw(&mut bench::Transport::spectrum()).unwrap();
        let reading = interpret(&raw);
        assert_eq!(reading.effect, EffectReading::Known { id: 4 });
        let mut modifying = alloy_core::vata::protocol::Query::Info.encode();
        modifying[3] = 0x06;
        assert_eq!(
            bench::Transport::spectrum().exchange(&modifying),
            Err(TransportError::Io)
        );
    }

    #[test]
    fn opening_is_refused_before_touching_an_unverified_path() {
        let target = Target {
            key: ReadKey {
                id: alloy_core::DeviceId::from_verified_key("fixture").unwrap(),
                generation: 1,
                hid_generation: 1,
            },
            path: NodePath {
                usb: "/invalid-usb".into(),
                hid: "/invalid-hid".into(),
                raw: "/nonexistent".into(),
                hid_token: "fixture".into(),
            },
            usb_token: "1:1:1:1".into(),
        };
        assert!(matches!(
            VataHidraw::open(&target, None),
            Err(ReadFailure::Stale | ReadFailure::PermissionDenied)
        ));
        // Sem segurança física, o modo de dispositivo recusa sem abrir nada.
        assert_eq!(
            read(&target, None, ReadMode::Device),
            Outcome::SafetyUnavailable
        );
    }

    /// Exclusão entre Stable e Dev: a trava do dispositivo da raiz compartilhada
    /// recusa a leitura como "em uso", antes de abrir o nó.
    #[test]
    fn a_unit_held_by_another_channel_is_reported_in_use_without_opening() {
        use crate::platform::linux::safety::{STABLE_IDENTIFIER, test_safety};
        use alloy_core::safety::{PhysicalSafety, ReleaseChannel};
        let dir = tempfile::tempdir().unwrap();
        let stable = test_safety(dir.path(), ReleaseChannel::Stable, STABLE_IDENTIFIER);
        let dev = test_safety(
            dir.path(),
            ReleaseChannel::Development,
            "com.alloyengine.desktop.dev",
        );
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        assert_eq!(dev.prepare(), PhysicalSafety::Ready);
        let target = Target {
            key: ReadKey {
                id: alloy_core::DeviceId::from_verified_key("fixture").unwrap(),
                generation: 1,
                hid_generation: 1,
            },
            path: NodePath {
                usb: "/nonexistent-usb".into(),
                hid: "/nonexistent-hid".into(),
                raw: "/nonexistent".into(),
                hid_token: "fixture".into(),
            },
            usb_token: "3:5:21:4242".into(),
        };
        let held = stable.acquire(&target.usb_token).unwrap();
        assert_eq!(
            read(&target, Some(&dev), ReadMode::Device),
            Outcome::InUse(Some(ReleaseChannel::Stable))
        );
        drop(held);
        // Sem a trava alheia, a leitura passa à verificação do nó (inexistente aqui).
        assert_eq!(
            read(&target, Some(&dev), ReadMode::Device),
            Outcome::Read(Err(ReadFailure::Stale))
        );
    }
}
