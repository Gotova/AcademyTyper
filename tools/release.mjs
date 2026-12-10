// Starts a new release of the app: npm run release -- 0.2.0 "What's new"
//
// 1. sets the version in package.json, tauri.conf.json, Cargo.toml and Cargo.lock
// 2. commits "Version 0.2.0" and tags it v0.2.0, with the notes as the tag's message
// 3. pushes both
//
// The push starts the release workflow on GitHub (.github/workflows/release.yml), which builds the
// installer from the tagged code, signs it with the update key (a repository secret), writes
// latest.json, attests the build and creates the GitHub release. Nothing is built or signed here,
// so friends can check that the installer came from the public code.
//
// The working tree must be clean (commit first).

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const REPO = "Gotova/AcademyTyper";
const root = join(import.meta.dirname, "..");
const [version, notes = ""] = process.argv.slice(2);
// No shell, so arguments with spaces ("Version 0.2.0", the notes) arrive whole.
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });
const out = (cmd, args) => execFileSync(cmd, args, { cwd: root, encoding: "utf8" }).trim();
const fail = (msg) => {
  console.error(msg);
  process.exit(1);
};

if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) fail('Usage: npm run release -- 1.2.3 "What is new"');
if (out("git", ["status", "--porcelain"])) fail("Commit or stash your changes first.");
if (out("git", ["tag", "--list", `v${version}`])) fail(`v${version} exists already.`);

// 1. version everywhere; Cargo.lock records the app's own version too, and the workflow builds with
// --locked, so it has to be in the commit
const edit = (file, change) => writeFileSync(join(root, file), change(readFileSync(join(root, file), "utf8")));
edit("package.json", (s) => s.replace(/"version": "[^"]+"/, `"version": "${version}"`));
edit("src-tauri/tauri.conf.json", (s) => s.replace(/"version": "[^"]+"/, `"version": "${version}"`));
edit("src-tauri/Cargo.toml", (s) => s.replace(/^version = "[^"]+"/m, `version = "${version}"`));
run("cargo", ["update", "--workspace", "--offline", "--manifest-path", "src-tauri/Cargo.toml"]);

// 2. commit and tag (an annotated tag: its message becomes the release notes)
run("git", ["commit", "-am", `Version ${version}`]);
run("git", ["tag", "-a", `v${version}`, "-m", notes || `Version ${version}`]);

// 3. push; GitHub does the rest
run("git", ["push", "origin", "HEAD", `v${version}`]);
console.log(`\nPushed v${version}. GitHub now builds and publishes it (about 10-15 minutes):`);
console.log(`  https://github.com/${REPO}/actions/workflows/release.yml`);
console.log(`Then the app finds it under Settings → App → "Check for updates".`);
