#!/usr/bin/env node
"use strict";

const { spawn } = require("child_process");
const fs = require("fs");
const path = require("path");

const bin = path.join(__dirname, "stackr");
if (!fs.existsSync(bin)) {
  console.error(
    "stackr: the release binary is missing. Reinstall with npm i -g @jasenmichael/stackr",
  );
  process.exit(1);
}

const child = spawn(bin, process.argv.slice(2), { stdio: "inherit" });
child.on("exit", (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
    return;
  }
  process.exit(code == null ? 1 : code);
});
