//! Consultas EVision de leitura do VATA PRO (Etapa 07.4).
//!
//! Só existem três consultas: `03` (bloco de informações, slot ativo), `05`
//! (registro de iluminação de um slot) e `10` (um bloco da paleta por tecla do
//! slot 0, [`super::keys`]). O tipo [`Query`] não representa nenhum
//! outro comando, e não há construtor de relatório a partir de bytes livres:
//! comandos modificadores (`01`, `02`, `04`, `06`, `11`…) não podem ser
//! codificados por este módulo. Fonte: `diagnosticos/redragon/PROTOCOL.md`.

use super::{identity::REPORT_ID, keys};

/// Relatório de 64 bytes, contando o report ID.
pub const REPORT_SIZE: usize = 64;
/// Bloco de informações lido pelo configurador (`03`).
pub const INFO_LENGTH: u8 = 0x2c;
/// Registro de iluminação de um slot (`05`), com stride igual ao tamanho.
pub const RECORD_LENGTH: u8 = 42;
pub const SLOTS: u8 = 3;
/// Byte do payload `03` que indica o slot ativo.
pub const SLOT_BYTE: usize = 10;
const HEADER: usize = 8;

const READ_INFO: u8 = 0x03;
const READ_CONFIG: u8 = 0x05;
const READ_KEYS: u8 = 0x10;

/// Consulta de leitura permitida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Query {
    Info,
    Lighting(Slot),
    Keys(KeyBlock),
}

/// Bloco `0..BLOCKS` da paleta por tecla do slot 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyBlock(u8);

impl KeyBlock {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..keys::BLOCKS).map(Self)
    }
}

/// Slot de iluminação `0..SLOTS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot(u8);

impl Slot {
    pub fn new(slot: u8) -> Option<Self> {
        (slot < SLOTS).then_some(Self(slot))
    }

    pub fn index(self) -> u8 {
        self.0
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..SLOTS).map(Self)
    }
}

impl Query {
    pub fn command(self) -> u8 {
        match self {
            Self::Info => READ_INFO,
            Self::Lighting(_) => READ_CONFIG,
            Self::Keys(_) => READ_KEYS,
        }
    }

    pub fn length(self) -> u8 {
        match self {
            Self::Info => INFO_LENGTH,
            Self::Lighting(_) => RECORD_LENGTH,
            Self::Keys(_) => keys::BLOCK_BYTES as u8,
        }
    }

    pub fn offset(self) -> u16 {
        match self {
            Self::Info => 0,
            Self::Lighting(slot) => u16::from(RECORD_LENGTH) * u16::from(slot.0),
            Self::Keys(block) => keys::BLOCK_BYTES as u16 * u16::from(block.0),
        }
    }

    /// Pedido de 64 bytes: report ID, soma dos bytes 3–63 (LE), comando,
    /// tamanho, offset (LE), zero e cauda zerada.
    pub fn encode(self) -> [u8; REPORT_SIZE] {
        let mut request = [0u8; REPORT_SIZE];
        request[0] = REPORT_ID;
        request[3] = self.command();
        request[4] = self.length();
        request[5..7].copy_from_slice(&self.offset().to_le_bytes());
        let sum: u16 = request[3..]
            .iter()
            .fold(0u16, |sum, byte| sum.wrapping_add(u16::from(*byte)));
        request[1..3].copy_from_slice(&sum.to_le_bytes());
        request
    }
}

/// Por que uma resposta foi recusada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseError {
    /// Tamanho diferente de 64 bytes (resposta truncada ou excedente).
    Length(usize),
    ReportId(u8),
    /// Soma, comando, tamanho ou offset diferentes do pedido.
    Echo,
    /// Status diferente de zero (o configurador trata `fe`/`ff` como falha).
    Status(u8),
}

