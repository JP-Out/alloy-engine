//! Estado publicado do VATA PRO (Etapas 07.3 e 07.4).
//!
//! Combina a identidade passiva observada pelo scanner com a leitura física,
//! por geração de conexão. Um snapshot só é confirmado para a mesma unidade,
//! geração USB e geração HID em que foi lido; reconexão, troca de nó ou perda
//! de identidade o descartam. A demonstração do canal Dev nunca passa por aqui:
//! em simulação não há estado do VATA, e a interface usa o rascunho local.

use alloy_core::{
    DeviceId,
    vata::{
        control::{self, Intent, WriteResult, WriteState},
        identity::{self, IdentityVerdict},
        keys::{KeyColors, PALETTE_BYTES},
        reading::{
            LightingSnapshot, RawLighting, ReadFailure, ReadState, ReadingOrigin, VataIdentity,
            VataState, interpret,
        },
        writing::{Change, Refusal, state_digest},
    },
};

use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

/// Capacidade de leitura deste processo (`capabilities::Grants::vata_read`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReadMode {
    /// Stable, ou Dev sem `ALLOY_VATA_READ`.
    #[default]
    Disabled,
    /// Dev com `ALLOY_VATA_READ=read-only`: consultas `03`/`05` reais pelo
    /// nó aberto pelo próprio aplicativo (ACL de bancada da 07.4).
    Device,
    /// Dev com `ALLOY_VATA_READ=helper`: leitura e escrita só pelo auxiliar
    /// `setgid alloy-hid`. Nunca recai para o acesso direto.
    Helper,
    /// Dev com `ALLOY_VATA_READ=bench-fixture`: transporte falso explícito.
    BenchFixture,
}

/// Unidade, geração USB e geração HID de uma leitura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadKey {
    pub id: DeviceId,
    pub generation: u32,
    pub hid_generation: u32,
}

/// Resultado do leitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Read(Result<RawLighting, ReadFailure>),
    /// Leitura pelo auxiliar, com o token da unidade que ele verificou.
    Fetched {
        raw: RawLighting,
        unit: String,
    },
    /// O auxiliar recusou antes de abrir o nó.
    Refused(Refusal),
    InUse(Option<alloy_core::safety::ReleaseChannel>),
    SafetyUnavailable,
    /// A conexão está bloqueada por uma escrita não confirmada.
    Quarantined,
}

/// Intenção validada, pronta para o escritor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyJob {
    pub key: ReadKey,
    pub intent: Intent,
    pub change: Change,
    /// Digest do snapshot em que a intenção se baseou.
    pub state: String,
    /// Token da unidade verificado pelo auxiliar (ausente no transporte falso).
    pub unit: Option<String>,
    /// Bytes do snapshot, para o registro de recuperação.
    pub before: RawLighting,
}

/// Resultado do escritor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub result: WriteResult,
    /// Releitura feita na mesma operação.
    pub after: Option<(RawLighting, Option<String>)>,
    /// O bloqueio durável da conexão foi mantido.
    pub quarantined: bool,
}

/// Uma unidade reconhecida no inventário, com a evidência passiva do scanner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub id: DeviceId,
    pub generation: u32,
    pub hid_generation: Option<u32>,
    pub connected: bool,
    pub unit: IdentityVerdict,
    pub revision: Option<u16>,
    pub interface: Option<u8>,
    pub collection: bool,
    pub fingerprint: bool,
    pub port: Option<String>,
    pub accessible: bool,
}

struct Unit {
    observation: Observation,
    identity: VataIdentity,
    read: ReadState,
    revision: u32,
    /// Bytes do snapshot confirmado e o token do auxiliar.
    raw: Option<(RawLighting, Option<String>)>,
    pending: Option<Intent>,
    last: Option<WriteResult>,
}

impl Unit {
    fn new(
        observation: Observation,
        identity: VataIdentity,
        read: ReadState,
        revision: u32,
    ) -> Self {
        Self {
            observation,
            identity,
            read,
            revision,
            raw: None,
            pending: None,
            last: None,
        }
    }
}

#[derive(Default)]
pub struct VataBoard {
    mode: ReadMode,
    write: bool,
    units: Vec<Unit>,
    sequence: u32,
    /// Último brilho positivo confirmado do slot 0 num modo onde zero apaga
    /// (`control::restore_reference`). O firmware guarda um brilho por slot,
    /// preservado na troca de efeito, por isso a referência também é por slot.
    /// Fica no Alloy, separada do estado real, e sobrevive à reconexão e ao
    /// reinício. A unidade não tem número de série, e o auxiliar só aceita uma
    /// unidade.
    restore: Option<u8>,
    restore_file: Option<PathBuf>,
    originals: Originals,
}

/// Paleta por tecla de antes da primeira gravação pelo Alloy (REF-082). Nunca é
/// substituída: é o que "Restaurar cores originais" devolve.
#[derive(Default)]
struct Originals {
    palette: Option<Vec<u8>>,
    file: Option<PathBuf>,
}

/// Arquivo das cores originais, no diretório de dados do canal.
pub const KEYS_FILE: &str = "vata-keys-original.json";

#[derive(Serialize, Deserialize)]
struct KeysFile {
    version: u8,
    palette: Vec<u8>,
}

impl Originals {
    fn load(file: PathBuf) -> Self {
        Self {
            palette: Self::read(&file).ok().flatten(),
            file: Some(file),
        }
    }

