//! Troca de relatórios na interface 01 do VATA PRO (Etapa 07.5).
//!
//! A interface 01 transporta, no mesmo nó, a coleção de fabricante (report
//! `04`) e o teclado NKRO, a multimídia e os controles de sistema. Esta troca
//! envia um pedido já codificado pelo núcleo e devolve o primeiro relatório
//! `04`. Qualquer outro relatório (digitação) é zerado e descartado sem ser
//! examinado, contado por conteúdo, armazenado ou encaminhado.
//!
//! Só os comandos semânticos do núcleo passam: leitura (`03`, `05`, `10`) e a
//! transação de escrita (`01`, `06` ou `11`, `02`). A paleta por tecla (`10`,
//! `11`) só passa em blocos inteiros do slot 0. Remapeamento, macros, firmware
//! e qualquer outro comando são recusados antes do envio.

use std::time::{Duration, Instant};

use super::{identity::REPORT_ID, keys, protocol::REPORT_SIZE, reading::TransportError};

/// Prazo de cada troca `pedido → resposta`.
pub const EXCHANGE_TIMEOUT: Duration = Duration::from_millis(500);
/// Relatórios alheios tolerados numa troca (digitação durante a consulta).
pub const MAX_FOREIGN_REPORTS: usize = 512;
/// Comandos que o núcleo codifica. Nenhum outro chega ao nó.
pub const PERMITTED_COMMANDS: [u8; 7] = [0x01, 0x02, 0x03, 0x05, 0x06, 0x10, 0x11];

/// O pedido tem report `04`, um comando permitido, tamanho até 56 bytes e a
/// soma correta; `10` e `11`, um bloco da paleta do slot 0. Defesa em profundidade para os transportes.
pub fn permitted(request: &[u8; REPORT_SIZE]) -> bool {
    let sum = request[3..]
        .iter()
        .fold(0u16, |sum, byte| sum.wrapping_add(u16::from(*byte)));
    let offset = usize::from(u16::from_le_bytes([request[5], request[6]]));
    let block = usize::from(request[4]) == keys::BLOCK_BYTES
        && offset.is_multiple_of(keys::BLOCK_BYTES)
        && offset < keys::PALETTE_BYTES;
    request[0] == REPORT_ID
        && PERMITTED_COMMANDS.contains(&request[3])
        && request[4] <= 56
        && (block || !matches!(request[3], 0x10 | 0x11))
        && request[1..3] == sum.to_le_bytes()
        && request[7] == 0
}

/// Canal bruto de relatórios: só o necessário para a troca.
pub trait Port {
    fn send(&mut self, report: &[u8; REPORT_SIZE]) -> Result<(), TransportError>;
    /// Espera até `wait` por um relatório de entrada. `Ok(None)` é o fim do
    /// prazo; `Ok(Some(0))`, o fim do arquivo (dispositivo removido).
    fn receive(
        &mut self,
        buffer: &mut [u8],
        wait: Duration,
    ) -> Result<Option<usize>, TransportError>;
}

