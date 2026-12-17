// The settings window: the app's settings and the Sovereign Gate's, in Jersey 10, in German or
// English (following the display language). The Sovereign Gate preview sits at the top behind a
// switch. Every section has a red reset button: the first click asks, a second one resets it.
// Each section is drawn from the state on its own; what is typed is kept in the state too, so
// drawing a section again never loses it.
// The same page also runs the setup window for a new Sovereign Gate ("setup" window): its sections
// one step at a time (language and profile, Wi-Fi, weather, calendars, done), without reset buttons.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type Settings, debugEnv, fmt, getSnapshot, onStats, updateSettings } from "./api";

type View = "auto" | "clock" | "calendar" | "academy" | "music" | "hello" | "install" | "setup" | "connecting" | "update" | "ritual" | "ritualEnd" | "rankUp";
type Lang = "de" | "en";

interface Place {
  name: string;
  latitude: number;
  longitude: number;
}

interface CalendarLink {
  name: string;
  url: string;
}

interface DeskSettings {
  nickname: string;
  language: Lang;
  calendars: CalendarLink[];
  place: Place | null;
  showGoalMarkers: boolean;
  nightFrom: string;
  nightTo: string;
  profiles: string[];
  showPreview: boolean;
  idleScreen: string;
}

interface Network {
  ssid: string;
  signal: number;
  usable: boolean;
  connected: boolean;
}

interface WifiStatus {
  ssid: string;
  password: "none" | "typed" | "pc";
}

/** The Sovereign Gate plugged in now. */
interface LinkStatus {
  port: string;
  firmware: string;
  online: boolean;
  wifi: boolean;
  updating: number | null;
  /** The profiles kept on the display (empty until it answers; older firmware never does). */
  profiles: { name: string; words: number }[];
}

const DE = {
  title: "AcademyTyper – Einstellungen",
  setupTitle: "AcademyTyper – Sovereign Gate einrichten", setupStep: "Sovereign Gate einrichten · Schritt", setupFound: "Sovereign Gate gefunden",
  setupIntro: "Ein paar Fragen, dann ist dein Sovereign Gate bereit. Alles ab hier kannst du überspringen und später in den Einstellungen ändern.",
  setupDoneTitle: "Fertig!", setupDoneText: "Dein Sovereign Gate zeigt jetzt Uhr, Wetter und deinen Fortschritt.", setupDoneHint: "Alles Weitere findest du in den Einstellungen.",
  setupTray: "Die App startet ab jetzt im Tray, wenn das Sovereign Gate angesteckt ist.",
  back: "Zurück", skip: "Überspringen", next: "Weiter", letsGo: "Los geht's",
  setupRow: "Sovereign Gate einrichten", setupRowHint: "Führt Schritt für Schritt durch Profil, WLAN, Wetter und Kalender.", setupStart: "Einrichtung starten",
  writing: "Schreiben", goal: "Tagesziel", goalHint: "Vergangene Tage behalten ihr Ergebnis.", words: "Wörter",
  newDay: "Neuer Tag beginnt um", newDayHint: "Schreiben vor dieser Uhrzeit zählt zum Vortag.",
  counting: "Zählen", on: "An", off: "Aus", paused: "Pausiert",
  fullscreen: "Vollbild-Apps", fullscreenHint: "Spiele und Videos.", hidePause: "Ausblenden und pausieren", keepShowing: "Weiter anzeigen",
  autostart: "Mit Windows starten", hotkey: "Strg+Alt+W wechselt zwischen groß, klein und Tray. Doppelklick auf den kleinen Modus öffnet wieder das große Fenster.",
  profile: "Profil", nickname: "Spitzname", nicknameHint: "Damit begrüßt dich das Sovereign Gate.",
  profiles: "Profile auf dem Sovereign Gate", profilesHint: "Jeder Spitzname hat dort seinen eigenen Fortschritt. Klick wählt das Profil dieses PCs.",
  newProfile: "+ Neues Profil", add: "Hinzufügen", removeProfile: "Profil entfernen",
  areYou: "Bist du {name}?", thatsMe: "Das bin ich", someoneElse: "Jemand anderes", someoneElseHint: "Ein neues Profil mit eigenem Fortschritt.",
  newNickname: "Neuer Spitzname",
  desk: "Sovereign Gate", showPreview: "Vorschau anzeigen", showPreviewHint: "Oben in diesem Fenster.",
  idleScreen: "Anzeige ohne Tippen", idleScreenHint: "Läuft Musik, zeigt es die. KEY wechselt jederzeit.", idleClock: "Uhr", idleCalendar: "Kalender",
  viewAuto: "Automatisch", viewClock: "Uhr", viewCalendar: "Kalender", viewMusic: "Musik",
  ritualScreens: "Ritual:", rtFocus: "Fokus", rtEnd: "Ende", rankScreens: "Aufstieg:",
  statusScreens: "Status:", stHello: "Neu", stInstall: "Ohne App", stSetup: "Einrichtung", stConnecting: "Verbinde", stUpdate: "Update",
  language: "Sprache", languageHint: "Für das Sovereign Gate und diese Einstellungen.",
  night: "Nacht", nightHint: "Die Figur schläft, der Mond ersetzt die Sonne.", from: "von", to: "bis",
  goalDays: "Zieltage im Kalender markieren",
  wifi: "WLAN", network: "Netzwerk", networkHint: "Netzwerke in der Nähe. Das Sovereign Gate kann nur 2,4 GHz.",
  pick: "Netzwerk wählen …", only5: "nur 5 GHz, geht nicht", thisPc: "dieser PC", otherNet: "Anderes Netzwerk …",
  rescan: "Neu suchen", searching: "Suche …", networkName: "Netzwerkname", password: "Passwort",
  passwordTyped: "eingegeben, wird nicht gespeichert", passwordPc: "kommt von diesem PC", save: "Speichern",
  noWifi: "Dieser PC hat kein WLAN. Wähle „Anderes Netzwerk“ und tippe den Namen ein.",
  noPermission: "Windows zeigt Netzwerke in der Nähe nur, wenn Desktop-Apps den Standort verwenden dürfen.",
  openLocation: "Standort-Einstellungen öffnen",
  takeOver: "Oder das Netzwerk dieses PCs übernehmen", takeOverHint: "Nur wenn du den Knopf drückst.",
  takeOverBtn: "Übernehmen", takenWith: "Übernommen.", takenWithout: "Übernommen. Windows gibt das Passwort nicht heraus, bitte tippe es ein.",
  notConnected: "Dieser PC ist gerade mit keinem WLAN verbunden.",
  onDisplay: "Auf dem Sovereign Gate", onDisplayHint: "Nicht verbunden: Das Sovereign Gate ist nicht angeschlossen.", send: "Ans Sovereign Gate senden",
  boardUsb: "Verbunden über USB.", boardOnline: "Verbunden über USB. Das Sovereign Gate ist im WLAN.", boardWifi: "Verbunden über WLAN. Ein neues Netz geht nur über USB.", boardUpdating: "Neue Firmware wird aufgespielt … {p} %", boardFirmware: "Firmware {v}.", sent: "Gesendet.",
  noNetwork: "Wähle zuerst ein Netzwerk.", noPassword: "Bitte tippe das Passwort ein. Es wird nicht gespeichert.",
  noAnswer: "Das Sovereign Gate antwortet nicht.", refused: "Das kann das Sovereign Gate noch nicht", resetDone: "Das Sovereign Gate ist zurückgesetzt.",
  weather: "Wetter", place: "Ort", noPlace: "Kein Ort gewählt", searchPlace: "Ort suchen", search: "Suchen", nothingFound: "Nichts gefunden", searchFailed: "Suche fehlgeschlagen",
  calendars: "Kalender", findLink: "So findest du deinen privaten Link", other: "Andere",
  calName: "Name, z. B. Arbeit", calLink: "Privater Link (iCal / ICS)", noCalendars: "Noch kein Kalender hinzugefügt.",
  rename: "Bearbeiten", saveName: "Speichern", cancel: "Abbrechen", deleteCal: "Kalender löschen", deleteAsk: "Nochmal klicken zum Löschen",
  weatherProblem: "Wetter",
  resetDisplay: "Sovereign Gate zurücksetzen", resetDisplayText: "Löscht WLAN, Kalender und Profile auf dem Sovereign Gate.",
  resetBtn: "Zurücksetzen …", resetSure: "Wirklich zurücksetzen?", displayMissing: "Das Sovereign Gate ist nicht angeschlossen.",
  app: "App", version: "Version", checkUpdate: "Nach Updates suchen", checking: "Suche …", upToDate: "Das ist die neueste Version.",
  updateReady: "ist da", install: "Installieren", installing: "Lädt …", installHint: "Die App schließt sich kurz und startet neu. Dein Fortschritt bleibt.",
  updateFailed: "Hat nicht geklappt",
  binTip: "Diese Einstellungen zurücksetzen", binAsk: "Nochmal klicken zum Zurücksetzen",
};
type Texts = typeof DE;