/// Payload validado de uma resposta, com exatamente `query.length()` bytes.
pub fn decode(query: Query, response: &[u8]) -> Result<Vec<u8>, ResponseError> {
    if response.len() != REPORT_SIZE {
        return Err(ResponseError::Length(response.len()));
    }
    if response[0] != REPORT_ID {
        return Err(ResponseError::ReportId(response[0]));
    }
    let request = query.encode();
    if response[1..7] != request[1..7] {
        return Err(ResponseError::Echo);
    }
    if response[7] != 0 {
        return Err(ResponseError::Status(response[7]));
    }
    let length = usize::from(query.length());
    Ok(response[HEADER..HEADER + length].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn queries_match_the_documented_vectors() {
        // PROTOCOL.md: "Consultar os 42 bytes do slot 0".
        assert_eq!(
            hex(&Query::Lighting(Slot(0)).encode()[..8]),
            "04 2f 00 05 2a 00 00 00"
        );
        let slot1 = Query::Lighting(Slot(1)).encode();
        assert_eq!(hex(&slot1[..8]), "04 59 00 05 2a 2a 00 00");
        let slot2 = Query::Lighting(Slot(2)).encode();
        assert_eq!(hex(&slot2[..8]), "04 83 00 05 2a 54 00 00");
        assert_eq!(hex(&Query::Info.encode()[..8]), "04 2f 00 03 2c 00 00 00");
        for query in [Query::Info, Query::Lighting(Slot(2))] {
            let request = query.encode();
            assert_eq!(request.len(), REPORT_SIZE);
            assert!(request[8..].iter().all(|byte| *byte == 0));
        }
    }

    #[test]
    fn only_read_commands_can_be_encoded() {
        let queries = std::iter::once(Query::Info)
            .chain(Slot::all().map(Query::Lighting))
            .chain(KeyBlock::all().map(Query::Keys));
        for query in queries {
            assert!(matches!(query.encode()[3], 0x03 | 0x05 | 0x10), "{query:?}");
        }
        assert_eq!(Slot::new(3), None);
        assert_eq!(Slot::new(255), None);
        assert_eq!(Slot::all().count(), 3);
        // A paleta inteira do slot 0, sem sobra nem repetição.
        let blocks: Vec<_> = KeyBlock::all()
            .map(|block| (Query::Keys(block).offset(), Query::Keys(block).length()))
            .collect();
        assert_eq!(
            blocks,
            [0, 54, 108, 162, 216, 270, 324].map(|offset| (offset, 54))
        );
    }

    fn response(query: Query, payload: &[u8]) -> Vec<u8> {
        let mut response = query.encode().to_vec();
        response[HEADER..HEADER + payload.len()].copy_from_slice(payload);
        response
    }

    #[test]
    fn responses_are_validated_before_the_payload_is_used() {
        let query = Query::Lighting(Slot(0));
        let payload = [0x04, 0x05, 0x03, 0xff, 0x00, 0xff, 0x00, 0x00];
        let valid = response(query, &payload);
        let decoded = decode(query, &valid).unwrap();
        assert_eq!(decoded.len(), 42);
        assert_eq!(&decoded[..8], &payload);

        assert_eq!(decode(query, &valid[..63]), Err(ResponseError::Length(63)));
        assert_eq!(decode(query, &[]), Err(ResponseError::Length(0)));
        let mut keyboard = valid.clone();
        keyboard[0] = 0x01;
        assert_eq!(decode(query, &keyboard), Err(ResponseError::ReportId(1)));
        // Resposta de outra consulta (outro slot) ou de outro cliente.
        assert_eq!(
            decode(Query::Lighting(Slot(1)), &valid),
            Err(ResponseError::Echo)
        );
        assert_eq!(decode(Query::Info, &valid), Err(ResponseError::Echo));
        let mut checksum = valid.clone();
        checksum[1] ^= 1;
        assert_eq!(decode(query, &checksum), Err(ResponseError::Echo));
        for status in [0x01, 0xfe, 0xff] {
            let mut failed = valid.clone();
            failed[7] = status;
            assert_eq!(decode(query, &failed), Err(ResponseError::Status(status)));
        }
    }
}
