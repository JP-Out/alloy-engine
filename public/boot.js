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
    if (!look) return;
    var root = document.documentElement;
    if (look.theme === "light" || look.theme === "dark")
      root.dataset.theme = look.theme;
    if (look.motion === "on" || look.motion === "off")
      root.dataset.motion = look.motion;
    if (look.locale === "pt-BR" || look.locale === "en")
      root.lang = look.locale;
  } catch (error) {
    // Sem armazenamento da sessão, vale a aparência padrão do documento.
  }
})();
