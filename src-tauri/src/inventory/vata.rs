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
        identity::{self, IdentityVerdict},
        reading::{
            LightingSnapshot, RawLighting, ReadFailure, ReadState, ReadingOrigin, VataIdentity,
            VataState, interpret,
        },
    },
};

/// Capacidade de leitura deste processo (`capabilities::Grants::vata_read`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReadMode {
    /// Stable, ou Dev sem `ALLOY_VATA_READ`.
    #[default]
    Disabled,
    /// Dev com `ALLOY_VATA_READ=read-only`: consultas `03`/`05` reais.
    Device,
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
    InUse(Option<alloy_core::safety::ReleaseChannel>),
    SafetyUnavailable,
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
}

#[derive(Default)]
pub struct VataBoard {
    mode: ReadMode,
    units: Vec<Unit>,
    sequence: u32,
}

impl VataBoard {
    pub fn new(mode: ReadMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    fn next(&mut self) -> u32 {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        self.sequence
    }

    /// No modo `BenchFixture` nenhum nó é aberto, então a falta de ACL não
    /// impede a demonstração da leitura; a identidade continua obrigatória.
    fn permits(&self, verdict: IdentityVerdict) -> bool {
        verdict.permits_protocol()
            || (self.mode == ReadMode::BenchFixture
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
                usb_id: format!("{:04x}:{:04x}", identity::VENDOR_ID, identity::PRODUCT_ID),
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
                None => Unit {
                    read: self.base_state(verdict),
                    revision: self.next(),
                    identity,
                    observation,
                },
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
            ReadMode::Device => ReadingOrigin::Device,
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
        let unit = &mut self.units[index];
        unit.read = match outcome {
            Outcome::Read(Ok(raw)) => ReadState::Confirmed {
                snapshot: LightingSnapshot {
                    hid_generation: key.hid_generation,
                    revision,
                    origin,
                    reading: interpret(&raw),
                },
            },
            Outcome::Read(Err(reason)) => ReadState::Failed { reason },
            Outcome::InUse(channel) => ReadState::InUse { channel },
            Outcome::SafetyUnavailable => ReadState::SafetyUnavailable,
        };
        unit.revision = revision;
        true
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
}