const EN: Texts = {
  title: "AcademyTyper – Settings",
  setupTitle: "AcademyTyper – Set up the Sovereign Gate", setupStep: "Set up the Sovereign Gate · Step", setupFound: "Sovereign Gate found",
  setupIntro: "A few questions and your Sovereign Gate is ready. You can skip everything from here on and change it later in the settings.",
  setupDoneTitle: "Done!", setupDoneText: "Your Sovereign Gate now shows the clock, the weather and your progress.", setupDoneHint: "Everything else is in the settings.",
  setupTray: "From now on the app starts in the tray while the Sovereign Gate is plugged in.",
  back: "Back", skip: "Skip", next: "Next", letsGo: "Let's go",
  setupRow: "Set up the Sovereign Gate", setupRowHint: "Goes step by step through profile, Wi-Fi, weather and calendars.", setupStart: "Start setup",
  writing: "Writing", goal: "Daily goal", goalHint: "Past days keep their result.", words: "words",
  newDay: "New day starts at", newDayHint: "Writing before this hour counts for the day before.",
  counting: "Counting", on: "On", off: "Off", paused: "Paused",
  fullscreen: "Fullscreen apps", fullscreenHint: "Games and videos.", hidePause: "Hide and pause", keepShowing: "Keep showing",
  autostart: "Start with Windows", hotkey: "Ctrl+Alt+W switches between full, small and tray. Double-click small mode to open the big window again.",
  profile: "Profile", nickname: "Nickname", nicknameHint: "The Sovereign Gate greets you with it.",
  profiles: "Profiles on the Sovereign Gate", profilesHint: "Each nickname keeps its own progress there. A click picks this PC's profile.",
  newProfile: "+ New profile", add: "Add", removeProfile: "Remove profile",
  areYou: "Are you {name}?", thatsMe: "That's me", someoneElse: "Someone else", someoneElseHint: "A new profile with its own progress.",
  newNickname: "New nickname",
  desk: "Sovereign Gate", showPreview: "Show the preview", showPreviewHint: "At the top of this window.",
  idleScreen: "When nobody types", idleScreenHint: "Music still shows while it plays. KEY switches any time.", idleClock: "Clock", idleCalendar: "Calendar",
  viewAuto: "Automatic", viewClock: "Clock", viewCalendar: "Calendar", viewMusic: "Music",
  ritualScreens: "Ritual:", rtFocus: "Focus", rtEnd: "End", rankScreens: "Rank up:",
  statusScreens: "Status:", stHello: "New", stInstall: "No app", stSetup: "Setup", stConnecting: "Connecting", stUpdate: "Update",
  language: "Language", languageHint: "For the Sovereign Gate and these settings.",
  night: "Night", nightHint: "The character sleeps, the moon replaces the sun.", from: "from", to: "to",
  goalDays: "Mark goal days in the calendar",
  wifi: "Wi-Fi", network: "Network", networkHint: "Networks nearby. The Sovereign Gate only works with 2.4 GHz.",
  pick: "Pick a network …", only5: "5 GHz only, won't work", thisPc: "this PC", otherNet: "Other network …",
  rescan: "Search again", searching: "Searching …", networkName: "Network name", password: "Password",
  passwordTyped: "entered, not saved", passwordPc: "comes from this PC", save: "Save",
  noWifi: "This PC has no Wi-Fi. Pick \"Other network\" and type the name.",
  noPermission: "Windows only shows networks nearby when desktop apps may use the location.",
  openLocation: "Open location settings",
  takeOver: "Or take over this PC's network", takeOverHint: "Only when you press the button.",
  takeOverBtn: "Take over", takenWith: "Taken over.", takenWithout: "Taken over. Windows doesn't hand out the password, please type it.",
  notConnected: "This PC isn't connected to any Wi-Fi right now.",
  onDisplay: "On the Sovereign Gate", onDisplayHint: "Not connected: the Sovereign Gate isn't plugged in.", send: "Send to the Sovereign Gate",
  boardUsb: "Connected over USB.", boardOnline: "Connected over USB. The Sovereign Gate is on Wi-Fi.", boardWifi: "Connected over Wi-Fi. A new network needs USB.", boardUpdating: "Installing new firmware … {p} %", boardFirmware: "Firmware {v}.", sent: "Sent.",
  noNetwork: "Pick a network first.", noPassword: "Please type the password. It isn't saved.",
  noAnswer: "The Sovereign Gate doesn't answer.", refused: "The Sovereign Gate can't do that yet", resetDone: "The Sovereign Gate is reset.",
  weather: "Weather", place: "Place", noPlace: "No place picked", searchPlace: "Search a place", search: "Search", nothingFound: "Nothing found", searchFailed: "Search failed",
  calendars: "Calendars", findLink: "How to find your private link", other: "Other",
  calName: "Name, e.g. Work", calLink: "Private link (iCal / ICS)", noCalendars: "No calendar added yet.",
  rename: "Edit", saveName: "Save", cancel: "Cancel", deleteCal: "Delete calendar", deleteAsk: "Click again to delete",
  weatherProblem: "Weather",
  resetDisplay: "Reset the Sovereign Gate", resetDisplayText: "Forgets Wi-Fi, calendars and profiles on the Sovereign Gate.",
  resetBtn: "Reset …", resetSure: "Really reset?", displayMissing: "The Sovereign Gate isn't plugged in.",
  app: "App", version: "Version", checkUpdate: "Check for updates", checking: "Checking …", upToDate: "This is the newest version.",
  updateReady: "is out", install: "Install", installing: "Downloading …", installHint: "The app closes for a moment and starts again. Your progress stays.",
  updateFailed: "Didn't work",
  binTip: "Reset these settings", binAsk: "Click again to reset",
};

