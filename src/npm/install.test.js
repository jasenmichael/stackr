"use strict";

const { describe, it } = require("node:test");
const assert = require("node:assert/strict");
const crypto = require("crypto");
const fs = require("fs");
const os = require("os");
const path = require("path");
const {
  archiveNameFor,
  guiArchiveNameFor,
  targetTripleFor,
  checksumFromSums,
  sha256File,
  assertSha256,
  MAX_REDIRECTS,
} = require("./install.js");

describe("npm CLI archive names", () => {
  it("uses short stackr-<arch>-linux|darwin.tar.gz names", () => {
    assert.equal(archiveNameFor("linux", "x64"), "stackr-x86_64-linux.tar.gz");
    assert.equal(archiveNameFor("linux", "arm64"), "stackr-aarch64-linux.tar.gz");
    assert.equal(archiveNameFor("darwin", "x64"), "stackr-x86_64-darwin.tar.gz");
    assert.equal(archiveNameFor("darwin", "arm64"), "stackr-aarch64-darwin.tar.gz");
  });

  it("never embeds musl, unknown, or stackr-cli in CLI archives", () => {
    for (const name of [
      archiveNameFor("linux", "x64"),
      archiveNameFor("linux", "arm64"),
      archiveNameFor("darwin", "x64"),
      archiveNameFor("darwin", "arm64"),
    ]) {
      assert.equal(name.includes("musl"), false, name);
      assert.equal(name.includes("unknown"), false, name);
      assert.equal(name.includes("stackr-cli"), false, name);
    }
  });

  it("keeps Linux GUI on the cargo-dist gnu triple", () => {
    assert.equal(
      guiArchiveNameFor("linux", "x64"),
      "stackr-gui-x86_64-unknown-linux-gnu.tar.gz",
    );
    assert.equal(guiArchiveNameFor("darwin", "arm64"), null);
  });

  it("refuses unsupported OS and arch", () => {
    assert.throws(() => targetTripleFor("win32", "x64"), /supports Linux and macOS/);
    assert.throws(() => targetTripleFor("linux", "ia32"), /supports Linux and macOS/);
    assert.throws(() => archiveNameFor("freebsd", "x64"), /supports Linux and macOS/);
  });
});

describe("npm install checksum helpers", () => {
  it("caps redirects", () => {
    assert.equal(MAX_REDIRECTS, 10);
  });

  it("parses SHA256SUMS lines for an archive", () => {
    const sums = [
      "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  stackr-x86_64-linux.tar.gz",
      "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb *stackr-aarch64-linux.tar.gz",
      "",
    ].join("\n");
    assert.equal(
      checksumFromSums(sums, "stackr-x86_64-linux.tar.gz"),
      "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    );
    assert.equal(
      checksumFromSums(sums, "stackr-aarch64-linux.tar.gz"),
      "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    );
    assert.equal(checksumFromSums(sums, "missing.tar.gz"), null);
  });

  it("verifies a file against an expected digest", () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "stackr-npm-"));
    const file = path.join(dir, "blob");
    fs.writeFileSync(file, "hello\n");
    const hex = crypto.createHash("sha256").update("hello\n").digest("hex");
    assert.equal(sha256File(file), hex);
    assertSha256(file, hex, "SHA256SUMS");
    assert.throws(() => assertSha256(file, "0".repeat(64), "SHA256SUMS"), /checksum mismatch/);
    fs.rmSync(dir, { recursive: true, force: true });
  });
});