/// Envia `request` e devolve o primeiro relatório `04`, descartando os demais.
pub fn exchange<P: Port + ?Sized>(
    port: &mut P,
    request: &[u8; REPORT_SIZE],
    timeout: Duration,
) -> Result<Vec<u8>, TransportError> {
    if !permitted(request) {
        return Err(TransportError::Io);
    }
    let deadline = Instant::now() + timeout;
    port.send(request)?;
    let mut buffer = [0u8; REPORT_SIZE + 1];
    let mut foreign = 0usize;
    loop {
        let wait = deadline
            .checked_duration_since(Instant::now())
            .ok_or(TransportError::Timeout)?;
        let received = port.receive(&mut buffer, wait);
        match received {
            Ok(None) => return Err(TransportError::Timeout),
            Ok(Some(0)) => return Err(TransportError::Disconnected),
            Ok(Some(length)) if buffer[0] == REPORT_ID => {
                let response = buffer[..length.min(buffer.len())].to_vec();
                buffer.fill(0);
                return Ok(response);
            }
            Ok(Some(_)) => {
                // Digitação, multimídia ou sistema: zerado sem exame.
                buffer.fill(0);
                std::hint::black_box(&buffer);
                foreign += 1;
                if foreign > MAX_FOREIGN_REPORTS {
                    return Err(TransportError::Io);
                }
            }
            Err(error) => {
                buffer.fill(0);
                return Err(error);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vata::protocol::{Query, Slot};
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Script {
        sent: Vec<[u8; REPORT_SIZE]>,
        incoming: VecDeque<Vec<u8>>,
        /// Quantos bytes de cada relatório recebido ficaram no buffer.
        seen: Vec<usize>,
    }

    impl Port for Script {
        fn send(&mut self, report: &[u8; REPORT_SIZE]) -> Result<(), TransportError> {
            self.sent.push(*report);
            Ok(())
        }
        fn receive(
            &mut self,
            buffer: &mut [u8],
            _: Duration,
        ) -> Result<Option<usize>, TransportError> {
            // O buffer chega sempre zerado: nada de um relatório anterior fica nele.
            assert!(buffer.iter().all(|byte| *byte == 0));
            Ok(self.incoming.pop_front().map(|report| {
                buffer[..report.len()].copy_from_slice(&report);
                self.seen.push(report.len());
                report.len()
            }))
        }
    }

    fn typing() -> Vec<u8> {
        let mut report = vec![0u8; 16];
        report[0] = 0x01;
        report[3] = 0x04; // tecla "a"
        report
    }

    #[test]
    fn typing_reports_are_discarded_and_the_vendor_response_returned() {
        let request = Query::Lighting(Slot::new(0).unwrap()).encode();
        let mut response = request.to_vec();
        response[8] = 0x04;
        let mut port = Script {
            incoming: [
                typing(),
                vec![0x02, 0x01],
                vec![0x03, 0xe9, 0x00],
                response.clone(),
            ]
            .into_iter()
            .collect(),
            ..Script::default()
        };
        assert_eq!(
            exchange(&mut port, &request, EXCHANGE_TIMEOUT),
            Ok(response)
        );
        assert_eq!(port.sent, [request]);
        assert_eq!(port.seen.len(), 4);
    }

    #[test]
    fn a_flood_of_foreign_reports_ends_the_exchange() {
        let request = Query::Info.encode();
        let mut port = Script {
            incoming: std::iter::repeat_n(typing(), MAX_FOREIGN_REPORTS + 1).collect(),
            ..Script::default()
        };
        assert_eq!(
            exchange(&mut port, &request, EXCHANGE_TIMEOUT),
            Err(TransportError::Io)
        );
        let mut silent = Script::default();
        assert_eq!(
            exchange(&mut silent, &request, EXCHANGE_TIMEOUT),
            Err(TransportError::Timeout)
        );
        let mut removed = Script {
            incoming: [vec![]].into_iter().collect(),
            ..Script::default()
        };
        assert_eq!(
            exchange(&mut removed, &request, EXCHANGE_TIMEOUT),
            Err(TransportError::Disconnected)
        );
    }

    #[test]
    fn commands_outside_the_semantic_set_are_never_sent() {
        let mut port = Script::default();
        for command in [0x00, 0x04, 0x07, 0x08, 0x09, 0x0a, 0x0f, 0x10, 0x11, 0xff] {
            let mut request = [0u8; REPORT_SIZE];
            request[0] = REPORT_ID;
            request[3] = command;
            let sum = u16::from(command);
            request[1..3].copy_from_slice(&sum.to_le_bytes());
            assert!(!permitted(&request), "{command:#04x}");
            assert_eq!(
                exchange(&mut port, &request, EXCHANGE_TIMEOUT),
                Err(TransportError::Io)
            );
        }
        // Report errado, soma errada ou tamanho excessivo também.
        let mut request = Query::Info.encode();
        request[1] ^= 1;
        assert!(!permitted(&request));
        let mut request = Query::Info.encode();
        request[0] = 0x01;
        assert!(!permitted(&request));
        // Paleta por tecla: só blocos inteiros do slot 0.
        for (length, offset, allowed) in [
            (54u8, 0u16, true),
            (54, 324, true),
            (54, 378, false),
            (54, 512, false),
            (54, 3, false),
            (3, 0, false),
        ] {
            for command in [0x10, 0x11] {
                let mut request = [0u8; REPORT_SIZE];
                request[0] = REPORT_ID;
                request[3] = command;
                request[4] = length;
                request[5..7].copy_from_slice(&offset.to_le_bytes());
                let sum: u16 = request[3..].iter().map(|byte| u16::from(*byte)).sum();
                request[1..3].copy_from_slice(&sum.to_le_bytes());
                assert_eq!(permitted(&request), allowed, "{length} {offset}");
            }
        }
        assert!(port.sent.is_empty());
        assert!(permitted(&Query::Info.encode()));
    }
}
