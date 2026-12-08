// Publishes a new version of the app: npm run release -- 0.2.0 "What's new"
//
// 1. sets the version in package.json, tauri.conf.json and Cargo.toml
// 2. builds the installer, signed with the update key (%USERPROFILE%\.tauri\academytyper.key)
// 3. writes latest.json, which the app's "Check for updates" button reads
// 4. commits "Version 0.2.0", tags v0.2.0, pushes both and creates the GitHub release with the
//    installer and latest.json
//
// The working tree must be clean (commit first). Without the key no update can be signed: keep a
// copy of it somewhere safe; the public half is in tauri.conf.json.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const REPO = "Gotova/AcademyTyper";
const root = join(import.meta.dirname, "..");
const [version, notes = ""] = process.argv.slice(2);
// No shell, so arguments with spaces ("Version 0.2.0", the notes) arrive whole; only npm needs one
// on Windows (npm.cmd), and its arguments have no spaces.
const run = (cmd, args, opts = {}) => execFileSync(cmd, args, { cwd: root, stdio: "inherit", ...opts });
const out = (cmd, args) => execFileSync(cmd, args, { cwd: root, encoding: "utf8" }).trim();
const npm = process.platform === "win32" ? "npm.cmd" : "npm";
const fail = (msg) => {
  console.error(msg);
  process.exit(1);
};

if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) fail('Usage: npm run release -- 1.2.3 "What is new"');
const key = join(homedir(), ".tauri", "academytyper.key");
if (!existsSync(key)) fail(`The update key is missing: ${key}`);
if (out("git", ["status", "--porcelain"])) fail("Commit or stash your changes first.");
if (out("git", ["tag", "--list", `v${version}`])) fail(`v${version} exists already.`);

// 1. version everywhere
const edit = (file, change) => writeFileSync(join(root, file), change(readFileSync(join(root, file), "utf8")));
edit("package.json", (s) => s.replace(/"version": "[^"]+"/, `"version": "${version}"`));
edit("src-tauri/tauri.conf.json", (s) => s.replace(/"version": "[^"]+"/, `"version": "${version}"`));
edit("src-tauri/Cargo.toml", (s) => s.replace(/^version = "[^"]+"/m, `version = "${version}"`));

// 2. signed build
run(npm, ["run", "tauri", "build"], { shell: process.platform === "win32", env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY: key, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "" } });
const name = `AcademyTyper_${version}_x64-setup.exe`;
const exe = join(root, "src-tauri/target/release/bundle/nsis", name);
const signature = readFileSync(`${exe}.sig`, "utf8").trim();

// 3. what the app reads
const manifest = join(root, "src-tauri/target/release/bundle/nsis/latest.json");
writeFileSync(manifest, JSON.stringify({
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: { "windows-x86_64": { signature, url: `https://github.com/${REPO}/releases/download/v${version}/${name}` } },
}, null, 2));

// 4. publish
run("git", ["commit", "-am", `Version ${version}`]);
run("git", ["tag", `v${version}`]);
run("git", ["push", "origin", "HEAD", `v${version}`]);
run("gh", ["release", "create", `v${version}`, exe, manifest, "--repo", REPO, "--title", `AcademyTyper ${version}`, "--notes", notes || `Version ${version}`]);
console.log(`\nPublished ${version}. The app finds it under Settings → App → "Check for updates".`);
