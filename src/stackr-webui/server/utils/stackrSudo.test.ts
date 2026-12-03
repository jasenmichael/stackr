import assert from 'node:assert/strict'
import { describe, it } from 'node:test'
import { SUDO_PASSWORD_MAX, extractJson, scrubSecret, parseSudoApps } from './stackr.ts'

describe('extractJson', () => {
  it('pulls object after notices', () => {
    const raw = 'note: hi\n{"enable":[],"sudo_apps":["nix"],"steps":[]}\n'
    assert.equal(extractJson(raw), '{"enable":[],"sudo_apps":["nix"],"steps":[]}')
  })
})

describe('parseSudoApps', () => {
  it('reads sudo_apps from plan JSON', () => {
    assert.deepEqual(
      parseSudoApps('{"steps":[],"notes":[],"sudo_apps":["nix","docker"]}'),
      ['nix', 'docker'],
    )
  })
  it('reads text sudo: line', () => {
    assert.deepEqual(parseSudoApps('1. install jq\nsudo: nix, docker\n'), ['nix', 'docker'])
  })
  it('empty when none', () => {
    assert.deepEqual(parseSudoApps('{"sudo_apps":[]}'), [])
  })
})

describe('scrubSecret', () => {
  it('redacts password from streams', () => {
    assert.equal(scrubSecret('fail secret123 more', 'secret123'), 'fail [redacted] more')
  })
  it('no-op when empty secret', () => {
    assert.equal(scrubSecret('plain', ''), 'plain')
  })
})

describe('SUDO_PASSWORD_MAX', () => {
  it('is a finite cap', () => {
    assert.ok(SUDO_PASSWORD_MAX >= 64 && SUDO_PASSWORD_MAX <= 4096)
  })
})
