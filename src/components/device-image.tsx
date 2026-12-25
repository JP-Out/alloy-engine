import {
  useEffect,
  useRef,
  useState,
  type ImgHTMLAttributes,
  type ReactNode,
} from "react";
import type {
  DeviceAppearance,
  DeviceImageOutcome,
  DeviceModel,
  DevicePicture,
  PictureFraming,
} from "../lib/contracts";
import {
  deviceImage,
  devicePicture,
  deviceVisuals,
} from "../lib/device-visuals";
import { cropAspect, framingTransform } from "../lib/framing";
import { useText } from "../lib/i18n";
import { reportDeviceImage } from "../lib/ipc";

/** Novas cargas por exibição, depois da primeira. */
const RETRIES = 2;
/** O arquivo vem do próprio aplicativo: além disso, a carga não responde. */
const LOAD_TIMEOUT_MS = 5000;

/**
 * Versão do endereço de cada imagem, comum a todas as telas. O WebKit guarda
 * na memória da sessão uma imagem defeituosa e a repete em qualquer tela que
 * use o mesmo endereço; um endereço novo obriga outra carga.
 */
const versions = new Map<string, number>();

const address = (source: string, version: number) =>
  version === 0 ? source : `${source}?v=${version}`;

/** Cada desfecho entra uma vez por sessão, para não ocupar os registros. */
const reported = new Set<string>();

function report(model: DeviceModel, outcome: DeviceImageOutcome) {
  const key = `${model}:${outcome}`;
  if (reported.has(key)) return;
  reported.add(key);
  void reportDeviceImage(model, outcome).catch(() => undefined);
}

/** Opacidade (0–255) a partir da qual um pixel da foto conta como visível. */
const VISIBLE_ALPHA = 16;
/** Os desenhos cobrem mais de um quarto da área; um quadro incompleto, nada. */
const MIN_VISIBLE = 0.01;

/**
 * Indica um quadro sem a foto. `decode()` não serve para isso: aceita o
 * quadro incompleto que o WebKit guardou. Sem canvas, não há o que acusar.
 * O tamanho vai explícito: sem ele, o WebKit pinta um SVG com o tamanho do
 * cartão, que pode ser bem menor que o canvas, e o desenho parecia faltar.
 */
function blank(image: HTMLImageElement) {
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  try {
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (!context) return false;
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
    let visible = 0;
    for (let alpha = 3; alpha < data.length; alpha += 4)
      if ((data[alpha] ?? 0) > VISIBLE_ALPHA) visible += 1;
    return visible < (data.length / 4) * MIN_VISIBLE;
  } catch {
    return false;
  }
}

type ImageProps = Omit<
  ImgHTMLAttributes<HTMLImageElement>,
  "src" | "alt" | "style" | "onLoad" | "onError"
>;

/**
 * Imagem de qualquer periférico (REF-045): a imagem do usuário em uso, o
 * desenho escolhido, o inicial do modelo ou, se não existe ou não carrega, o
 * ícone dele com "Imagem indisponível". Sem a cópia da imagem do usuário, vale
 * o desenho, nunca uma área vazia.
 */
export function DeviceImage({
  model,
  appearance,
  picture,
  ...props
}: {
  model: DeviceModel;
  /** Desenho escolhido (REF-065); sem ele, o inicial do modelo. */
  appearance?: DeviceAppearance | null;
  /** Imagem do usuário (REF-066); só aparece quando está em uso. */
  picture?: DevicePicture | null;
} & ImageProps) {
  const source = deviceImage(model, appearance);
  const missing = <Placeholder model={model} />;
  const drawing =
    source === null ? (
      missing
    ) : (
      <Photo
        key={source}
        model={model}
        source={source}
        fallback={missing}
        {...props}
      />
    );
  if (!picture?.active) return drawing;
  return (
    <Photo
      key={picture.id}
      model={model}
      source={devicePicture(picture.id)}
      fallback={drawing}
      framing={picture.framing}
      {...props}
    />
  );
}

function Placeholder({ model }: { model: DeviceModel }) {
  const t = useText();
  const Icon = deviceVisuals[model].icon;
  return (
    <span className="device-image-missing">
      <Icon size={32} aria-hidden />
      <span>{t("Imagem indisponível")}</span>
    </span>
  );
}

/**
 * Se o WebKit pinta uma imagem que ainda está chegando, pode guardar esse
 * quadro incompleto como definitivo: a foto fica em branco até o aplicativo
 * fechar. Por isso ela só é pintada depois do `load`. Falha de carga, de
 * decodificação, quadro em branco ou falta de resposta é registrada e tentada
 * de novo; se persistir, fica o substituto. Uma imagem do usuário pode ser
 * quase toda transparente: nela, o quadro em branco não é defeito.
 */
function Photo({
  model,
  source,
  fallback,
  framing,
  ...props
}: {
  model: DeviceModel;
  source: string;
  fallback: ReactNode;
  /** Só na imagem do usuário: a posição dela no recorte. */
  framing?: PictureFraming;
} & ImageProps) {
  const [version, setVersion] = useState(() => versions.get(source) ?? 0);
  const [loaded, setLoaded] = useState<number | null>(null);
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
    setLoaded(version);
    // Uma tentativa abandonada ou uma tela fechada também rejeita `decode()`.
    const current = () => image.current === element;
    element.decode().then(
      () => {
        if (!current()) return;
        if (!framing && blank(element)) fail("frame_incomplete");
        else if (failures.current > 0) report(model, "recovered");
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

  if (missing) return fallback;
  const { width } = deviceVisuals[model];
  const photo = (
    <img
      {...props}
      // Elemento novo a cada tentativa: eventos da anterior não contam.
      key={version}
      ref={image}
      src={address(source, version)}
      alt=""
      style={{
        ...(framing && {
          inlineSize: "100%",
          blockSize: "100%",
          maxInlineSize: "none",
          objectFit: "contain",
          transform: framingTransform(framing, cropAspect[width]),
        }),
        ...(loaded !== version && { visibility: "hidden" }),
      }}
      onLoad={(event) => verify(event.currentTarget)}
      onError={() => fail("load_failed")}
    />
  );
  if (!framing) return photo;
  return (
    <span className="device-picture" data-size={width}>
      {photo}
    </span>
  );
}
