import "@fontsource-variable/ibm-plex-sans/wght.css";
import { IconContext } from "@phosphor-icons/react";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./styles/index.scss";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {/* The size Carbon expects in its buttons */}
    <IconContext value={{ size: 16 }}>
      <App />
    </IconContext>
  </StrictMode>,
);
