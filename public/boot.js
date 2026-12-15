// Recarregar (REF-011): aplica a aparência da tela recarregada antes da
// primeira pintura, para o documento novo não piscar no tema ou no idioma
// padrão enquanto as configurações não respondem. Script clássico e externo:
// roda de forma síncrona no <head> e respeita a CSP (`script-src 'self'`).
// O estado é o mesmo validado por src/features/navigation/reload.ts.
(function () {
  try {
    var entry = performance.getEntriesByType("navigation")[0];
    if (!entry || entry.type !== "reload") return;
    var state = JSON.parse(
      window.sessionStorage.getItem("alloy-engine:reload") || "null",
    );
    var look = state && state.appearance;
    // Mesmo critério de src/features/navigation/reload.ts: a aparência vale
    // inteira ou não vale, para o React não discordar do primeiro quadro.
    if (
      !look ||
      (look.theme !== "light" && look.theme !== "dark") ||
      (look.locale !== "pt-BR" && look.locale !== "en") ||
      (look.motion !== "on" && look.motion !== "off")
    )
      return;
    var root = document.documentElement;
    root.dataset.theme = look.theme;
    root.dataset.motion = look.motion;
    root.lang = look.locale;
  } catch (error) {
    // Sem armazenamento da sessão, vale a aparência padrão do documento.
  }
})();
