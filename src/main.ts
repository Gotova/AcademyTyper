import { getCurrentWindow } from "@tauri-apps/api/window";
import { startFull } from "./full";
import { startMini } from "./mini";
import { startSpellbook } from "./spellbook";
import { startSettings } from "./settings";
import { startUpdate } from "./update";

const root = document.getElementById("app")!;
const label = getCurrentWindow().label;
// No browser menu in the pixel windows; the settings keep it (pasting links).
if (label !== "settings" && label !== "setup") document.addEventListener("contextmenu", (e) => e.preventDefault());
const start = label === "mini" ? startMini : label === "settings" || label === "setup" ? startSettings : label === "update" ? startUpdate : label === "book" ? startSpellbook : startFull;

start(root).catch((err) => console.error("failed to start", err));
