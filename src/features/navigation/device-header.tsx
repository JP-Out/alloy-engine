import type { ReactNode, RefObject } from "react";
import { useText, type Text } from "../../lib/i18n";

/**
 * REF-035/036: cabeçalho global das visões de um periférico (Controles,
 * Equalizador, Iluminação e as ainda não implementadas). Título da visão à
 * esquerda e, à direita, o estado de conexão e a bateria quando a tela os
 * tiver. Não mostra o nome do periférico acima nem abaixo do título
 * (decisão de 17/12/2026, REF-034), nem modelo ou variante (REF-033). É
 * independente de categoria: cada tela passa os próprios indicadores, sem
 * repetir o que ela já mostra (as Configurações usam `DeviceSettingsTop`).
 */
export function DeviceHeader({
  heading,
  title,
  children,
}: {
  heading: RefObject<HTMLHeadingElement | null>;
  title: Text;
  children?: ReactNode;
}) {
  const t = useText();
  return (
    <header className="device-header">
      <h1 ref={heading} tabIndex={-1} className="text-view font-semibold">
        {t(title)}
      </h1>
      {children && <div className="device-header-status">{children}</div>}
    </header>
  );
}

/** Um indicador do cabeçalho: ícone e texto curto, na legenda da tela. */
export function DeviceHeaderItem({ children }: { children: ReactNode }) {
  return <span className="device-header-item">{children}</span>;
}
