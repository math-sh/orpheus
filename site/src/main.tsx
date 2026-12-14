import "@fontsource-variable/instrument-sans";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import icon from "../../design/sprites/icon-rest.svg";
import { App } from "./App";
import "./index.css";

const favicon = document.createElement("link");
favicon.rel = "icon";
favicon.href = icon;
document.head.append(favicon);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
