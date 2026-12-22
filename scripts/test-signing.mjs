import { generateKeyPairSync, verify } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import assert from 'node:assert/strict'

const cwd = mkdtempSync(join(tmpdir(), 'saber-sign-test-'))
const pair = generateKeyPairSync('ed25519')
function sign(key) {
  const env = { ...process.env, SABER_UPDATE_KEY: key?.export({format:'der',type:'pkcs8'}).toString('base64') ?? '' }
  return spawnSync(process.execPath,[resolve('scripts/sign-update.mjs'),'v5.0.0'],{cwd,env}).status
}
try {
  for (const dir of ['assets','dist']) mkdirSync(join(cwd,dir))
  writeFileSync(join(cwd,'assets/update.pub'),pair.publicKey.export({format:'der',type:'spki'}).subarray(-32))
  writeFileSync(join(cwd,'dist/Saber.exe'),'fixture')
  assert.equal(sign(),1)
  assert.equal(sign(generateKeyPairSync('ed25519').privateKey),1)
  assert.equal(sign(pair.privateKey),0)
  const data=readFileSync(join(cwd,'dist/update.json'))
  assert(verify(null,data,pair.publicKey,readFileSync(join(cwd,'dist/update.json.sig'))))
  assert.equal(JSON.parse(data).asset,'Saber.exe')
  console.log('Signing tests passed')
} finally {
  rmSync(cwd,{recursive:true,force:true})
}
