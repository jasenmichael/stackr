"use strict";

const crypto = require("crypto");
const fs = require("fs");
const https = require("https");
const path = require("path");
const { spawnSync } = require("child_process");

const version = require("./package.json").version;
const release = "https://github.com/jasenmichael/stackr/releases/download";

/** Cap redirects the same way as stackr-core downloads (no open redirect chains). */
const MAX_REDIRECTS = 10;

function targetTripleFor(platform, nodeArch) {
  const arch = { x64: "x86_64", arm64: "aarch64" }[nodeArch];
  const os = { linux: "linux", darwin: "darwin" }[platform];
  if (!arch || !os) {
    throw new Error(
      `stackr supports Linux and macOS x64/arm64 (this is ${platform} ${nodeArch})`,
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

/** Hex digest for `archiveName` from a SHA256SUMS body, or null if missing. */
function checksumFromSums(sumsText, archiveName) {
  for (const line of sumsText.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const match = /^([0-9a-fA-F]{64})\s+\*?(\S+)$/.exec(trimmed);
    if (!match) continue;
    const name = match[2];
    if (name === archiveName || name.endsWith(`/${archiveName}`)) {
      return match[1].toLowerCase();
    }
  }
  return null;
}

function sha256File(filePath) {
  const hash = crypto.createHash("sha256");
  hash.update(fs.readFileSync(filePath));
  return hash.digest("hex");
}

function assertSha256(filePath, expectedHex, sourceLabel) {
  const got = sha256File(filePath);
  if (got !== expectedHex.toLowerCase()) {
    throw new Error(
      `checksum mismatch for ${path.basename(filePath)} (from ${sourceLabel}): expected ${expectedHex}, got ${got}`,
    );
  }
}

function download(url, dest, redirectsLeft = MAX_REDIRECTS) {
  return new Promise((resolve, reject) => {
    if (typeof url !== "string" || !url.startsWith("https://")) {
      reject(new Error(`refusing non-HTTPS download URL: ${url}`));
      return;
    }
    const req = https.get(url, { headers: { "user-agent": "stackr-npm" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        if (redirectsLeft <= 0) {
          reject(new Error(`download ${url} failed: too many redirects`));
          return;
        }
        let next;
        try {
          next = new URL(res.headers.location, url).toString();
        } catch (e) {
          reject(new Error(`download ${url}: invalid redirect '${res.headers.location}'`));
          return;
        }
        if (!next.startsWith("https://")) {
          reject(new Error(`refusing HTTPS downgrade redirect: ${url} -> ${next}`));
          return;
        }
        download(next, dest, redirectsLeft - 1).then(resolve, reject);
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

async function downloadAndVerify(base, archive, dest, sumsText) {
  await download(`${base}/${archive}`, dest);
  const want = checksumFromSums(sumsText, archive);
  if (!want) {
    throw new Error(`the release SHA256SUMS doesn't list ${archive}`);
  }
  assertSha256(dest, want, "SHA256SUMS");
}

async function main() {
  const triple = targetTriple();
  const archive = archiveName();
  const base = `${release}/v${version}`;
  const vendor = path.join(__dirname, "vendor");
  fs.mkdirSync(vendor, { recursive: true });

  const sumsPath = path.join(vendor, "SHA256SUMS");
  await download(`${base}/SHA256SUMS`, sumsPath);
  const sumsText = fs.readFileSync(sumsPath, "utf8");

  const tarPath = path.join(vendor, archive);
  await downloadAndVerify(base, archive, tarPath, sumsText);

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
    await downloadAndVerify(base, guiArchive, guiTar, sumsText);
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
  MAX_REDIRECTS,
  targetTriple,
  targetTripleFor,
  archiveName,
  archiveNameFor,
  guiArchiveName,
  guiArchiveNameFor,
  checksumFromSums,
  sha256File,
  assertSha256,
  download,
};
