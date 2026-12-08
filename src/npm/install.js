"use strict";

const fs = require("fs");
const https = require("https");
const path = require("path");
const { spawnSync } = require("child_process");

const version = require("./package.json").version;
const release = "https://github.com/jasenmichael/stackr/releases/download";

function targetTripleFor(platform, nodeArch) {
  const arch = { x64: "x86_64", arm64: "aarch64" }[nodeArch];
  const os = { linux: "linux", darwin: "darwin" }[platform];
  if (!arch || !os) {
    throw new Error(
      `stackr supports Linux and macOS (this is ${platform} ${nodeArch})`,
    );
  }
  return `${arch}-${os}`;
}

function targetTriple() {
  return targetTripleFor(process.platform, process.arch);
}

/** Published CLI asset: `stackr-<arch>-linux|darwin.tar.gz` (no musl / unknown / stackr-cli). */
function archiveNameFor(platform, nodeArch) {
  return `stackr-${targetTripleFor(platform, nodeArch)}.tar.gz`;
}

function archiveName() {
  return archiveNameFor(process.platform, process.arch);
}

function guiArchiveNameFor(platform, nodeArch) {
  if (platform !== "linux") return null;
  const arch = { x64: "x86_64", arm64: "aarch64" }[nodeArch];
  if (!arch) return null;
  return `stackr-gui-${arch}-unknown-linux-gnu.tar.gz`;
}

function guiArchiveName() {
  return guiArchiveNameFor(process.platform, process.arch);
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
  const unpacked = path.join(vendor, `stackr-${triple}`, "stackr");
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

module.exports = {
  targetTriple,
  targetTripleFor,
  archiveName,
  archiveNameFor,
  guiArchiveName,
  guiArchiveNameFor,
};
