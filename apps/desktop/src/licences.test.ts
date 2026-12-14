import { describe, expect, it } from 'vitest'
import lock from '../../../Cargo.lock?raw'
import { dependencies } from '../package.json'
import manifest from '../src-tauri/Cargo.toml?raw'
import data from './licences.json'

describe('licences', () => {
  const has = (name: string) => data.packages.some((p) => p.name === name)

  it('gives every package a text', () => {
    for (const p of data.packages) {
      expect(p.texts.length, p.name).toBeGreaterThan(0)
      for (const t of p.texts) expect(data.texts[t]?.length, p.name).toBeGreaterThan(50)
    }
  })

  it('is up to date with the dependencies (run pnpm licences)', () => {
    for (const name of [...Object.keys(dependencies), 'svelte', 'foliate-js', 'unrar_sys', 'ONNX Runtime', 'ort']) expect(has(name), name).toBe(true)
    for (const p of data.packages.filter((p) => lock.includes(`name = "${p.name}"\n`)))
      expect(lock, `${p.name} ${p.version}`).toContain(`name = "${p.name}"\nversion = "${p.version}"`)
    const direct = manifest.split('[dependencies]')[1].split('[dev-dependencies]')[0]
    for (const [, name] of direct.matchAll(/^([\w-]+)(?:\.workspace)?\s*=/gm)) if (!name.startsWith('biblion-')) expect(has(name), name).toBe(true)
  })
})