/** Where to find the private calendar link in each service (text guides, no screenshots). */
const GUIDES: Record<Lang, Record<string, string[]>> = {
  de: {
    Google: [
      "Google Kalender im Browser öffnen (calendar.google.com).",
      "Einstellungen (Zahnrad) → unter „Einstellungen für meine Kalender“ deinen Kalender anklicken.",
      "Zu „Kalender integrieren“ scrollen und die „Privatadresse im iCal-Format“ kopieren.",
      "Halte diesen Link geheim: Wer ihn hat, kann den Kalender lesen.",
    ],
    Outlook: [
      "Outlook im Web öffnen (outlook.live.com oder outlook.office.com).",
      "Einstellungen (Zahnrad) → Kalender → Freigegebene Kalender.",
      "Unter „Kalender veröffentlichen“ den Kalender und „Kann alle Details anzeigen“ wählen, dann „Veröffentlichen“.",
      "Den ICS-Link kopieren. (Bei Firmenkonten ist das Veröffentlichen manchmal abgeschaltet.)",
    ],
    Apple: [
      "Die Kalender-App auf einem Mac öffnen (oder icloud.com/calendar).",
      "Rechtsklick auf den Kalender → Kalender teilen → „Öffentlicher Kalender“ anhaken.",
      "Den Link kopieren (er beginnt mit webcal://).",
      "Wer diesen Link hat, kann den Kalender lesen, also halte ihn geheim.",
    ],
    Other: [
      "Die meisten Kalenderdienste können einen Kalender als ICS- oder webcal-Link herausgeben.",
      "Such in den Einstellungen nach „Abonnieren“, „Veröffentlichen“ oder „iCal“ und füg den Link hier ein.",
    ],
  },
  en: {
    Google: [
      "Open Google Calendar in a browser (calendar.google.com).",
      "Settings (gear icon) → under \"Settings for my calendars\" click your calendar.",
      "Scroll to \"Integrate calendar\" and copy \"Secret address in iCal format\".",
      "Keep this link private: anyone who has it can read the calendar.",
    ],
    Outlook: [
      "Open Outlook on the web (outlook.live.com or outlook.office.com).",
      "Settings (gear icon) → Calendar → Shared calendars.",
      "Under \"Publish a calendar\" pick the calendar and \"Can view all details\", then Publish.",
      "Copy the ICS link. (Work accounts may have publishing turned off.)",
    ],
    Apple: [
      "Open the Calendar app on a Mac (or icloud.com/calendar).",
      "Right-click the calendar → Share Calendar → tick \"Public Calendar\".",
      "Copy the link (it starts with webcal://).",
      "Anyone who has this link can read the calendar, so keep it private.",
    ],
    Other: [
      "Most calendar services can give out a calendar as an ICS or webcal link.",
      "Look for \"subscribe\", \"publish\" or \"iCal\" in its settings and paste the link here.",
    ],
  },
};

const W = 400;
const H = 300;
const PAPER = [0xc9, 0xcc, 0xc3];
const INK = [0x24, 0x27, 0x25];

/** The bin on the red reset buttons (9 x 10). */
const BIN = ["...###...", "#########", ".........", ".#######.", ".#.#.#.#.", ".#.#.#.#.", ".#.#.#.#.", ".#.#.#.#.", ".#######.", "........."];

const CSS = `
@font-face { font-family: "Jersey10"; src: url("/fonts/Jersey10-Regular.ttf"); }
:root { --paper: #eee0c2; --ink: #33285a; --red: #a3302a; }
html, body { background: var(--paper); color: var(--ink); overflow: auto; user-select: text; }
#settings { padding: 16px 22px 28px; font: 20px "Jersey10", monospace; letter-spacing: .3px; max-width: 760px; margin: 0 auto; }
#settings .section { margin-bottom: 24px; }
#settings h2 { font: 28px "Jersey10", monospace; margin: 0 0 8px; border-bottom: 3px solid var(--ink); padding-bottom: 2px; display: flex; justify-content: space-between; align-items: center; }
#settings .row { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 7px 0; border-top: 1px dotted var(--ink); }
#settings .row.first, #settings h2 + .row { border-top: 0; }
#settings .label { flex: 1; }
#settings .hint { display: block; opacity: .7; font-size: 16px; }
#settings .ctrl { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; justify-content: flex-end; }
#settings button, #settings select, #settings input { font: 18px "Jersey10", monospace; color: var(--ink); background: var(--paper); border: 2px solid var(--ink); border-radius: 0; padding: 2px 8px; }
#settings button { cursor: pointer; }
#settings button:disabled { opacity: .45; cursor: default; }
#settings button.on { background: var(--ink); color: var(--paper); }
#settings .row.add input#calname { width: 200px; }
#settings .row.add input#calurl { flex: 1; width: auto; }
#settings .row.add { justify-content: flex-start; gap: 6px; }
#settings .row.calendar .label { font-size: 22px; }
#settings .row.calendar input#calrename { width: 230px; }
#settings input[type=text], #settings input[type=password] { width: 230px; }
#settings select.wifi { width: 300px; }
#settings .value { min-width: 90px; text-align: center; }
#settings .preview { margin-bottom: 20px; text-align: center; }
#settings .stepline { font-size: 16px; opacity: .7; margin-bottom: 6px; }
#settings .foot { display: flex; justify-content: space-between; align-items: center; border-top: 3px solid var(--ink); padding-top: 10px; margin-top: 4px; }
#settings .foot button.on { padding: 2px 14px; }
#settings .preview .ctrl.small { margin-top: 6px; font-size: 16px; }
#settings .preview .ctrl.small button { font-size: 15px; padding: 1px 6px; }
#settings .preview canvas { width: 600px; max-width: 100%; image-rendering: pixelated; border: 8px solid #2b2b2b; border-radius: 6px; display: block; margin: 0 auto 8px; }
#settings .guide { margin: 6px 0 8px 18px; padding: 0; font-size: 18px; }
#settings .danger { border-color: var(--red); color: var(--red); }
#settings .problem { color: var(--red); font-size: 16px; }
#settings .note { font-size: 16px; opacity: .8; padding: 4px 0; }
#settings .results button { display: block; margin: 4px 0 0 auto; text-align: right; }
#settings .bin { width: 30px; height: 26px; padding: 0; border: 2px solid var(--red); background: var(--red); display: inline-flex; align-items: center; justify-content: center; position: relative; }
#settings .bin canvas { image-rendering: pixelated; width: 18px; height: 20px; }
#settings .bin.armed { background: var(--paper); }
#settings .bin .ask { position: absolute; right: 36px; white-space: nowrap; font: 16px "Jersey10", monospace; color: var(--red); }
#settings .x { padding: 2px 6px; margin-left: -6px; border-left: 0; }
#settings [hidden] { display: none !important; }
`;

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const pad = (n: number) => String(n).padStart(2, "0");
const shiftTime = (t: string, mins: number) => {
  const [h, m] = t.split(":").map(Number);
  const v = ((((h || 0) * 60 + (m || 0) + mins) % 1440) + 1440) % 1440;
  return `${pad(Math.floor(v / 60))}:${pad(v % 60)}`;
};
const bars = (signal: number) => ["▂", "▂▄", "▂▄▆", "▂▄▆█"][Math.min(3, Math.floor(signal / 26))];

