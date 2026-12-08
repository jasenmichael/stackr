"use strict";

const { describe, it } = require("node:test");
const assert = require("node:assert/strict");
const { archiveNameFor, guiArchiveNameFor } = require("./install.js");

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
});
