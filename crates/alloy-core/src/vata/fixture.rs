//! Teclado falso com a evidência de bancada (Etapa 07.5).
//!
//! Responde às leituras `03`/`05`/`10` e à transação `01 → 06/11 → 02` sobre um
//! estado em memória, com falhas injetáveis. Nunca toca hardware. É usado
//! pelos testes e, de forma explícita e rotulada como simulação, pelo modo
//! `ALLOY_VATA_READ=bench-fixture` do canal Dev.

use super::{
    identity::REPORT_ID,
    keys,
    protocol::{INFO_LENGTH, RECORD_LENGTH, REPORT_SIZE, SLOT_BYTE},
    reading::{ReportTransport, TransportError},
};

/// Falha injetada na n-ésima ocorrência de um comando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inject {
    /// Sem resposta; o comando não é aplicado.
    Timeout,
    /// Responde com status de falha; o comando não é aplicado.
    Status(u8),
    /// Aplica e responde com eco divergente.
    BadEcho,
    /// O dispositivo some: esta e todas as trocas seguintes falham.
    Disconnect,
    /// `06` ou `11` aceito sem aplicar o valor.
    Ignore,
    /// `06` ou `11` aplicado, e outro byte da mesma área muda junto.
    Clobber,
}

pub struct BenchDevice {
    pub info: Vec<u8>,
    pub records: [Vec<u8>; 3],
    /// Paleta por tecla do slot 0.
    pub keys: Vec<u8>,
    /// Todos os pedidos recebidos, em ordem.
    pub log: Vec<[u8; REPORT_SIZE]>,
    open: bool,
    gone: bool,
    injections: Vec<(u8, usize, Inject)>,
}

fn record(prefix: [u8; 8]) -> Vec<u8> {
    let mut record = vec![0u8; usize::from(RECORD_LENGTH)];
    record[..8].copy_from_slice(&prefix);
    record
}

impl BenchDevice {
    fn with_slot0(prefix: [u8; 8]) -> Self {
        let mut info = vec![0u8; usize::from(INFO_LENGTH)];
        info[0] = 0x5a;
        info[SLOT_BYTE] = 0;
        let inactive = [0x01, 0x05, 0x03, 0x00, 0xff, 0xff, 0xff, 0xff];
        Self {
            info,
            records: [record(prefix), record(inactive), record(inactive)],
            keys: keys::sample().over(&[0; keys::PALETTE_BYTES]),
            log: Vec::new(),
            open: false,
            gone: false,
            injections: Vec::new(),
        }
    }

    /// Spectrum, brilho 5, velocidade 3 (RESULTADOS.md).
    pub fn spectrum() -> Self {
        Self::with_slot0([0x04, 0x05, 0x03, 0xff, 0x00, 0xff, 0x00, 0x00])
    }

    /// Sólido vermelho, brilho 5 (RESULTADOS.md, ajustes de cor).
    pub fn solid() -> Self {
        Self::with_slot0([0x06, 0x05, 0x03, 0xff, 0x00, 0xff, 0x00, 0x00])
    }

    /// Injeta `effect` na ocorrência `nth` (a partir de 0) de `command`,
    /// contada a partir de agora.
    pub fn inject(&mut self, command: u8, nth: usize, effect: Inject) {
        let seen = self.log.iter().filter(|r| r[3] == command).count();
        self.injections.push((command, seen + nth, effect));
    }

    fn flat_read(&self, offset: usize, length: usize) -> Option<Vec<u8>> {
        let flat: Vec<u8> = self.records.concat();
        flat.get(offset..offset + length).map(<[u8]>::to_vec)
    }

    fn flat_write(&mut self, offset: usize, data: &[u8]) -> bool {
        let stride = usize::from(RECORD_LENGTH);
        if offset + data.len() > stride * 3 {
            return false;
        }
        for (index, byte) in data.iter().enumerate() {
            let at = offset + index;
            self.records[at / stride][at % stride] = *byte;
        }
        true
    }
}

impl ReportTransport for BenchDevice {
    fn exchange(&mut self, request: &[u8; REPORT_SIZE]) -> Result<Vec<u8>, TransportError> {
        self.log.push(*request);
        if self.gone {
            return Err(TransportError::Disconnected);
        }
        let command = request[3];
        let occurrence = self.log.iter().filter(|r| r[3] == command).count() - 1;
        let inject = self
            .injections
            .iter()
            .find(|(c, n, _)| *c == command && *n == occurrence)
            .map(|(_, _, effect)| *effect);
        let mut response = request.to_vec();
        let length = usize::from(request[4]);
        let offset = usize::from(u16::from_le_bytes([request[5], request[6]]));
        if request[0] != REPORT_ID || length > 56 {
            response[7] = 0xff;
            return Ok(response);
        }
        match inject {
            Some(Inject::Timeout) => return Err(TransportError::Timeout),
            Some(Inject::Disconnect) => {
                self.gone = true;
                return Err(TransportError::Disconnected);
            }
            Some(Inject::Status(status)) => {
                response[7] = status;
                return Ok(response);
            }
            _ => {}
        }
        let mut ok = true;
        match command {
            0x03 if offset == 0 && length <= self.info.len() => {
                response[8..8 + length].copy_from_slice(&self.info[..length]);
            }
            0x05 => match self.flat_read(offset, length) {
                Some(bytes) => response[8..8 + length].copy_from_slice(&bytes),
                None => ok = false,
            },
            0x01 => self.open = true,
            0x02 => self.open = false,
            0x06 if self.open => {
                if inject != Some(Inject::Ignore) {
                    ok = self.flat_write(offset, &request[8..8 + length]);
                }
                if inject == Some(Inject::Clobber) {
                    self.records[0][10] ^= 0x5a;
                }
            }
            0x10 => match self.keys.get(offset..offset + length) {
                Some(bytes) => response[8..8 + length].copy_from_slice(bytes),
                None => ok = false,
            },
            0x11 if self.open => match self.keys.get_mut(offset..offset + length) {
                Some(_) if inject == Some(Inject::Ignore) => {}
                Some(bytes) => {
                    bytes.copy_from_slice(&request[8..8 + length]);
                    if inject == Some(Inject::Clobber) {
                        // Índice sem tecla: só a releitura da paleta inteira o vê.
                        self.keys[3] ^= 0x5a;
                    }
                }
                None => ok = false,
            },
            _ => ok = false,
        }
        if !ok {
            response[7] = 0xff;
        }
        if inject == Some(Inject::BadEcho) {
            response[2] ^= 0x01;
        }
        Ok(response)
    }
}
