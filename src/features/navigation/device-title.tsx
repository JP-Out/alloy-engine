import type { DeviceSnapshot } from "../../lib/contracts";

/**
 * REF-034: nome de exibição do periférico onde a tela o mostra. Hoje é só
 * sobre a prévia do teclado: por decisão do usuário, os cabeçalhos das visões
 * (Controles, Equalizador e futuras) não repetem o nome. Vem do nome efetivo
 * calculado em `effectiveDevices` (o personalizado, senão o original, com a
 * numeração temporária de unidades idênticas), nunca de um texto de modelo
 * escrito na tela, e acompanha a edição sem recarregar. Ocupa uma linha e,
 * quando não cabe, termina em reticências na largura do bloco
 * (`.device-title`), sem tooltip; o texto completo continua no DOM, para
 * leitores de tela, e visível nas Configurações do dispositivo.
 */
export function DeviceTitle({
  device,
  className,
}: {
  device: Pick<DeviceSnapshot, "displayName">;
  className?: string;
}) {
  return (
    <p className={className ? `device-title ${className}` : "device-title"}>
      {device.displayName}
    </p>
  );
}
