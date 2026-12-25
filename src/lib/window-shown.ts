import { useEffect, useState } from "react";
import { watchWindowShown } from "./ipc";

/**
 * A janela está à vista? `document.hidden` só acusa a janela fechada na
 * bandeja ou minimizada: em outra área de trabalho, o WebKitGTK continua a
 * desenhar. O resto vem do sistema, observado só enquanto `watching`. Janela
 * visível sem foco continua à vista.
 */
export function useWindowShown(watching: boolean) {
  const [open, setOpen] = useState(() => !document.hidden);
  const [presented, setPresented] = useState(true);
  useEffect(() => {
    const sync = () => setOpen(!document.hidden);
    sync();
    document.addEventListener("visibilitychange", sync);
    return () => document.removeEventListener("visibilitychange", sync);
  }, []);
  const observed = watching && open;
  useEffect(() => {
    if (!observed) return;
    const watch = watchWindowShown(setPresented);
    return () => {
      watch.close();
      setPresented(true);
    };
  }, [observed]);
  return open && presented;
}
