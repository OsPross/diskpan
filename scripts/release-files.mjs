// Collects what a GitHub release needs: the installer, latest.json for the updater, and notes.
import fs from 'node:fs'
import path from 'node:path'

const { GITHUB_REPOSITORY: repo, GITHUB_REF_NAME: tag } = process.env
const { version } = JSON.parse(fs.readFileSync('package.json', 'utf8'))
if (tag !== `v${version}`) throw new Error(`tag ${tag} does not match version ${version}`)

const section = fs
  .readFileSync('CHANGELOG.md', 'utf8')
  .split(/^## /m)
  .find((s) => s.split(/\s/, 1)[0] === version)
if (!section) throw new Error(`CHANGELOG.md has nothing about ${version}`)
const notes = section.slice(section.indexOf('\n')).trim()

const source = 'src-tauri/target/release/bundle/nsis'
const installer = `Diskpan_${version}_x64-setup.exe`
const signature = fs.readFileSync(path.join(source, `${installer}.sig`), 'utf8')

const out = 'release'
fs.mkdirSync(out)
fs.copyFileSync(path.join(source, installer), path.join(out, installer))
fs.writeFileSync('release-notes.md', `${notes}\n`)
fs.writeFileSync(
  path.join(out, 'latest.json'),
  JSON.stringify(
    {
      version,
      notes,
      pub_date: new Date().toISOString(),
      platforms: {
        'windows-x86_64': { signature, url: `https://github.com/${repo}/releases/download/${tag}/${installer}` },
      },
    },
    null,
    2,
  ),
)
