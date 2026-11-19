import { getCurrentWindow } from "@tauri-apps/api/window";
import { startFull } from "./full";
import { startMini } from "./mini";

document.addEventListener("contextmenu", (e) => e.preventDefault());

const root = document.getElementById("app")!;
const start = getCurrentWindow().label === "mini" ? startMini : startFull;

start(root).catch((err) => console.error("failed to start", err));
