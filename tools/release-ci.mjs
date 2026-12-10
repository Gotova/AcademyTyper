// The release workflow's helper (.github/workflows/release.yml); run on GitHub, not by hand.
//
//   node tools/release-ci.mjs check     before the build: the pushed tag must match the version in
//                                       package.json, tauri.conf.json and Cargo.toml
//   node tools/release-ci.mjs manifest  after the build: writes latest.json (what the app's "Check for
//                                       updates" button reads) next to the installer
//
// The release notes are the tag's message (tools/release.mjs makes an annotated tag). Both steps
// write the installer's and latest.json's paths to $GITHUB_OUTPUT for the steps after them.

import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const REPO = "Gotova/AcademyTyper";
const root = join(import.meta.dirname, "..");
const fail = (msg) => {
  console.error(`::error::${msg}`);
  process.exit(1);
};

const tag = process.env.GITHUB_REF_NAME ?? "";
const version = tag.replace(/^v/, "");
if (!/^v\d+\.\d+\.\d+$/.test(tag)) fail(`The tag "${tag}" is not vX.Y.Z.`);

const read = (file) => readFileSync(join(root, file), "utf8");
const bundle = join(root, "src-tauri/target/release/bundle/nsis");
const name = `AcademyTyper_${version}_x64-setup.exe`;
const exe = join(bundle, name);
const manifest = join(bundle, "latest.json");
const output = (pairs) => {
  if (!process.env.GITHUB_OUTPUT) return;
  appendFileSync(process.env.GITHUB_OUTPUT, Object.entries(pairs).map(([k, v]) => `${k}=${v}\n`).join(""));
};

switch (process.argv[2]) {
  case "check": {
    const found = {
      "package.json": read("package.json").match(/"version": "([^"]+)"/)?.[1],
      "src-tauri/tauri.conf.json": read("src-tauri/tauri.conf.json").match(/"version": "([^"]+)"/)?.[1],
      "src-tauri/Cargo.toml": read("src-tauri/Cargo.toml").match(/^version = "([^"]+)"/m)?.[1],
    };
    const wrong = Object.entries(found).filter(([, v]) => v !== version);
    if (wrong.length) fail(`${tag} does not match ${wrong.map(([f, v]) => `${f} (${v})`).join(", ")}.`);
    console.log(`${tag} matches the version in every file.`);
    break;
  }
  case "manifest": {
    if (!existsSync(exe)) fail(`The build left no ${name}.`);
    if (!existsSync(`${exe}.sig`)) fail(`${name} has no update signature: is TAURI_SIGNING_PRIVATE_KEY set?`);
    const signature = readFileSync(`${exe}.sig`, "utf8").trim();
    // An annotated tag's message; a lightweight tag gives the commit's message instead, so ignore it then.
    const type = execFileSync("git", ["cat-file", "-t", `refs/tags/${tag}`], { cwd: root, encoding: "utf8" }).trim();
    const message = type === "tag"
      ? execFileSync("git", ["tag", "--list", "--format=%(contents)", tag], { cwd: root, encoding: "utf8" }).trim()
      : "";
    const notes = message === `Version ${version}` ? "" : message;
    writeFileSync(manifest, JSON.stringify({
      version,
      notes,
      pub_date: new Date().toISOString(),
      platforms: { "windows-x86_64": { signature, url: `https://github.com/${REPO}/releases/download/${tag}/${name}` } },
    }, null, 2));
    console.log(`Wrote ${manifest}${notes ? ` with the notes:\n${notes}` : " (no notes)"}`);
    output({ installer: exe, manifest, notes_file: writeNotes(notes || `Version ${version}`) });
    break;
  }
  default:
    fail("Usage: node tools/release-ci.mjs check|manifest");
}

// gh release create reads the notes from a file, so quotes and line breaks in them need no escaping.
function writeNotes(text) {
  const file = join(bundle, "release-notes.md");
  writeFileSync(file, text);
  return file;
}
