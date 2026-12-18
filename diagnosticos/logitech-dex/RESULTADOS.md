# DEX · registro de bancada

## D00 · 18/12/2026 · preparação offline

Revisão de fontes no [protocolo](PROTOCOL.md). Simulação com `python -B -m unittest` nesta pasta passou nos três casos de correlação, bloqueio de setters e interrupção por modelo divergente. Sem validação física de comandos.

## D01 · 18/12/2026 · inventário passivo

Usuário comum. `lsusb -d 046d:`, sysfs via `sonda.py inventario`, propriedades de udev e ACL. Cabo c0a0 e receptor c54d presentes juntos. Interfaces e revisões no protocolo. P/N pendente. A enumeração confirma o modelo por cabo. Associação do receptor, WPID e Model ID pendentes.

Sem acesso efetivo de leitura e escrita nas duas interfaces 02. O envio de GET via hidraw requer ambos. Parada antes da abertura. Nenhuma alteração, restauração inaplicável. Triagem por nome de processo sem Solaar, ratbagd, Piper, PeriHub ou OpenRGB visíveis. Revalidar exclusividade antes de ensaiar.

Próximo ensaio depende de retirar o receptor, preservar o cabo e conceder ACL temporária apenas na 02 do c0a0. Reidentificar antes de abrir. Não capturar teclado ou movimento no inventário.

## D02 · 18/12/2026 · cabo isolado

Após a retirada do receptor pelo responsável, lsusb mostrou apenas o DEX entre os dispositivos Logitech. udev confirmou c0a0, revisão 3703 e interface 02. O hash do descritor permaneceu igual ao de D01. A ACL ainda permite leitura e escrita apenas ao proprietário e o usuário da sonda continua sem acesso. Parada antes de GET, sem alterar o dispositivo. Falta a ACL temporária.

## D03 · 18/12/2026 · GET pelo cabo

Após autorização para o agente administrar a ACL temporária, acesso rw apenas na interface 02 para o usuário da bancada. Sem processo visível no nó via fuser nem configuradores conhecidos na triagem. A visibilidade de processos de terceiros é limitada. Sonda como usuário comum. Identidade confirmada antes e depois. WPID 40b8, modelo 40b8c0a00000, máscara 0c, MPM 37.03.0007 e BL2 38.03.0007. P/N físico pendente. [32 entradas e formatos](PROTOCOL.md).

Primeira leitura de 18% em carga. X e Y atuais e padrão 800 DPI, LOD 2, índice de taxa 3 (1.000 Hz), onboard 01, slot 0001.

## D04 · 18/12/2026 · domínios e memória em leitura

Segunda sessão GET, mesmos valores do sensor, modo, slot e taxa. 957 valores por eixo, [faixas e passos](../../LOGITECH_DEX.md). Máscara do cabo 000f e indicação para rádio 007f consultada pelo cabo. CRC válido nos seis setores lidos. Perfil 1 habilitado, 2–5 desabilitados. Todos têm cinco níveis simétricos 800, 1200, 1600, 2400 e 3200, LOD 2 em cada, índices inicial e shift 0. Taxa cabeada 1 kHz em todos. Rádio com índice 6 no primeiro e 3 nos demais. Mapa primário 80010001, 80010002, 80010004, 80010008, 80010010 em ordem de registro, alternativos ffffffff. Não houve ensaio dos cliques.

## D05–D08 · 18/12/2026 · comandos ao vivo por cabo

MPM 37.03.0007, onboard, slot 1. Triagem de escritores repetida e trava consultiva. Original comum (X, Y, LOD, índice de taxa) = (800, 800, 2, 3). Cada linha começou com GET próprio, seguiu com um pedido e duas leituras separadas por pelo menos 350 ms, com conferência de identidade, modo e slot.

| Ensaio | Pedido e parâmetros hex | Resposta | GET imediato e posterior | Restauração | Efeito físico |
| --- | --- | --- | --- | --- | --- |
| D05 X 805 | 2202.6 00 0325 0320 02 | erro 05 | original em ambos | dispensada | pendente |
| D06 Y 805 | 2202.6 00 0320 0325 02 | erro 05 | original em ambos | dispensada | pendente |
| D07 LOD 1 | 2202.6 00 0320 0320 01 | erro 05 | original em ambos | dispensada | pendente |
| D08 500 Hz | 8061.3 02 | erro 02 | original em ambos | dispensada | pendente |

Setor 1 idêntico byte a byte antes e depois da série. Nenhuma escrita confirmada. Sem fallback, troca de modo ou gravação de perfil. ACL original restaurada e verificada. Não há valor alterado para provar persistência. Próximo passo físico com receptor isolado e mouse desligado. Cinco testes offline passaram, incluindo restauração simulada e interrupção ao perder leitura.