    /// `Ok(None)`: ainda não existe. Um arquivo ilegível é erro, para nunca ser
    /// trocado por cores que já não são as originais.
    fn read(file: &Path) -> io::Result<Option<Vec<u8>>> {
        let bytes = match std::fs::read(file) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        serde_json::from_slice::<KeysFile>(&bytes)
            .ok()
            .filter(|file| file.version == 1 && file.palette.len() == PALETTE_BYTES)
            .map(|file| Some(file.palette))
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    /// Guarda a paleta lida, se for a primeira, antes de qualquer envio.
    fn keep(&mut self, palette: &[u8]) -> io::Result<()> {
        if self.palette.is_some() {
            return Ok(());
        }
        if let Some(file) = &self.file {
            if let Some(kept) = Self::read(file)? {
                self.palette = Some(kept);
                return Ok(());
            }
            let dir = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
            std::fs::create_dir_all(dir)?;
            let temporary = file.with_extension("json.tmp");
            let mut output = std::fs::File::create(&temporary)?;
            serde_json::to_writer(
                &mut output,
                &KeysFile {
                    version: 1,
                    palette: palette.to_vec(),
                },
            )?;
            output.sync_all()?;
            std::fs::rename(&temporary, file)?;
            std::fs::File::open(dir)?.sync_all()?;
        }
        self.palette = Some(palette.to_vec());
        Ok(())
    }
}

/// Arquivo da referência de restauração, no diretório de dados do canal.
pub const RESTORE_FILE: &str = "vata-restore.json";

/// Versão 2: um nível por slot. A versão 1 guardava `(efeito, brilho)` em
/// ordem de confirmação; a migração adota o último.
#[derive(Serialize, Deserialize)]
struct RestoreFile {
    version: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    level: Option<u8>,
    #[serde(default, skip_serializing)]
    levels: Vec<(u8, u8)>,
}

/// Lê a referência guardada; arquivo ausente ou inválido não tem referência.
fn load_restore(path: &Path) -> Option<u8> {
    let file = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<RestoreFile>(&bytes).ok())?;
    match file.version {
        1 => file.levels.last().map(|(_, value)| *value),
        2 => file.level,
        _ => None,
    }
    .filter(|value| *value > 0)
}

/// Grava em arquivo temporário e renomeia; falha só perde a referência.
fn store_restore(path: &Path, level: u8) {
    let Ok(bytes) = serde_json::to_vec(&RestoreFile {
        version: 2,
        level: Some(level),
        levels: Vec::new(),
    }) else {
        return;
    };
    let temporary = path.with_extension("json.tmp");
    let written = path
        .parent()
        .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
        && std::fs::write(&temporary, bytes).is_ok()
        && std::fs::rename(&temporary, path).is_ok();
    if !written {
        let _ = std::fs::remove_file(&temporary);
    }
}

