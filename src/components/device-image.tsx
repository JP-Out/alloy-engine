import { Headphones, Keyboard } from "lucide-react";
import { useEffect, useRef, useState, type ImgHTMLAttributes } from "react";
import type { DeviceImageOutcome, DeviceModel } from "../lib/contracts";
import { useText } from "../lib/i18n";
import { reportDeviceImage } from "../lib/ipc";

type Model = Exclude<DeviceModel, "unknown">;

const icons = {
  astro_a50_gen4_pc_xbox: Headphones,
  redragon_vata_pro_abnt2: Keyboard,
} as const satisfies Record<Model, typeof Keyboard>;

/** Novas cargas por exibição, depois da primeira. */
const RETRIES = 2;
/** O arquivo vem do próprio aplicativo: além disso, a carga não responde. */
const LOAD_TIMEOUT_MS = 5000;

/**
 * Versão do endereço de cada imagem, comum a todas as telas. O WebKit guarda
 * na memória da sessão uma imagem recebida incompleta e a repete em qualquer
 * tela que use o mesmo endereço; um endereço novo obriga outra carga.
 */
const versions = new Map<string, number>();

const address = (source: string, version: number) =>
  version === 0 ? source : `${source}?v=${version}`;

/** Cada desfecho entra uma vez por sessão, para não ocupar os registros. */
const reported = new Set<string>();

function report(model: Model, outcome: DeviceImageOutcome) {
  const key = `${model}:${outcome}`;
  if (reported.has(key)) return;
  reported.add(key);
  void reportDeviceImage(model, outcome).catch(() => undefined);
}

/**
 * Foto de um periférico (REF-045). Uma imagem com dados incompletos dispara
 * `load` e informa o tamanho certo, mas não pinta nada: só `decode()` a
 * denuncia. Falha de carga, de decodificação ou falta de resposta é
 * registrada e tentada de novo; se persistir, um ícone com texto ocupa o
 * lugar da foto.
 */
export function DeviceImage({
  model,
  source,
  ...props
}: {
  model: Model;
  source: string;
} & Omit<
  ImgHTMLAttributes<HTMLImageElement>,
  "src" | "alt" | "onLoad" | "onError"
>) {
  const t = useText();
  const [version, setVersion] = useState(() => versions.get(source) ?? 0);
  const [missing, setMissing] = useState(false);
  const failures = useRef(0);
  const image = useRef<HTMLImageElement>(null);
  const pending = useRef<number | undefined>(undefined);

  function fail(outcome: DeviceImageOutcome) {
    window.clearTimeout(pending.current);
    report(model, outcome);
    failures.current += 1;
    // Outra tela pode já ter trocado este mesmo endereço.
    const next = Math.max(versions.get(source) ?? 0, version + 1);
    versions.set(source, next);
    if (failures.current > RETRIES) {
      report(model, "unavailable");
      setMissing(true);
    } else setVersion(next);
  }

  function verify(element: HTMLImageElement) {
    window.clearTimeout(pending.current);
    // Uma tentativa abandonada ou uma tela fechada também rejeita `decode()`.
    const current = () => image.current === element;
    element.decode().then(
      () => {
        if (current() && failures.current > 0) report(model, "recovered");
      },
      () => {
        if (current()) fail("decode_failed");
      },
    );
  }

  const timedOut = useRef(() => {});
  useEffect(() => {
    timedOut.current = () => fail("timed_out");
  });
  useEffect(() => {
    if (missing || image.current?.complete) return;
    const timer = window.setTimeout(() => timedOut.current(), LOAD_TIMEOUT_MS);
    pending.current = timer;
    return () => window.clearTimeout(timer);
  }, [version, missing]);

  if (missing) {
    const Icon = icons[model];
    return (
      <span className="device-image-missing">
        <Icon size={32} aria-hidden />
        <span>{t("Imagem indisponível")}</span>
      </span>
    );
  }
  return (
    <img
      {...props}
      // Elemento novo a cada tentativa: eventos da anterior não contam.
      key={version}
      ref={image}
      src={address(source, version)}
      alt=""
      onLoad={(event) => verify(event.currentTarget)}
      onError={() => fail("load_failed")}
    />
  );
}
