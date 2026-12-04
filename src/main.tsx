import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource/bai-jamjuree/latin-400.css";
import "@fontsource/bai-jamjuree/latin-500.css";
import "@fontsource/bai-jamjuree/latin-600.css";
import "@fontsource/bai-jamjuree/latin-700.css";
import { App } from "./app";
import "./styles/alloy.css";

const root = document.getElementById("root");
if (!root) throw new Error("Elemento raiz indisponível.");

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
