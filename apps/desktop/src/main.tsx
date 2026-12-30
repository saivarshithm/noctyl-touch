import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import Hud from "./Hud";
import "./styles.css";

const isHudWindow =
  typeof window !== "undefined" &&
  "__TAURI_INTERNALS__" in window &&
  getCurrentWindow().label === "hud";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>{isHudWindow ? <Hud /> : <App />}</React.StrictMode>
);
