#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const path = require("node:path");
const { binary } = require("./index.js");

const NAME = "isrepo-js";
/** The program says so when `isr upgrade` found a newer version. It has ended by then, so Windows lets npm replace it. */
const GO_ON = 75;

/** The command that upgrades this copy, and the folder to run it in. */
function upgrading() {
  const modules = path.resolve(__dirname, "..");
  const place = modules.split(path.sep).join("/");
  const has = (part) => `${place}/`.toLowerCase().includes(part);
  if (has("/_npx/")) return null;
  if (has("/pnpm/") && has("/global/")) return { command: `pnpm add -g ${NAME}@latest` };
  if (has("/yarn/") && has("/global/")) return { command: `yarn global add ${NAME}@latest` };
  if (has("/.bun/install/global/")) return { command: `bun add -g ${NAME}@latest` };
  const project = place.split("/node_modules")[0];
  if (require("node:fs").existsSync(path.join(project, "package.json"))) {
    const tool = has("/.pnpm/") ? "pnpm add" : "npm install";
    return { command: `${tool} ${NAME}@latest`, folder: project };
  }
  // The same place again, whichever Node this npm belongs to.
  const prefix = process.platform === "win32" ? project : path.dirname(project);
  return { command: `npm install -g --prefix "${prefix}" ${NAME}@latest` };
}

function upgrade(quiet) {
  const how = upgrading();
  if (!how) {
    console.error(`error: npx keeps no copy to upgrade: npx ${NAME}@latest`);
    return 1;
  }
  if (!quiet) console.log(`Running ${how.command}`);
  const done = spawnSync(how.command, { shell: true, cwd: how.folder, stdio: ["inherit", quiet ? "ignore" : "inherit", "inherit"] });
  if (done.status !== 0) {
    console.error(`error: the new version was not installed. Close the app if it is open, or run it yourself: ${how.command}`);
    return 1;
  }
  const said = spawnSync(binary(), ["--version"], { encoding: "utf8" }).stdout?.trim().split(" ").pop();
  console.log(quiet ? JSON.stringify({ installed: said, upgraded: true, installer: "npm", command: how.command }) : `isrepo is now ${said}`);
  return 0;
}

const args = process.argv.slice(2);
const result = spawnSync(binary(), args, { stdio: "inherit", env: { ...process.env, ISREPO_NPM: "1" } });
if (result.error) {
  const missing = result.error.code === "ENOENT";
  console.error(missing ? `error: isrepo has no build for ${process.platform}-${process.arch}` : `error: ${result.error.message}`);
}
process.exitCode = result.status === GO_ON && args.includes("upgrade") ? upgrade(args.includes("--json")) : result.status ?? 1;
