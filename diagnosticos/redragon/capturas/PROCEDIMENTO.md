# Captura USB do VATA PRO

A captura pode esclarecer quais efeitos exigem campos adicionais, quais opções realmente existem e quando o teclado grava as mudanças. A saída `06` seguida de `02` mostra a transação. O que sobrevive ao desligamento é medido à parte com leitura independente.

## 1. Preparar a bancada

1. Em sessão autorizada, usar uma VM Windows existente ou autorizada e criar um snapshot antes de configurar o software. Usar a rede desconectada durante o ensaio, com compartilhamentos desligados. Reservar outro meio de entrada para o host, como teclado interno ou separado. Passar à VM o **dispositivo USB físico** pelo menu de dispositivos do hipervisor. O teclado virtual do hipervisor não transmite a coleção `ff1c:0092`.
2. Preparar uma pasta privada de capturas. Transferir a pasta extraída do configurador com hash conferido e sem o atualizador `Help/KB-UPDATE-0105.exe`. Manter o EXE de reset e o instalador original fora da VM. Se o EXE extraído não iniciar ou pedir update, interromper e registrar. Não aceitar atualização, reset ou importação de perfil.
3. Antes de iniciar o configurador, confirmar a unidade no Windows pelo Gerenciador de Dispositivos ou USBView. Registrar `VID_0C45&PID_5004`, `REV_0105`, `MI_01`, barramento/endereço da VM ou porta/hub. Conferir `ff1c:0092` com descritor HID, quando disponível. Fechar OpenRGB e outros gerenciadores. Não digitar durante a captura.
4. Se já disponível no Windows, iniciar Wireshark com USBPcap e selecionar a interface `USBPcapN` do hub da unidade. Para resolver o endereço, usar a listagem do USBPcap ou capturar a enumeração ao conectar. Iniciar captura curta com pacote completo e deixar aproximadamente 2 s de base antes de tocar na UI. Registrar hora, ação e posição do slider. Para arquivos exportáveis, filtrar barramento/endereço atuais do guest e a coleção de configuração. [Wireshark · USB no Windows](https://wiki.wireshark.org/CaptureSetup/USB) · [USBPcap](https://github.com/desowin/usbpcap)

## 2. Separar os eventos

| Captura | Operação isolada | Evidência procurada |
| --- | --- | --- |
| `00-abrir.pcapng` | Capturar conexão e primeira abertura, aguardar e fechar, sem operar a interface | Identidade, `03`, `05`, tempo de inicialização, eventual escrita automática. Se houver reset, atualização ou comandos inesperados, interromper antes dos testes de escrita. |
| `01-brilho-aplicar.pcapng` | No efeito e slot iniciais, clicar uma única posição de brilho já observada, por exemplo 5 → 4. Registrar se muda ao clicar ou ao soltar | `01`, `06` de comprimento 1, offset 1 no slot 0, `02`, respostas e tempo de confirmação. Verificar se qualquer outro comando grava dados. |
| `02-brilho-salvar.pcapng` | Se houver ação separada de salvar e com autorização para o escopo identificado | Distinguir envio de relatório, mudança visual e gravação. Uma ação de salvar que enviar macros ou mapas de teclas fica fora do primeiro teste. |
| `03-brilho-restaurar.pcapng` | Repor a posição de origem por um clique e confirmar a leitura | Mesma sequência com o valor original. Registrar estado visual e bytes dos três cabeçalhos antes e depois. |
| `04-reconectar.pcapng` | Ensaio separado e autorizado. Fechar configurador, desconectar a alimentação USB, religar e ler no Linux antes de reabrir qualquer gerenciador | Medir o que sobrevive ao power-cycle sem reaplicação do Windows. Restaurar o valor de origem e conferir novamente. Registrar a nova numeração. |
| `05-efeito`, `06-velocidade`, `07-direcao`, `08-rgb` | Um parâmetro por sessão. Manter os demais estáveis e restaurar individualmente | Contrastar `+0`, `+2`, `+3`, `+4` e `+5..+7`. Verificar modo que ignora a cor e rótulos de direção. |
| `09-led`, `10-zona`, `11-mapa`, `12-macro` | Etapa separada. Começar por leitura e inspeção da interface. Escrita em LED, tecla ou macro exige escopo e reversão verificados | Identificar índice do LED de uma tecla ABNT2, uso de campos auxiliares, tamanho real dos blocos e distinção entre posições e zonas. Registrar só eventos sintéticos, sem texto pessoal. |

Começar por `00`, `01` e `03` em caso de falha ou dúvida na escrita Linux. Para verificar persistência, um ciclo após restaurar só prova o estado restaurado. A captura `04` precisa ler o valor de teste após a queda de energia, antes de restaurar o original.

## 3. Opção pelo host Linux

O `usbmon` coleta os URBs que chegam ao controlador do host. Pode observar o passthrough físico de uma VM sem USBPcap nela, se o hipervisor encaminhar o dispositivo pelo stack USB do Linux. Não se aplica ao caso de controlador PCI inteiro passado à VM. A numeração do host pode diferir da VM. Nesta sessão foi encontrado o VMware, mas `dumpcap`, `tshark`, `tcpdump` e `wireshark` estavam ausentes do PATH e não havia `/dev/usbmon*` visível no sandbox. A existência de uma VM Windows configurada e a disponibilidade do usbmon fora do sandbox ficaram pendentes. [Documentação do kernel](https://docs.kernel.org/usb/usbmon.html)

- Para uma futura sessão autorizada, identificar `lsusb -d 0c45:5004` e o número do barramento. Se necessário, carregar `usbmon` via `lxsudo /usr/bin/modprobe usbmon` mediante aprovação para o comando. Preferir a interface binária `usbmonN` com `dumpcap` ou `tshark` já instalado. Evitar `usbmon0`. Em caso de permissão, executar apenas a coleta autorizada com `lxsudo` e limitar sua duração. Não mudar permissões globais.
- Exemplo de coleta curta na interface binária, depois que a ferramenta estiver disponível, usando `BUS` do dispositivo no host. Criar o arquivo com permissões locais restritas.

```sh
umask 077
dumpcap -i "usbmon${BUS}" -s 0 -a duration:20 -w 01-brilho-aplicar.pcapng
```

O formato texto `Nu` pode ajudar a verificar URBs e setup, mas pode registrar payload parcial. Para conferir checksum e bytes não usados, exigir 64 bytes de relatório e usar a captura binária.

## 4. Analisar e publicar somente o necessário

1. Filtrar pelo par `usb.bus_id == B && usb.device_address == A`, substituindo os números conforme a captura. Eles podem mudar após religar. No Wireshark, conferir a etapa de setup de `SET_REPORT` na interface 01. Perfil esperado no Linux com base no descritor e no kernel: `bmRequestType 0x21`, `bRequest 0x09`, `wValue 0x0204`, `wIndex 0x0001`, comprimento 64. A resposta de configuração é relatório `04` de 64 bytes no IN `0x82`. Confirmar o transporte real usado pelo guest. [Campos USB do Wireshark](https://www.wireshark.org/docs/dfref/u/usb.html)
2. Emparelhar submissão e conclusão por URB ID. O sucesso da transferência USB só confirma o transporte. Emparelhar também a resposta HID ao pedido pelo comando, comprimento, offset e checksum ecoado. Conferir `status` no byte 7 e ordenar por instante. Comparar checksum, bytes úteis e zeros de cauda. [Formato dos relatórios](../PROTOCOL.md)
3. Exportar para relatório só os quadros de configuração e campos necessários. O arquivo bruto de barramento pode incluir interfaces 00/01 de entrada, outros dispositivos, IDs e eventos. Preservar o bruto localmente com acesso restrito e hash.
4. A prova de brilho é a sequência baseline → ajuste de um byte → readback com efeito e demais campos intactos → confirmação visual → restauração confirmada. Para investigar flash, observar power-cycle sem reaplicação. Para investigar live RGB, capturar os comandos e validar a cessação do efeito ao fechar o emissor e a ausência de ciclos de escrita persistente.

Nenhuma VM foi criada ou alterada para preparar este procedimento.