type Section = "preview" | "writing" | "profile" | "desk" | "wifi" | "weather" | "calendars" | "reset" | "app"
  | "setupHead" | "setupLang" | "setupDone" | "setupFoot";
const SECTIONS: Section[] = ["preview", "writing", "profile", "desk", "wifi", "weather", "calendars", "reset", "app"];
/** The setup window: always its head and foot, and one step's sections in between. */
const SETUP_SECTIONS: Section[] = ["setupHead", "setupLang", "profile", "wifi", "weather", "calendars", "setupDone", "setupFoot"];
const SETUP_STEPS: Section[][] = [["setupLang", "profile"], ["wifi"], ["weather"], ["calendars"], ["setupDone"]];

export async function startSettings(root: HTMLElement): Promise<void> {
  const style = document.createElement("style");
  style.textContent = CSS;
  document.head.appendChild(style);

  const setupMode = getCurrentWindow().label === "setup";
  const LIST = setupMode ? SETUP_SECTIONS : SECTIONS;
  let step = 0;
  let app: Settings = (await getSnapshot()).settings;
  let desk = await invoke<DeskSettings>("desk_settings");
  let wifi = await invoke<WifiStatus | null>("wifi_status");
  let link = await invoke<LinkStatus | null>("desk_link_status");
  /** What came of the last "Send to the Sovereign Gate". */
  let sendNote = "";
  let networks: Network[] = [];
  let wifiError: string | null = null;
  let wifiNote = "";
  let takeNote = "";
  let otherNetwork = false;
  let view: View = "auto";
  // Which rank's animation the rank-up preview plays (1 = Mage ... 8 = Pinnacle mage).
  let previewRank: number | null = null;
  let service = "Google";
  let places: Place[] | null = null;
  /** Why the last place search failed (not reached, a bad answer), if it did. */
  let placeError: string | null = null;
  let addingProfile = false;
  /** Problems from the last fetch: (calendar URL or "weather", message). */
  let problems: [string, string][] = [];
  /** The calendar whose name is being edited. */
  let editing: number | null = null;
  /** What is waiting for its second click (a reset or a delete), see `confirmTwice`. */
  let armed: string | null = null;
  let armedTimer = 0;
  let resetNote = "";
  const version = await invoke<string>("app_version");
  /** Where the update is: not looked for yet, looking, none, a newer version, installing, or failed. */
  let update: { state: "idle" | "checking" | "none" | "installing" } | { state: "ready"; version: string } | { state: "failed"; error: string } = { state: "idle" };
  /** Everything typed into the page's text fields, by field id: a redraw never loses it. */
  const drafts: Record<string, string> = {};

  const debugView = await debugEnv("desk");
  if (debugView) {
    desk.showPreview = true;
    if (["clock", "calendar", "academy", "music", "hello", "install", "setup", "connecting", "update", "ritual", "ritualEnd", "rankUp"].includes(debugView)) view = debugView as View;
  }

  const t = () => (desk.language === "en" ? EN : DE);

  // ------------------------------------------------------------------------------- saving

  const saveApp = async (patch: Partial<Settings>) => {
    await updateSettings(patch);
    app = (await getSnapshot()).settings;
    render("writing");
  };
  /** Saves display settings and redraws the sections that show them (all of them without any). */
  const saveDesk = async (patch: Partial<DeskSettings>, ...sections: Section[]) => {
    desk = { ...desk, ...patch };
    render(...sections);
    await invoke("desk_update_settings", { settings: desk });
    desk = await invoke<DeskSettings>("desk_settings");
    render(...sections);
  };
  const reload = async () => {
    app = (await getSnapshot()).settings;
    desk = await invoke<DeskSettings>("desk_settings");
    wifi = await invoke<WifiStatus | null>("wifi_status");
    for (const key of Object.keys(drafts)) delete drafts[key];
    render();
  };
  const loadNetworks = async (rescan: boolean) => {
    wifiNote = rescan ? t().searching : "";
    render("wifi");
    try {
      networks = await invoke<Network[]>("wifi_networks", { rescan });
      wifiError = null;
    } catch (e) {
      networks = [];
      wifiError = String(e);
    }
    wifiNote = "";
    render("wifi");
  };
  /** Problems with the weather or a calendar link, after each fetch in the background. */
  const loadProblems = async () => {
    const next = await invoke<[string, string][]>("desk_problems");
    if (JSON.stringify(next) === JSON.stringify(problems)) return;
    problems = next;
    render("weather", "calendars");
  };

  // ------------------------------------------------------------------------------- page

  root.innerHTML = `<div id="settings">${LIST.map((s) => `<div data-section="${s}"></div>`).join("")}</div>`;
  const page = root.querySelector<HTMLElement>("#settings")!;
  let canvas: HTMLCanvasElement | null = null;

  const draft = (id: string, saved = "") => esc(drafts[id] ?? saved);
  function section(id: Section | null, title: string, body: string): string {
    return `<div class="section"><h2><span>${title}</span>${id && !setupMode ? bin(`bin:${id}`, t().binTip) : ""}</h2>${body}</div>`;
  }
  /** A red bin button; armed (waiting for the second click) it says so next to it. */
  const bin = (key: string, tip: string) =>
    `<button class="bin ${armed === key ? "armed" : ""}" data-confirm="${key}" title="${esc(tip)}">${armed === key ? `<span class="ask">${esc(key.startsWith("cal:") ? t().deleteAsk : t().binAsk)}</span>` : ""}</button>`;
  const row = (label: string, hint: string | null, ctrl: string, cls = "") =>
    `<div class="row ${cls}"><span class="label">${label}${hint ? `<span class="hint">${hint}</span>` : ""}</span><span class="ctrl">${ctrl}</span></div>`;
  const chip = (act: string, text: string, on: boolean) => `<button data-act="${act}" class="${on ? "on" : ""}">${esc(text)}</button>`;
  const problem = (msg: string) => `<div class="problem">${esc(msg)}</div>`;

  const build: Record<Section, (T: Texts) => string> = {
    preview: (T) => {
      if (!desk.showPreview) return "";
      const views: [View, string][] = [["auto", T.viewAuto], ["clock", T.viewClock], ["calendar", T.viewCalendar], ["academy", "AcademyTyper"], ["music", T.viewMusic]];
      const statuses: [View, string][] = [["hello", T.stHello], ["install", T.stInstall], ["setup", T.stSetup], ["connecting", T.stConnecting], ["update", T.stUpdate]];
      const rituals: [View, string][] = [["ritual", T.rtFocus], ["ritualEnd", T.rtEnd]];
      const chips = (list: [View, string][]) => list.map(([v, name]) => chip(`view:${v}`, name, v === view)).join("");
      return `<div class="preview"><canvas width="${W}" height="${H}"></canvas><div class="ctrl" style="justify-content:center">${chips(views)}</div><div class="ctrl small" style="justify-content:center">${T.ritualScreens} ${chips(rituals)} &nbsp; ${T.rankScreens} ${["I", "II", "III", "IV", "V", "VI", "VII", "VIII"].map((n, i) => chip(`rankview:${i + 1}`, n, view === "rankUp" && previewRank === i + 1)).join("")} &nbsp; ${T.statusScreens} ${chips(statuses)}</div></div>`;
    },

    writing: (T) => section("writing", T.writing, [
      row(T.goal, T.goalHint, `${chip("goal:-", "−", false)}<span class="value">${fmt(app.dailyGoal)} ${T.words}</span>${chip("goal:+", "+", false)}`),
      row(T.newDay, T.newDayHint, `${chip("day:-", "−", false)}<span class="value">${pad(app.dayRolloverHour)}:00</span>${chip("day:+", "+", false)}`),
      row(T.counting, null, chip("paused:0", T.on, !app.paused) + chip("paused:1", T.paused, app.paused)),
      row(T.fullscreen, T.fullscreenHint, chip("fs:1", T.hidePause, app.fullscreenAutoHide) + chip("fs:0", T.keepShowing, !app.fullscreenAutoHide)),
      row(T.autostart, null, chip("auto:1", T.on, app.startWithWindows) + chip("auto:0", T.off, !app.startWithWindows)),
      `<div class="note">${T.hotkey}</div>`,
    ].join("")),

    profile: (T) => {
      const onBoard = link?.profiles ?? [];
      // A new PC in the setup: the display's profiles first ("Are you Alex? 12,345 words").
      if (setupMode && !desk.nickname && onBoard.length && !addingProfile) {
        return section("profile", T.profile, [
          ...onBoard.map((b, i) => row(esc(T.areYou.replace("{name}", b.name)), `${fmt(b.words)} ${T.words}`, chip(`profile:${encodeURIComponent(b.name)}`, T.thatsMe, true), i === 0 ? "first" : "")),
          row(T.someoneElse, T.someoneElseHint, chip("profile-new", T.newNickname, false)),
        ].join(""));
      }
      // This PC's list and the display's, each name once; the display's can't be removed here.
      const known = (list: string[], p: string) => list.some((q) => q.toLowerCase() === p.toLowerCase());
      const local = desk.profiles.filter((p) => p !== desk.nickname);
      const boardOnly = onBoard.map((b) => b.name).filter((p) => !known([desk.nickname, ...local], p));
      const chips = [
        ...(desk.nickname ? [chip("noop", desk.nickname, true)] : []),
        ...local.map((p) => known(onBoard.map((b) => b.name), p) ? chip(`profile:${encodeURIComponent(p)}`, p, false)
          : `${chip(`profile:${encodeURIComponent(p)}`, p, false)}<button class="x" data-act="unprofile:${encodeURIComponent(p)}" title="${esc(T.removeProfile)}">x</button>`),
        ...boardOnly.map((p) => chip(`profile:${encodeURIComponent(p)}`, p, false)),
        addingProfile ? `<input type="text" id="newprofile" maxlength="24" value="${draft("newprofile")}">${chip("profile-add", T.add, false)}` : chip("profile-new", T.newProfile, false),
      ].join("");
      return section("profile", T.profile, [
        row(T.nickname, T.nicknameHint, `<input type="text" id="nick" maxlength="24" value="${draft("nick", desk.nickname)}">`),
        row(T.profiles, T.profilesHint, chips),
      ].join(""));
    },

    desk: (T) => section("desk", T.desk, [
      row(T.showPreview, T.showPreviewHint, chip("preview:1", T.on, desk.showPreview) + chip("preview:0", T.off, !desk.showPreview)),
      row(T.language, T.languageHint, chip("lang:de", "Deutsch", desk.language !== "en") + chip("lang:en", "English", desk.language === "en")),
      row(T.night, T.nightHint, `${T.from} ${chip("nf:-", "−", false)}<span class="value" style="min-width:56px">${desk.nightFrom}</span>${chip("nf:+", "+", false)} ${T.to} ${chip("nt:-", "−", false)}<span class="value" style="min-width:56px">${desk.nightTo}</span>${chip("nt:+", "+", false)}`),
      row(T.idleScreen, T.idleScreenHint, chip("idle:clock", T.idleClock, desk.idleScreen !== "calendar") + chip("idle:calendar", T.idleCalendar, desk.idleScreen === "calendar")),
      row(T.goalDays, null, chip("goals:1", T.on, desk.showGoalMarkers) + chip("goals:0", T.off, !desk.showGoalMarkers)),
      row(T.setupRow, T.setupRowHint, chip("open-setup", T.setupStart, false)),
    ].join("")),

    wifi: (T) => {
      const stored = wifi?.ssid ?? "";
      const known = networks.some((n) => n.ssid === stored);
      const options = [
        `<option value="" ${!stored && !otherNetwork ? "selected" : ""} disabled>${esc(T.pick)}</option>`,
        ...(stored && !known ? [`<option value="${esc(stored)}" ${!otherNetwork ? "selected" : ""}>${esc(stored)}</option>`] : []),
        ...networks.map((n) => {
          const extra = !n.usable ? ` (${T.only5})` : n.connected ? ` (${T.thisPc})` : "";
          return `<option value="${esc(n.ssid)}" ${n.ssid === stored && !otherNetwork ? "selected" : ""} ${n.usable ? "" : "disabled"}>${esc(n.ssid)}${esc(extra)}  ${bars(n.signal)}</option>`;
        }),
        `<option value="\u0000other" ${otherNetwork ? "selected" : ""}>${esc(T.otherNet)}</option>`,
      ].join("");
      const trouble = wifiError === "no-permission"
        ? `<div class="problem">${T.noPermission} <button data-act="location">${T.openLocation}</button></div>`
        : wifiError === "no-wifi" ? `<div class="note">${T.noWifi}</div>`
        : wifiError ? problem(wifiError) : "";
      const connected = networks.find((n) => n.connected);
      return section("wifi", T.wifi, [
        row(T.network, T.networkHint, `<select class="wifi" id="wifisel">${options}</select><button data-act="rescan" ${wifiNote ? "disabled" : ""}>${esc(wifiNote || T.rescan)}</button>`),
        trouble,
        otherNetwork ? row(T.networkName, null, `<input type="text" id="ssid" maxlength="32" value="${draft("ssid", stored)}">`) : "",
        row(T.password, null, `<input type="password" id="wifipw" maxlength="63" value="${draft("wifipw")}" placeholder="${wifi?.password === "pc" ? esc(T.passwordPc) : wifi?.password === "typed" ? esc(T.passwordTyped) : ""}">${chip("wifi-save", T.save, false)}`),
        row(T.takeOver, T.takeOverHint, chip("takeover", connected ? `„${connected.ssid}“ ${T.takeOverBtn.toLowerCase()}` : T.takeOverBtn, false)),
        takeNote ? `<div class="note">${esc(takeNote)}</div>` : "",
        row(T.onDisplay, link ? (link.updating != null ? T.boardUpdating.replace("{p}", String(link.updating)) : (link.wifi ? T.boardWifi : link.online ? T.boardOnline : T.boardUsb) + (link.firmware ? " " + T.boardFirmware.replace("{v}", link.firmware) : "")) : T.onDisplayHint, `<button data-act="wifi-send" ${link ? "" : "disabled"}>${esc(T.send)}</button>`),
        sendNote ? `<div class="note">${esc(sendNote)}</div>` : "",
      ].join(""));
    },

    weather: (T) => {
      const results = places === null ? "" : places.length === 0
        ? `<div class="note" style="text-align:right">${T.nothingFound}</div>`
        : `<div class="results">${places.map((p, i) => chip(`place:${i}`, p.name, false)).join("")}</div>`;
      const trouble = problems.find(([what]) => what === "weather");
      return section("weather", T.weather, [
        row(T.place, desk.place ? esc(desk.place.name) : T.noPlace, `<input type="text" id="placeq" value="${draft("placeq")}" placeholder="${esc(T.searchPlace)}">${chip("place-search", T.search, false)}`),
        results,
        placeError ? problem(`${T.searchFailed}: ${placeError}`) : "",
        trouble ? problem(`${T.weatherProblem}: ${trouble[1]}`) : "",
      ].join(""));
    },

    calendars: (T) => {
      const services = ["Google", "Outlook", "Apple", "Other"];
      const list = desk.calendars.map((c, i) => {
        const trouble = problems.find(([what]) => what === c.url);
        let host = "";
        try {
          host = new URL(c.url.replace(/^webcal:/i, "https:")).host;
        } catch {
          // shown without its address
        }
        const name = editing === i
          ? `<input type="text" id="calrename" maxlength="40" value="${draft("calrename", c.name)}">${chip(`cal-save:${i}`, T.saveName, false)}${chip("cal-cancel", T.cancel, false)}`
          : `${armed === `cal:${i}` ? "" : chip(`cal-edit:${i}`, T.rename, false)}${bin(`cal:${i}`, T.deleteCal)}`;
        return `<div class="row calendar"><span class="label">${editing === i ? "" : esc(c.name)}<span class="hint">${esc(host)}</span></span><span class="ctrl">${name}</span></div>${trouble ? problem(trouble[1]) : ""}`;
      });
      return section("calendars", T.calendars, [
        row(T.findLink, null, `<select id="service">${services.map((s) => `<option value="${s}" ${s === service ? "selected" : ""}>${s === "Other" ? T.other : s}</option>`).join("")}</select>`),
        `<ol class="guide">${GUIDES[desk.language === "en" ? "en" : "de"][service].map((s) => `<li>${esc(s)}</li>`).join("")}</ol>`,
        `<div class="row add"><input type="text" id="calname" maxlength="40" value="${draft("calname")}" placeholder="${esc(T.calName)}"><input type="text" id="calurl" value="${draft("calurl")}" placeholder="${esc(T.calLink)}">${chip("cal-add", T.add, false)}</div>`,
        list.length ? list.join("") : `<div class="note">${T.noCalendars}</div>`,
      ].join(""));
    },

    reset: (T) => section(null, T.resetDisplay, [
      row(T.resetDisplayText, null, `<button class="danger" data-confirm="display-reset">${armed === "display-reset" ? T.resetSure : T.resetBtn}</button>`, "first"),
      resetNote ? `<div class="note">${esc(resetNote)}</div>` : "",
    ].join("")),

    setupHead: (T) => `<div class="stepline">${T.setupStep} ${step + 1}/${SETUP_STEPS.length}</div>`,
    setupLang: (T) => section(null, T.setupFound, [
      `<div class="note">${T.setupIntro}</div>`,
      row(T.language, T.languageHint, chip("lang:de", "Deutsch", desk.language !== "en") + chip("lang:en", "English", desk.language === "en")),
    ].join("")),
    setupDone: (T) => section(null, T.setupDoneTitle, [row(T.setupDoneText, T.setupDoneHint, "", "first"), row(T.setupTray, null, "")].join("")),
    setupFoot: (T) => {
      const last = step === SETUP_STEPS.length - 1;
      const back = step > 0 ? chip("step:back", T.back, false) : "<span></span>";
      const skip = step > 0 && !last ? chip("step:next", T.skip, false) : "";
      const next = last ? chip("setup-finish", T.letsGo, true) : chip("step:next", T.next, true);
      return `<div class="foot">${back}<span class="ctrl">${skip}${next}</span></div>`;
    },

    app: (T) => {
      const u = update;
      const ctrl = u.state === "ready" ? chip("update-install", T.install, false)
        : u.state === "installing" ? `<button disabled>${esc(T.installing)}</button>`
        : `<button data-act="update-check" ${u.state === "checking" ? "disabled" : ""}>${esc(u.state === "checking" ? T.checking : T.checkUpdate)}</button>`;
      const hint = u.state === "ready" ? `${esc(u.version)} ${T.updateReady}. ${T.installHint}` : u.state === "none" ? T.upToDate : null;
      return section(null, T.app, [
        row(`${T.version} ${esc(version)}`, hint, ctrl, "first"),
        u.state === "failed" ? problem(`${T.updateFailed}: ${u.error}`) : "",
      ].join(""));
    },
  };

  /** Draws sections again (all of them without any), keeping the focus and the cursor. */
  function render(...sections: Section[]): void {
    const T = t();
    const list = sections.length ? sections : LIST;
    if (!sections.length) {
      const title = setupMode ? T.setupTitle : T.title;
      document.title = title;
      void getCurrentWindow().setTitle(title).catch(() => {});
    }
    const focused = document.activeElement as HTMLInputElement | null;
    const caret = focused && "selectionStart" in focused ? [focused.selectionStart, focused.selectionEnd] : null;
    for (const s of list) {
      // The setup window has only some of the sections.
      const el = page.querySelector<HTMLElement>(`[data-section="${s}"]`);
      if (!el) continue;
      if (setupMode) el.hidden = !["setupHead", "setupFoot", ...SETUP_STEPS[step]].includes(s);
      el.innerHTML = build[s](T);
      el.querySelectorAll<HTMLButtonElement>(".bin").forEach((b) => b.prepend(binCanvas(b.classList.contains("armed") ? "#a3302a" : "#eee0c2")));
      if (s === "preview") canvas = el.querySelector("canvas");
    }
    if (focused?.id && !page.contains(focused)) {
      const again = page.querySelector<HTMLInputElement>(`#${focused.id}`);
      again?.focus();
      if (again && caret && caret[0] !== null) {
        try {
          again.setSelectionRange(caret[0], caret[1]);
        } catch {
          // not a text field
        }
      }
    }
  }

  function binCanvas(colour: string): HTMLCanvasElement {
    const c = document.createElement("canvas");
    c.width = BIN[0].length;
    c.height = BIN.length;
    const g = c.getContext("2d")!;
    g.fillStyle = colour;
    BIN.forEach((r, y) => [...r].forEach((ch, x) => ch === "#" && g.fillRect(x, y, 1, 1)));
    return c;
  }

  // ------------------------------------------------------------------------------- input

  /** The section an armed button sits in. */
  const sectionOf = (key: string): Section => (key === "display-reset" ? "reset" : key.startsWith("cal:") ? "calendars" : (key.slice(4) as Section));

  /** Resets and deletes ask first: the first click arms the button for 4 seconds, a second one acts. */
  function confirmTwice(key: string): void {
    const before = armed;
    clearTimeout(armedTimer);
    if (before === key) {
      armed = null;
      render(sectionOf(key));
      void confirmed(key);
      return;
    }
    armed = key;
    armedTimer = window.setTimeout(() => {
      armed = null;
      resetNote = "";
      render(sectionOf(key));
    }, 4000);
    render(...new Set([sectionOf(key), ...(before ? [sectionOf(before)] : [])]));
  }

  async function confirmed(key: string): Promise<void> {
    if (key === "display-reset") {
      try {
        await invoke("desk_reset_board");
        resetNote = t().resetDone;
      } catch (e) {
        resetNote = boardError(e);
      }
      render("reset");
    } else if (key.startsWith("cal:")) {
      const i = Number(key.slice(4));
      editing = null;
      await saveDesk({ calendars: desk.calendars.filter((_, k) => k !== i) }, "calendars");
    } else {
      const s = key.slice(4);
      if (s === "wifi") otherNetwork = false;
      await invoke("reset_settings", { section: s });
      await reload();
    }
  }

  page.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    const confirm = target.closest<HTMLElement>("[data-confirm]")?.dataset.confirm;
    if (confirm) return confirmTwice(confirm);
    const act = target.closest<HTMLElement>("[data-act]")?.dataset.act;
    if (act) void onAct(act);
  });

  async function onAct(act: string): Promise<void> {
    const [kind, arg = ""] = act.split(/:(.*)/s);
    const T = t();
    switch (kind) {
      case "view": view = arg as View; render("preview"); void draw(); return;
      case "rankview": view = "rankUp"; previewRank = Number(arg); render("preview"); void draw(); return;
      case "goal": return saveApp({ dailyGoal: Math.max(50, app.dailyGoal + (arg === "+" ? 100 : -100)) });
      case "day": return saveApp({ dayRolloverHour: Math.min(12, Math.max(0, app.dayRolloverHour + (arg === "+" ? 1 : -1))) });
      case "paused": return saveApp({ paused: arg === "1" });
      case "fs": return saveApp({ fullscreenAutoHide: arg === "1" });
      case "auto": return saveApp({ startWithWindows: arg === "1" });
      case "preview": await saveDesk({ showPreview: arg === "1" }, "preview", "desk"); void draw(); return;
      case "lang": return saveDesk({ language: arg as Lang });
      case "nf": return saveDesk({ nightFrom: shiftTime(desk.nightFrom, arg === "+" ? 30 : -30) }, "desk");
      case "nt": return saveDesk({ nightTo: shiftTime(desk.nightTo, arg === "+" ? 30 : -30) }, "desk");
      case "goals": return saveDesk({ showGoalMarkers: arg === "1" }, "desk");
      case "idle": return saveDesk({ idleScreen: arg === "calendar" ? "calendar" : "clock" }, "desk");
      case "profile": return saveDesk({ nickname: decodeURIComponent(arg) }, "profile");
      case "unprofile": {
        const name = decodeURIComponent(arg);
        return saveDesk({ profiles: desk.profiles.filter((p) => p !== name) }, "profile");
      }
      case "profile-new": addingProfile = true; render("profile"); page.querySelector<HTMLInputElement>("#newprofile")?.focus(); return;
      case "profile-add": return addProfile();
      case "rescan": return loadNetworks(true);
      case "location": await invoke("open_location_settings"); return;
      case "wifi-save": return saveWifi();
      case "wifi-send": {
        try {
          await invoke("desk_send_wifi");
          sendNote = T.sent;
        } catch (e) {
          sendNote = boardError(e);
        }
        render("wifi");
        return;
      }
      case "takeover": {
        try {
          const st = await invoke<WifiStatus | null>("wifi_take_over");
          wifi = st;
          otherNetwork = false;
          takeNote = st?.password === "pc" ? T.takenWith : T.takenWithout;
        } catch (e) {
          takeNote = String(e) === "not-connected" ? T.notConnected : String(e);
        }
        render("wifi");
        return;
      }
      case "place-search": return searchPlace();
      case "place": {
        const p = places?.[Number(arg)];
        places = null;
        delete drafts.placeq;
        if (p) await saveDesk({ place: p }, "weather");
        return;
      }
      case "cal-add": return addCalendar();
      case "cal-edit": {
        editing = Number(arg);
        delete drafts.calrename;
        render("calendars");
        page.querySelector<HTMLInputElement>("#calrename")?.select();
        return;
      }
      case "cal-save": return renameCalendar();
      case "cal-cancel": editing = null; render("calendars"); return;
      case "open-setup": await invoke("open_setup"); return;
      case "step":
        step = Math.max(0, Math.min(SETUP_STEPS.length - 1, step + (arg === "back" ? -1 : 1)));
        render();
        window.scrollTo(0, 0);
        return;
      case "setup-finish": await getCurrentWindow().close(); return;
      case "update-check": return checkUpdate();
      case "update-install": return installUpdate();
    }
  }

  /** What a refused or failed request to the display means, in words. */
  function boardError(e: unknown): string {
    const T = t();
    const known: Record<string, string> = { "not-connected": T.displayMissing, "no-network": T.noNetwork, "no-password": T.noPassword, "no-answer": T.noAnswer };
    return known[String(e)] ?? `${T.refused} (${String(e)}).`;
  }

  async function checkUpdate(): Promise<void> {
    update = { state: "checking" };
    render("app");
    try {
      const found = await invoke<{ available: string | null }>("check_update");
      update = found.available ? { state: "ready", version: found.available } : { state: "none" };
    } catch (e) {
      update = { state: "failed", error: String(e) };
    }
    render("app");
  }

  /** The update window takes over: it downloads, then the installer closes the app. */
  async function installUpdate(): Promise<void> {
    update = { state: "installing" };
    render("app");
    await invoke("start_update");
  }

  async function addProfile(): Promise<void> {
    const name = (drafts.newprofile ?? "").trim();
    addingProfile = false;
    delete drafts.newprofile;
    if (!name) return render("profile");
    await saveDesk({ profiles: [...desk.profiles, name], nickname: name }, "profile");
  }

  async function addCalendar(): Promise<void> {
    const url = (drafts.calurl ?? "").trim();
    if (!url) {
      page.querySelector<HTMLInputElement>("#calurl")?.focus();
      return;
    }
    const name = (drafts.calname ?? "").trim();
    delete drafts.calname;
    delete drafts.calurl;
    await saveDesk({ calendars: [...desk.calendars, { name, url }] }, "calendars");
  }

  async function renameCalendar(): Promise<void> {
    const i = editing;
    if (i === null) return;
    const name = (drafts.calrename ?? desk.calendars[i].name).trim();
    editing = null;
    delete drafts.calrename;
    await saveDesk({ calendars: desk.calendars.map((c, k) => (k === i && name ? { ...c, name } : c)) }, "calendars");
  }

  async function saveWifi(): Promise<void> {
    const sel = page.querySelector<HTMLSelectElement>("#wifisel")?.value ?? "";
    const ssid = otherNetwork ? (drafts.ssid ?? wifi?.ssid ?? "").trim() : sel;
    if (!ssid) return;
    try {
      wifi = await invoke<WifiStatus | null>("wifi_set", { ssid, password: drafts.wifipw || null });
      otherNetwork = false;
      delete drafts.wifipw;
      delete drafts.ssid;
    } catch (e) {
      wifiError = String(e);
    }
    render("wifi");
  }

  async function searchPlace(): Promise<void> {
    const q = (drafts.placeq ?? "").trim();
    if (!q) return;
    try {
      places = await invoke<Place[]>("desk_search_place", { name: q, language: desk.language });
      placeError = null;
    } catch (e) {
      // A failed search is not "nothing found": say what went wrong.
      places = null;
      placeError = String(e);
    }
    render("weather");
  }

  page.addEventListener("input", (e) => {
    const el = e.target as HTMLInputElement;
    if (el.id) drafts[el.id] = el.value;
  });
  page.addEventListener("change", (e) => {
    const el = e.target as HTMLInputElement;
    if (el.id === "nick") {
      delete drafts.nick;
      void saveDesk({ nickname: el.value }, "profile");
    } else if (el.id === "service") { service = el.value; render("calendars"); }
    else if (el.id === "wifisel") {
      otherNetwork = el.value === "\u0000other";
      if (!otherNetwork && el.value && el.value !== wifi?.ssid) {
        void invoke<WifiStatus | null>("wifi_set", { ssid: el.value, password: null }).then((st) => { wifi = st; render("wifi"); });
      } else render("wifi");
    }
  });
  page.addEventListener("keydown", (e) => {
    const el = e.target as HTMLElement;
    if (e.key === "Escape" && el.id === "calrename") void onAct("cal-cancel");
    if (e.key !== "Enter") return;
    if (el.id === "newprofile") void addProfile();
    else if (el.id === "placeq") void searchPlace();
    else if (el.id === "wifipw" || el.id === "ssid") void saveWifi();
    else if (el.id === "calname" || el.id === "calurl") void addCalendar();
    else if (el.id === "calrename") void renameCalendar();
    else if (el.id === "nick") (el as HTMLInputElement).blur();
  });

  // Changes from elsewhere (tray: pause; the main window) show up here too.
  await onStats((s) => {
    const changed = JSON.stringify(s.settings) !== JSON.stringify(app);
    app = s.settings;
    if (changed) render("writing");
  });
  // The weather or a calendar was fetched in the background.
  await listen("desk", () => void loadProblems());
  // A display was plugged in or out, or said something new about itself.
  await listen("deskLink", async () => {
    link = await invoke<LinkStatus | null>("desk_link_status");
    if (!link) sendNote = "";
    // The display's profiles arrive a moment after it is found.
    render("wifi", "profile");
  });

  // ------------------------------------------------------------------------------- preview

  async function draw(): Promise<void> {
    if (!canvas || !desk.showPreview) return;
    const bits = await invoke<number[]>("desk_frame", { view, rank: previewRank });
    const ctx = canvas.getContext("2d")!;
    const img = ctx.createImageData(W, H);
    for (let i = 0; i < W * H; i++) {
      const c = (bits[i >> 3] >> (7 - (i & 7))) & 1 ? INK : PAPER;
      img.data.set([c[0], c[1], c[2], 255], i * 4);
    }
    ctx.putImageData(img, 0, 0);
  }

  render();
  void loadProblems();
  await loadNetworks(false);
  const debugSection = await debugEnv("settings");
  if (debugSection) page.querySelector(`[data-section="${debugSection}"]`)?.scrollIntoView();
  // Often enough for the writing student and the scrolling song title (the board animates itself);
  // the ritual's shockwave and a new rank run at the board's own faster pace.
  const tick = (): void => {
    const fast = view === "ritualEnd" || view === "rankUp";
    window.setTimeout(() => {
      if (!desk.showPreview || document.hidden) return tick();
      draw().catch(() => {}).finally(tick);
    }, fast ? 40 : 140);
  };
  tick();
}