impl VataBoard {
    pub fn new(mode: ReadMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    /// Habilita as escritas (`capabilities::Grants::vata_write`).
    pub fn with_writes(mut self, enabled: bool) -> Self {
        self.write = enabled && matches!(self.mode, ReadMode::Helper | ReadMode::BenchFixture);
        self
    }

    /// Guarda a referência no arquivo indicado e carrega a anterior.
    pub fn with_restore_file(mut self, path: Option<PathBuf>) -> Self {
        self.restore = path.as_deref().and_then(load_restore);
        self.restore_file = path;
        self
    }

    /// Guarda as cores originais das teclas no arquivo indicado. O teclado
    /// falso as mantém só em memória: não são de teclado nenhum.
    pub fn with_keys_file(mut self, path: Option<PathBuf>) -> Self {
        if let Some(path) = path.filter(|_| self.mode == ReadMode::Helper) {
            self.originals = Originals::load(path);
        }
        self
    }

    fn remember(&mut self, raw: &RawLighting) {
        let Some(value) = control::restore_reference(raw) else {
            return;
        };
        if self.restore == Some(value) {
            return;
        }
        self.restore = Some(value);
        if let Some(path) = &self.restore_file {
            store_restore(path, value);
        }
    }

    fn next(&mut self) -> u32 {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        self.sequence
    }

    /// No modo `BenchFixture` nenhum nó é aberto, então a falta de ACL não
    /// impede a demonstração da leitura; a identidade continua obrigatória.
    fn permits(&self, verdict: IdentityVerdict) -> bool {
        // O transporte falso não abre o nó, e o auxiliar tem o seu próprio
        // acesso: o usuário não precisa (nem deve) ter acesso ao nó.
        verdict.permits_protocol()
            || (matches!(self.mode, ReadMode::BenchFixture | ReadMode::Helper)
                && verdict == IdentityVerdict::AccessUnavailable)
    }

    fn base_state(&self, verdict: IdentityVerdict) -> ReadState {
        if self.mode == ReadMode::Disabled {
            ReadState::Disabled
        } else if self.permits(verdict) {
            ReadState::Idle
        } else {
            ReadState::Blocked
        }
    }

    /// Atualiza a identidade das unidades. Devolve as unidades cuja leitura
    /// ficou obsoleta por reconexão ou troca do nó HID e que podem ser relidas.
    pub fn observe(&mut self, observations: Vec<Observation>) -> Vec<ReadKey> {
        let compatible = observations
            .iter()
            .filter(|unit| unit.connected && unit.unit == IdentityVerdict::Compatible)
            .count();
        let mut previous = std::mem::take(&mut self.units);
        let mut reread = Vec::new();
        for observation in observations {
            let verdict = identity::resolve(
                observation.unit,
                observation.connected,
                compatible,
                observation.accessible,
            );
            let identity = VataIdentity {
                verdict,
                usb_id: super::catalog::Candidate::Vata.usb_id(),
                revision: observation.revision.map(identity::format_revision),
                interface: observation.interface,
                collection: observation.collection.then(|| {
                    format!(
                        "{:04x}:{:04x}",
                        identity::VENDOR_USAGE_PAGE,
                        identity::VENDOR_USAGE
                    )
                }),
                fingerprint_matches: observation.fingerprint,
                port: observation.port.clone().filter(|_| observation.connected),
            };
            let kept = previous
                .iter()
                .position(|unit| {
                    unit.observation.id == observation.id
                        && unit.observation.generation == observation.generation
                })
                .map(|index| previous.swap_remove(index));
            let unit = match kept {
                Some(mut unit) => {
                    let same_node = unit.observation.hid_generation == observation.hid_generation;
                    let still_permitted = self.permits(verdict);
                    if !same_node || !still_permitted {
                        let was_read =
                            !matches!(unit.read, ReadState::Disabled | ReadState::Blocked);
                        unit.read = self.base_state(verdict);
                        unit.raw = None;
                        unit.pending = None;
                        if was_read
                            && still_permitted
                            && let Some(hid_generation) = observation.hid_generation
                        {
                            reread.push(ReadKey {
                                id: observation.id.clone(),
                                generation: observation.generation,
                                hid_generation,
                            });
                        }
                    }
                    if unit.identity != identity || unit.observation != observation || !same_node {
                        unit.revision = self.next();
                    }
                    unit.identity = identity;
                    unit.observation = observation;
                    unit
                }
                None => {
                    let read = self.base_state(verdict);
                    let revision = self.next();
                    Unit::new(observation, identity, read, revision)
                }
            };
            self.units.push(unit);
        }
        reread
    }

    pub fn state(&self, id: &DeviceId, generation: u32) -> Option<VataState> {
        self.units
            .iter()
            .find(|unit| unit.observation.id == *id && unit.observation.generation == generation)
            .map(|unit| VataState {
                id: unit.observation.id.clone(),
                generation: unit.observation.generation,
                revision: unit.revision,
                identity: unit.identity.clone(),
                read: unit.read.clone(),
                write: WriteState {
                    enabled: self.write,
                    access: unit
                        .raw
                        .as_ref()
                        .filter(|_| {
                            self.write
                                && unit.pending.is_none()
                                && matches!(unit.read, ReadState::Confirmed { .. })
                        })
                        .and_then(|(raw, _)| control::access(raw, self.restore)),
                    pending: unit.pending,
                    last: unit.last,
                    original_keys: self.originals.palette.as_deref().and_then(KeyColors::of),
                },
            })
    }

    /// Pede uma leitura. Recusa sem capacidade, sem identidade compatível ou
    /// sem conexão; enquanto uma leitura está em curso, não enfileira outra.
    pub fn request(&mut self, id: &DeviceId, generation: u32) -> Option<ReadKey> {
        if self.mode == ReadMode::Disabled {
            return None;
        }
        let index = self.units.iter().position(|unit| {
            unit.observation.id == *id && unit.observation.generation == generation
        })?;
        let verdict = self.units[index].identity.verdict;
        let hid_generation = self.units[index].observation.hid_generation?;
        if !self.permits(verdict)
            || !self.units[index].observation.connected
            || self.units[index].read == ReadState::Reading
            || self.units[index].pending.is_some()
        {
            return None;
        }
        let revision = self.next();
        let unit = &mut self.units[index];
        unit.read = ReadState::Reading;
        unit.revision = revision;
        Some(ReadKey {
            id: id.clone(),
            generation,
            hid_generation,
        })
    }

    /// Publica o resultado do leitor, se a leitura ainda corresponde à unidade,
    /// à geração USB e à geração HID atuais. Devolve se algo mudou.
    pub fn complete(&mut self, key: &ReadKey, outcome: Outcome) -> bool {
        let origin = match self.mode {
            ReadMode::Disabled => return false,
            ReadMode::Device | ReadMode::Helper => ReadingOrigin::Device,
            ReadMode::BenchFixture => ReadingOrigin::BenchFixture,
        };
        let Some(index) = self.units.iter().position(|unit| {
            unit.observation.id == key.id
                && unit.observation.generation == key.generation
                && unit.observation.hid_generation == Some(key.hid_generation)
                && unit.observation.connected
        }) else {
            return false;
        };
        if !self.permits(self.units[index].identity.verdict) {
            return false;
        }
        let revision = self.next();
        let (fetched, failure) = match outcome {
            Outcome::Read(Ok(raw)) => (Some((raw, None)), ReadState::Idle),
            Outcome::Fetched { raw, unit } => (Some((raw, Some(unit))), ReadState::Idle),
            Outcome::Read(Err(reason)) => (None, ReadState::Failed { reason }),
            Outcome::Refused(reason) => (None, ReadState::Refused { reason }),
            Outcome::InUse(channel) => (None, ReadState::InUse { channel }),
            Outcome::SafetyUnavailable => (None, ReadState::SafetyUnavailable),
            Outcome::Quarantined => (None, ReadState::Quarantined),
        };
        if let Some((raw, _)) = &fetched {
            self.remember(raw);
        }
        let unit = &mut self.units[index];
        unit.read = match fetched {
            Some((raw, token)) => {
                let state = ReadState::Confirmed {
                    snapshot: LightingSnapshot {
                        hid_generation: key.hid_generation,
                        revision,
                        origin,
                        reading: interpret(&raw),
                    },
                };
                unit.raw = Some((raw, token));
                state
            }
            None => {
                unit.raw = None;
                failure
            }
        };
        unit.revision = revision;
        true
    }

    /// Valida uma intenção da interface contra o snapshot em que se baseou.
    /// Nada é enviado aqui: o escritor repete a validação no estado lido.
    pub fn prepare(
        &mut self,
        id: &DeviceId,
        generation: u32,
        revision: u32,
        intent: Intent,
    ) -> Result<ApplyJob, Refusal> {
        if !self.write {
            return Err(Refusal::NotPermitted);
        }
        let index = self
            .units
            .iter()
            .position(|unit| {
                unit.observation.id == *id
                    && unit.observation.generation == generation
                    && unit.observation.connected
            })
            .ok_or(Refusal::Stale)?;
        let unit = &self.units[index];
        if unit.pending.is_some() {
            return Err(Refusal::Pending);
        }
        if unit.read == ReadState::Quarantined {
            return Err(Refusal::Quarantined);
        }
        let ReadState::Confirmed { snapshot } = &unit.read else {
            return Err(Refusal::Stale);
        };
        let hid_generation = unit.observation.hid_generation.ok_or(Refusal::Stale)?;
        if snapshot.revision != revision || snapshot.hid_generation != hid_generation {
            return Err(Refusal::Stale);
        }
        let (raw, token) = unit.raw.as_ref().ok_or(Refusal::Stale)?;
        let change = control::resolve(intent, raw, self.restore)?;
        if let (Change::Keys { .. }, Some(palette)) = (change, &raw.keys)
            && let Err(error) = self.originals.keep(palette)
        {
            eprintln!("Cores originais do VATA não guardadas: {error}");
            return Err(Refusal::Record);
        }
        let job = ApplyJob {
            key: ReadKey {
                id: id.clone(),
                generation,
                hid_generation,
            },
            intent,
            change,
            state: state_digest(raw),
            unit: token.clone(),
            before: raw.clone(),
        };
        let next = self.next();
        let unit = &mut self.units[index];
        unit.pending = Some(intent);
        unit.revision = next;
        Ok(job)
    }

    /// Registra a recusa de uma intenção que não chegou ao escritor.
    pub fn refuse(&mut self, id: &DeviceId, generation: u32, intent: Intent, reason: Refusal) {
        let next = self.next();
        if let Some(unit) = self
            .units
            .iter_mut()
            .find(|unit| unit.observation.id == *id && unit.observation.generation == generation)
        {
            unit.last = Some(WriteResult::Refused { intent, reason });
            unit.revision = next;
        }
    }

    /// Publica o resultado do escritor. Devolve se algo mudou e, quando o
    /// snapshot ficou obsoleto sem releitura, a leitura a pedir.
    pub fn applied(&mut self, key: &ReadKey, applied: Applied) -> (bool, Option<ReadKey>) {
        let origin = match self.mode {
            ReadMode::BenchFixture => ReadingOrigin::BenchFixture,
            _ => ReadingOrigin::Device,
        };
        let Some(index) = self.units.iter().position(|unit| {
            unit.observation.id == key.id
                && unit.observation.generation == key.generation
                && unit.observation.hid_generation == Some(key.hid_generation)
        }) else {
            return (false, None);
        };
        if let Some((raw, _)) = &applied.after {
            self.remember(raw);
        }
        let revision = self.next();
        let unit = &mut self.units[index];
        unit.pending = None;
        unit.last = Some(applied.result);
        unit.revision = revision;
        let mut reread = None;
        if applied.quarantined {
            unit.read = ReadState::Quarantined;
            unit.raw = None;
        } else if let Some((raw, token)) = applied.after {
            unit.read = ReadState::Confirmed {
                snapshot: LightingSnapshot {
                    hid_generation: key.hid_generation,
                    revision,
                    origin,
                    reading: interpret(&raw),
                },
            };
            unit.raw = Some((raw, token));
        } else if matches!(
            applied.result,
            WriteResult::Refused {
                reason: Refusal::Stale | Refusal::Unreadable,
                ..
            }
        ) && unit.observation.connected
        {
            // O teclado mudou fora do Alloy: só a releitura, nunca a escrita.
            unit.read = ReadState::Reading;
            unit.raw = None;
            reread = Some(key.clone());
        }
        (true, reread)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::vata::{
        protocol::Slot,
        reading::{EffectReading, LevelReading},
    };

    fn id(key: &str) -> DeviceId {
        DeviceId::from_verified_key(key).unwrap()
    }

    fn unit(key: &str, generation: u32, hid: u32) -> Observation {
        Observation {
            id: id(key),
            generation,
            hid_generation: Some(hid),
            connected: true,
            unit: IdentityVerdict::Compatible,
            revision: Some(0x0105),
            interface: Some(1),
            collection: true,
            fingerprint: true,
            port: Some("pci-0000:0b:00.3-usb-0:4".into()),
            accessible: true,
        }
    }

    fn raw(mode: u8) -> RawLighting {
        let mut record = vec![0u8; 42];
        record[..8].copy_from_slice(&[mode, 5, 3, 0xff, 0, 0xff, 0, 0]);
        RawLighting {
            info: vec![0; 44],
            active_slot: Slot::new(0).unwrap(),
            records: [record.clone(), record.clone(), record],
            keys: None,
        }
    }

    fn confirmed(board: &VataBoard, key: &str, generation: u32) -> Option<LightingSnapshot> {
        match board.state(&id(key), generation)?.read {
            ReadState::Confirmed { snapshot } => Some(snapshot),
            _ => None,
        }
    }

    #[test]
    fn identity_exposes_the_observed_metadata() {
        let mut board = VataBoard::new(ReadMode::Device);
        board.observe(vec![unit("vata", 1, 1)]);
        let state = board.state(&id("vata"), 1).unwrap();
        assert_eq!(state.identity.verdict, IdentityVerdict::Compatible);
        assert_eq!(state.identity.usb_id, "0c45:5004");
        assert_eq!(state.identity.revision.as_deref(), Some("1.05"));
        assert_eq!(state.identity.interface, Some(1));
        assert_eq!(state.identity.collection.as_deref(), Some("ff1c:0092"));
        assert!(state.identity.fingerprint_matches);
        assert_eq!(
            state.identity.port.as_deref(),
            Some("pci-0000:0b:00.3-usb-0:4")
        );
        assert!(board.state(&id("vata"), 2).is_none());
    }

    #[test]
    fn without_the_capability_nothing_is_requested_or_published() {
        let mut board = VataBoard::new(ReadMode::Disabled);
        board.observe(vec![unit("vata", 1, 1)]);
        assert_eq!(
            board.state(&id("vata"), 1).unwrap().read,
            ReadState::Disabled
        );
        assert_eq!(board.request(&id("vata"), 1), None);
        let key = ReadKey {
            id: id("vata"),
            generation: 1,
            hid_generation: 1,
        };
        assert!(!board.complete(&key, Outcome::Read(Ok(raw(4)))));
        assert_eq!(
            board.state(&id("vata"), 1).unwrap().read,
            ReadState::Disabled
        );
    }

    #[test]
    fn ambiguous_inaccessible_or_disconnected_units_are_never_read() {
        let mut board = VataBoard::new(ReadMode::Device);
        board.observe(vec![unit("a", 1, 1), unit("b", 2, 2)]);
        for key in ["a", "b"] {
            let generation = if key == "a" { 1 } else { 2 };
            let state = board.state(&id(key), generation).unwrap();
            assert_eq!(state.identity.verdict, IdentityVerdict::Ambiguous);
            assert_eq!(state.read, ReadState::Blocked);
            assert_eq!(board.request(&id(key), generation), None);
        }

        let mut locked = unit("c", 3, 3);
        locked.accessible = false;
        board.observe(vec![locked.clone()]);
        assert_eq!(
            board.state(&id("c"), 3).unwrap().identity.verdict,
            IdentityVerdict::AccessUnavailable
        );
        assert_eq!(board.request(&id("c"), 3), None);

        let mut gone = unit("c", 3, 3);
        gone.connected = false;
        gone.hid_generation = None;
        board.observe(vec![gone]);
        let state = board.state(&id("c"), 3).unwrap();
        assert_eq!(state.identity.verdict, IdentityVerdict::Disconnected);
        assert_eq!(state.identity.port, None);
        assert_eq!(board.request(&id("c"), 3), None);
    }

    #[test]
    fn a_confirmed_reading_carries_identity_generation_and_revision() {
        let mut board = VataBoard::new(ReadMode::Device);
        board.observe(vec![unit("vata", 1, 7)]);
        let key = board.request(&id("vata"), 1).unwrap();
        assert_eq!(key.hid_generation, 7);
        assert_eq!(
            board.state(&id("vata"), 1).unwrap().read,
            ReadState::Reading
        );
        // Uma segunda leitura não é enfileirada enquanto a primeira está em voo.
        assert_eq!(board.request(&id("vata"), 1), None);
        assert!(board.complete(&key, Outcome::Read(Ok(raw(4)))));
        let snapshot = confirmed(&board, "vata", 1).unwrap();
        assert_eq!(snapshot.hid_generation, 7);
        assert_eq!(snapshot.origin, ReadingOrigin::Device);
        assert_eq!(snapshot.reading.effect, EffectReading::Known { id: 4 });
        assert_eq!(
            snapshot.reading.brightness.value,
            LevelReading::Level { value: 5 }
        );
        let revision = board.state(&id("vata"), 1).unwrap().revision;
        assert_eq!(snapshot.revision, revision);
        // Uma nova leitura produz outra revisão.
        let again = board.request(&id("vata"), 1).unwrap();
        board.complete(&again, Outcome::Read(Ok(raw(6))));
        assert!(confirmed(&board, "vata", 1).unwrap().revision > revision);
    }

    #[test]
    fn stale_results_are_dropped_and_reconnection_invalidates_the_snapshot() {
        let mut board = VataBoard::new(ReadMode::Device);
        board.observe(vec![unit("vata", 1, 1)]);
        let key = board.request(&id("vata"), 1).unwrap();
        // O nó HID mudou durante a leitura: o resultado antigo é ignorado.
        let reread = board.observe(vec![unit("vata", 1, 2)]);
        assert_eq!(reread.len(), 1);
        assert_eq!(reread[0].hid_generation, 2);
        assert!(!board.complete(&key, Outcome::Read(Ok(raw(4)))));
        assert!(confirmed(&board, "vata", 1).is_none());

        let key = board.request(&id("vata"), 1).unwrap();
        board.complete(&key, Outcome::Read(Ok(raw(4))));
        assert!(confirmed(&board, "vata", 1).is_some());
        // Reconexão: nova geração USB, nova sessão, sem snapshot herdado.
        board.observe(vec![unit("vata", 5, 5)]);
        assert!(board.state(&id("vata"), 1).is_none());
        assert_eq!(board.state(&id("vata"), 5).unwrap().read, ReadState::Idle);
        // Desconexão: o snapshot é descartado e não há releitura.
        let key = board.request(&id("vata"), 5).unwrap();
        board.complete(&key, Outcome::Read(Ok(raw(4))));
        let mut gone = unit("vata", 5, 5);
        gone.connected = false;
        gone.hid_generation = None;
        assert!(board.observe(vec![gone]).is_empty());
        assert_eq!(
            board.state(&id("vata"), 5).unwrap().read,
            ReadState::Blocked
        );
    }

    #[test]
    fn failures_refusals_and_timeouts_are_published_without_values() {
        let mut board = VataBoard::new(ReadMode::Device);
        board.observe(vec![unit("vata", 1, 1)]);
        for (outcome, expected) in [
            (
                Outcome::Read(Err(ReadFailure::Timeout)),
                ReadState::Failed {
                    reason: ReadFailure::Timeout,
                },
            ),
            (
                Outcome::Read(Err(ReadFailure::PermissionDenied)),
                ReadState::Failed {
                    reason: ReadFailure::PermissionDenied,
                },
            ),
            (
                Outcome::InUse(Some(alloy_core::safety::ReleaseChannel::Stable)),
                ReadState::InUse {
                    channel: Some(alloy_core::safety::ReleaseChannel::Stable),
                },
            ),
            (Outcome::SafetyUnavailable, ReadState::SafetyUnavailable),
        ] {
            let key = board.request(&id("vata"), 1).unwrap();
            assert!(board.complete(&key, outcome));
            assert_eq!(board.state(&id("vata"), 1).unwrap().read, expected);
        }
    }

    #[test]
    fn the_bench_fixture_is_labelled_and_still_requires_identity() {
        let mut board = VataBoard::new(ReadMode::BenchFixture);
        let mut locked = unit("vata", 1, 1);
        locked.accessible = false;
        board.observe(vec![locked]);
        let key = board.request(&id("vata"), 1).unwrap();
        board.complete(&key, Outcome::Read(Ok(raw(4))));
        assert_eq!(
            confirmed(&board, "vata", 1).unwrap().origin,
            ReadingOrigin::BenchFixture
        );
        let mut foreign = unit("other", 2, 2);
        foreign.unit = IdentityVerdict::IncompatibleDescriptor;
        board.observe(vec![foreign]);
        assert_eq!(board.request(&id("other"), 2), None);
        assert_eq!(
            board.state(&id("other"), 2).unwrap().read,
            ReadState::Blocked
        );
    }

    fn writable(mode: u8) -> (VataBoard, u32) {
        let mut board = VataBoard::new(ReadMode::Helper).with_writes(true);
        board.observe(vec![unit("vata", 1, 1)]);
        let key = board.request(&id("vata"), 1).unwrap();
        board.complete(
            &key,
            Outcome::Fetched {
                raw: raw(mode),
                unit: "b3d5:3-2:241:0".into(),
            },
        );
        let revision = confirmed(&board, "vata", 1).unwrap().revision;
        (board, revision)
    }

    fn applied(job: &ApplyJob, result: WriteResult, after: Option<RawLighting>) -> Applied {
        Applied {
            result,
            after: after.map(|raw| (raw, job.unit.clone())),
            quarantined: matches!(result, WriteResult::Unconfirmed { .. }),
        }
    }

    #[test]
    fn writes_exist_only_with_the_helper_or_the_fixture_and_the_opt_in() {
        let (board, _) = writable(4);
        let write = board.state(&id("vata"), 1).unwrap().write;
        assert!(write.enabled);
        let access = write.access.unwrap();
        assert_eq!(access.brightness, [1, 2, 3, 4, 5]);
        // O acesso direto de bancada da 07.4 nunca escreve.
        let device = VataBoard::new(ReadMode::Device).with_writes(true);
        assert!(!device.write);
        let mut read_only = VataBoard::new(ReadMode::Helper);
        read_only.observe(vec![unit("vata", 1, 1)]);
        assert_eq!(
            read_only.prepare(&id("vata"), 1, 0, Intent::Brightness { value: 4 }),
            Err(Refusal::NotPermitted)
        );
        assert_eq!(read_only.state(&id("vata"), 1).unwrap().write.access, None);
    }

    #[test]
    fn an_intent_needs_the_current_confirmed_snapshot_and_one_at_a_time() {
        let (mut board, revision) = writable(4);
        let vata = id("vata");
        assert_eq!(
            board.prepare(&vata, 1, revision + 1, Intent::Brightness { value: 4 }),
            Err(Refusal::Stale)
        );
        assert_eq!(
            board.prepare(&vata, 2, revision, Intent::Brightness { value: 4 }),
            Err(Refusal::Stale)
        );
        assert_eq!(
            board.prepare(&vata, 1, revision, Intent::Brightness { value: 6 }),
            Err(Refusal::OutOfDomain)
        );
        let job = board
            .prepare(&vata, 1, revision, Intent::Brightness { value: 4 })
            .unwrap();
        assert_eq!(job.unit.as_deref(), Some("b3d5:3-2:241:0"));
        assert_eq!(job.state, state_digest(&raw(4)));
        let state = board.state(&vata, 1).unwrap();
        assert_eq!(state.write.pending, Some(Intent::Brightness { value: 4 }));
        assert_eq!(
            state.write.access, None,
            "sem controles durante a transação"
        );
        // Nem outra intenção nem uma leitura começam com uma pendente.
        assert_eq!(
            board.prepare(&vata, 1, revision, Intent::Speed { value: 4 }),
            Err(Refusal::Pending)
        );
        assert_eq!(board.request(&vata, 1), None);
        let mut after = raw(4);
        after.records[0][1] = 4;
        let result = WriteResult::Confirmed { intent: job.intent };
        assert_eq!(
            board.applied(&job.key, applied(&job, result, Some(after))),
            (true, None)
        );
        let snapshot = confirmed(&board, "vata", 1).unwrap();
        assert_eq!(
            snapshot.reading.brightness.value,
            LevelReading::Level { value: 4 }
        );
        let state = board.state(&vata, 1).unwrap();
        assert_eq!(state.write.last, Some(result));
        assert_eq!(state.write.pending, None);
    }

    #[test]
    fn the_original_key_colors_are_kept_before_the_first_write_and_never_replaced() {
        use alloy_core::vata::keys::sample;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("novo").join(KEYS_FILE);
        let vata = id("vata");
        let painted = |byte: u8| {
            let mut raw = raw(20);
            raw.keys = Some(vec![byte; PALETTE_BYTES]);
            raw
        };
        let open = |byte: u8, mode| {
            let mut board = VataBoard::new(mode)
                .with_writes(true)
                .with_keys_file(Some(file.clone()));
            board.observe(vec![unit("vata", 1, 1)]);
            let key = board.request(&vata, 1).unwrap();
            board.complete(
                &key,
                Outcome::Fetched {
                    raw: painted(byte),
                    unit: "b3d5:3-2:241:0".into(),
                },
            );
            let revision = confirmed(&board, "vata", 1).unwrap().revision;
            (board, revision)
        };
        let intent = Intent::Keys { colors: sample() };
        let original = |board: &VataBoard| board.state(&vata, 1).unwrap().write.original_keys;
        let colors = |byte| KeyColors::of(&[byte; PALETTE_BYTES]);

        // O teclado falso não escreve arquivo.
        let (mut fixture, revision) = open(9, ReadMode::BenchFixture);
        fixture.prepare(&vata, 1, revision, intent).unwrap();
        assert_eq!(original(&fixture), colors(9));
        assert!(!file.exists());

        let (mut board, revision) = open(1, ReadMode::Helper);
        assert!(board.state(&vata, 1).unwrap().write.access.unwrap().keys);
        assert_eq!(original(&board), None);
        assert!(!file.exists(), "só ler não guarda nada");
        let job = board.prepare(&vata, 1, revision, intent).unwrap();
        assert!(
            file.exists(),
            "guardadas antes de o escritor receber o pedido"
        );
        assert_eq!(job.before.keys, Some(vec![1; PALETTE_BYTES]));
        assert_eq!(original(&board), colors(1));

        // Outra sessão, com outras cores no teclado: valem as primeiras.
        let (mut later, revision) = open(2, ReadMode::Helper);
        assert_eq!(original(&later), colors(1));
        later.prepare(&vata, 1, revision, intent).unwrap();
        assert_eq!(original(&later), colors(1));

        // Arquivo ilegível: recusa sem enviar e sem apagar o arquivo.
        std::fs::write(&file, b"{").unwrap();
        let (mut broken, revision) = open(2, ReadMode::Helper);
        assert_eq!(original(&broken), None);
        assert_eq!(
            broken.prepare(&vata, 1, revision, intent),
            Err(Refusal::Record)
        );
        assert_eq!(std::fs::read(&file).unwrap(), b"{");
        // As outras alterações não dependem dele.
        assert!(
            broken
                .prepare(&vata, 1, revision, Intent::Brightness { value: 4 })
                .is_ok()
        );
    }

    #[test]
    fn a_refusal_for_a_changed_keyboard_rereads_and_never_rewrites() {
        let (mut board, revision) = writable(4);
        let job = board
            .prepare(&id("vata"), 1, revision, Intent::Speed { value: 4 })
            .unwrap();
        let result = WriteResult::Refused {
            intent: job.intent,
            reason: Refusal::Stale,
        };
        let (_, reread) = board.applied(&job.key, applied(&job, result, None));
        assert_eq!(reread, Some(job.key.clone()));
        let state = board.state(&id("vata"), 1).unwrap();
        assert_eq!(state.read, ReadState::Reading);
        assert_eq!(state.write.last, Some(result));
    }

    #[test]
    fn an_unconfirmed_write_quarantines_until_a_new_connection() {
        let (mut board, revision) = writable(4);
        let vata = id("vata");
        let job = board
            .prepare(&vata, 1, revision, Intent::Lighting { on: false })
            .unwrap();
        let result = WriteResult::Unconfirmed {
            intent: job.intent,
            fault: alloy_core::vata::writing::Fault::Readback,
        };
        board.applied(&job.key, applied(&job, result, None));
        assert_eq!(board.state(&vata, 1).unwrap().read, ReadState::Quarantined);
        assert_eq!(
            board.prepare(&vata, 1, revision, Intent::Brightness { value: 5 }),
            Err(Refusal::Quarantined)
        );
        // A reconexão volta a ler, nunca reaplica a intenção.
        let reread = board.observe(vec![unit("vata", 2, 2)]);
        assert!(reread.is_empty() || reread.iter().all(|key| key.generation == 2));
        let state = board.state(&vata, 2).unwrap();
        assert_eq!(state.write.pending, None);
        assert_eq!(state.read, ReadState::Idle);
    }

    #[test]
    fn the_toggle_restores_the_last_positive_level_of_the_unit() {
        let (mut board, revision) = writable(4);
        let vata = id("vata");
        let off = board
            .prepare(&vata, 1, revision, Intent::Lighting { on: false })
            .unwrap();
        assert_eq!(off.change, Change::Brightness { value: 0 });
        let mut dark = raw(4);
        dark.records[0][1] = 0;
        let result = WriteResult::Confirmed { intent: off.intent };
        board.applied(&off.key, applied(&off, result, Some(dark.clone())));
        let toggle = board
            .state(&vata, 1)
            .unwrap()
            .write
            .access
            .unwrap()
            .toggle
            .unwrap();
        assert!(!toggle.lit);
        assert_eq!(toggle.restore, Some(5));
        // Reconexão: a referência fica no Alloy, separada do estado lido.
        board.observe(vec![unit("vata", 2, 2)]);
        let key = board.request(&vata, 2).unwrap();
        board.complete(
            &key,
            Outcome::Fetched {
                raw: dark,
                unit: "b3d6:3-2:241:0".into(),
            },
        );
        let revision = confirmed(&board, "vata", 2).unwrap().revision;
        let on = board
            .prepare(&vata, 2, revision, Intent::Lighting { on: true })
            .unwrap();
        assert_eq!(on.change, Change::Brightness { value: 5 });
        assert_eq!(on.unit.as_deref(), Some("b3d6:3-2:241:0"));
    }

    #[test]
    fn the_restore_reference_survives_a_restart_so_the_dark_lock_does_not_depend_on_it() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(RESTORE_FILE);
        let read = |board: &mut VataBoard, raw: RawLighting| {
            board.observe(vec![unit("vata", 1, 1)]);
            let key = board.request(&id("vata"), 1).unwrap();
            board.complete(
                &key,
                Outcome::Fetched {
                    raw,
                    unit: "b3d5:3-2:241:0".into(),
                },
            );
        };
        let toggle = |board: &VataBoard| {
            board
                .state(&id("vata"), 1)
                .unwrap()
                .write
                .access
                .unwrap()
                .toggle
                .unwrap()
        };
        let mut dark = raw(4);
        dark.records[0][1] = 0;
        // Sem referência guardada: o interruptor não religa.
        let mut first = VataBoard::new(ReadMode::Helper)
            .with_writes(true)
            .with_restore_file(Some(file.clone()));
        read(&mut first, dark.clone());
        assert_eq!(toggle(&first).restore, None);
        assert!(
            !first
                .state(&id("vata"), 1)
                .unwrap()
                .write
                .access
                .unwrap()
                .locked
        );
        // Um brilho positivo lido no Spectrum vira a referência e é gravado.
        let mut lit = VataBoard::new(ReadMode::Helper)
            .with_writes(true)
            .with_restore_file(Some(file.clone()));
        read(&mut lit, raw(4));
        assert!(file.exists());
        // Outro processo lê o teclado apagado: mesma referência, mesmo bloqueio.
        let mut restarted = VataBoard::new(ReadMode::Helper)
            .with_writes(true)
            .with_restore_file(Some(file.clone()));
        read(&mut restarted, dark.clone());
        assert!(!toggle(&restarted).lit);
        assert_eq!(toggle(&restarted).restore, Some(5));
        // A referência é do slot: o Sólido apagado religa no mesmo nível.
        let mut solid = raw(6);
        solid.records[0][1] = 0;
        let mut other = VataBoard::new(ReadMode::Helper)
            .with_writes(true)
            .with_restore_file(Some(file.clone()));
        read(&mut other, solid);
        assert_eq!(toggle(&other).restore, Some(5));
        // Versão 1 (por efeito, em ordem de confirmação): adota o último.
        std::fs::write(&file, br#"{"version":1,"levels":[[4,2],[6,3]]}"#).unwrap();
        let migrated = VataBoard::new(ReadMode::Helper).with_restore_file(Some(file.clone()));
        assert_eq!(migrated.restore, Some(3));
        // Arquivo corrompido ou de versão desconhecida: nenhuma referência.
        std::fs::write(&file, br#"{"version":9,"level":4}"#).unwrap();
        let future = VataBoard::new(ReadMode::Helper).with_restore_file(Some(file.clone()));
        assert_eq!(future.restore, None);
        std::fs::write(&file, b"{").unwrap();
        let broken = VataBoard::new(ReadMode::Helper).with_restore_file(Some(file));
        assert_eq!(broken.restore, None);
    }

    /// Critério de aceitação: com a iluminação apagada e bloqueada, o estado
    /// original (Sólido apagado, branco) volta byte a byte pela mesma sessão,
    /// sem reinício, outro perfil ou arquivo manipulado.
    #[test]
    fn the_original_state_is_restored_in_the_same_session_even_from_the_dark_lock() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(RESTORE_FILE);
        let vata = id("vata");
        let mut original = raw(6);
        original.records[0][..8].copy_from_slice(&[6, 0, 3, 0xff, 0, 0xff, 0xff, 0xff]);
        let mut board = VataBoard::new(ReadMode::Helper)
            .with_writes(true)
            .with_restore_file(Some(file));
        board.observe(vec![unit("vata", 1, 1)]);
        let key = board.request(&vata, 1).unwrap();
        board.complete(
            &key,
            Outcome::Fetched {
                raw: original.clone(),
                unit: "b3d7:3-3:243:1".into(),
            },
        );
        let mut current = original.clone();
        let mut step = |board: &mut VataBoard, intent: Intent| {
            let revision = confirmed(board, "vata", 1).unwrap().revision;
            let job = board.prepare(&vata, 1, revision, intent).unwrap();
            let after = alloy_core::vata::writing::plan(job.change, &current)
                .unwrap()
                .expected(&current);
            let result = WriteResult::Confirmed { intent };
            board.applied(&job.key, applied(&job, result, Some(after.clone())));
            current = after;
            board.state(&vata, 1).unwrap().write.access.unwrap()
        };
        // Sem referência: escolhe um nível; depois prepara um Spectrum apagado.
        step(&mut board, Intent::Brightness { value: 5 });
        step(&mut board, Intent::Effect { id: 4 });
        let dark = step(&mut board, Intent::Lighting { on: false });
        assert!(dark.locked);
        let revision = confirmed(&board, "vata", 1).unwrap().revision;
        assert_eq!(
            board
                .prepare(&vata, 1, revision, Intent::Effect { id: 6 })
                .unwrap_err(),
            Refusal::LightingOff
        );
        // Restauração: religar, Sólido, branco já preservado, desligar.
        step(&mut board, Intent::Lighting { on: true });
        step(&mut board, Intent::Effect { id: 6 });
        let off = step(&mut board, Intent::Lighting { on: false });
        assert!(off.locked);
        assert_eq!(current, original);
        assert_eq!(state_digest(&current), state_digest(&original));
    }

    #[test]
    fn a_helper_refusal_and_a_quarantine_are_published_without_a_snapshot() {
        let mut board = VataBoard::new(ReadMode::Helper).with_writes(true);
        board.observe(vec![unit("vata", 1, 1)]);
        let key = board.request(&id("vata"), 1).unwrap();
        board.complete(&key, Outcome::Refused(Refusal::HelperUnavailable));
        assert_eq!(
            board.state(&id("vata"), 1).unwrap().read,
            ReadState::Refused {
                reason: Refusal::HelperUnavailable
            }
        );
        let key = board.request(&id("vata"), 1).unwrap();
        board.complete(&key, Outcome::Quarantined);
        let state = board.state(&id("vata"), 1).unwrap();
        assert_eq!(state.read, ReadState::Quarantined);
        assert_eq!(state.write.access, None);
    }
}
