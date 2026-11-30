"use strict";

const fs = require("fs");
const https = require("https");
const path = require("path");
const { spawnSync } = require("child_process");

const version = require("./package.json").version;
const release = "https://github.com/jasenmichael/stackr/releases/download";

function targetTriple() {
  const arch = { x64: "x86_64", arm64: "aarch64" }[process.arch];
  const os = { linux: "unknown-linux-musl", darwin: "apple-darwin" }[process.platform];
  if (!arch || !os) {
    throw new Error(
      `stackr supports Linux and macOS (this is ${process.platform} ${process.arch})`,
    );
  }
  return `${arch}-${os}`;
}

function archiveName() {
  return `stackr-cli-${targetTriple()}.tar.gz`;
}

function guiArchiveName() {
  if (process.platform !== "linux") return null;
  const arch = { x64: "x86_64", arm64: "aarch64" }[process.arch];
  if (!arch) return null;
  return `stackr-gui-${arch}-unknown-linux-gnu.tar.gz`;
}

function download(url, dest) {
  return new Promise((resolve, reject) => {
    const req = https.get(url, { headers: { "user-agent": "stackr-npm" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        download(res.headers.location, dest).then(resolve, reject);
        return;
      }
      if (res.statusCode !== 200) {
        res.resume();
        reject(new Error(`download ${url} failed: HTTP ${res.statusCode}`));
        return;
      }
      const file = fs.createWriteStream(dest);
      res.pipe(file);
      file.on("finish", () => file.close(resolve));
      file.on("error", reject);
    });
    req.on("error", reject);
  });
}

async function main() {
  const triple = targetTriple();
  const archive = archiveName();
  const url = `${release}/v${version}/${archive}`;
  const vendor = path.join(__dirname, "vendor");
  fs.mkdirSync(vendor, { recursive: true });
  const tarPath = path.join(vendor, archive);
  await download(url, tarPath);
  const extracted = spawnSync("tar", ["-xzf", tarPath, "-C", vendor], { stdio: "inherit" });
  if (extracted.status !== 0) {
    process.exit(extracted.status || 1);
  }
  const unpacked = path.join(vendor, `stackr-cli-${triple}`, "stackr");
  const dest = path.join(__dirname, "bin", "stackr");
  fs.copyFileSync(unpacked, dest);
  fs.chmodSync(dest, 0o755);

  const guiArchive = guiArchiveName();
  if (guiArchive && process.env.npm_config_prefix) {
    const guiTar = path.join(vendor, guiArchive);
    await download(`${release}/v${version}/${guiArchive}`, guiTar);
    const guiOut = path.join(vendor, "gui");
    fs.mkdirSync(guiOut, { recursive: true });
    const extractedGui = spawnSync("tar", ["-xzf", guiTar, "-C", guiOut], { stdio: "inherit" });
    if (extractedGui.status !== 0) process.exit(extractedGui.status || 1);
    const guiDest = path.join(process.env.npm_config_prefix, "bin", "stackr-gui");
    fs.copyFileSync(path.join(guiOut, "stackr-gui"), guiDest);
    fs.chmodSync(guiDest, 0o755);
  }
}

if (require.main === module) {
  main().catch((err) => {
    console.error(`stackr: ${err.message}`);
    process.exit(1);
  });
}

module.exports = { targetTriple, archiveName, guiArchiveName };
