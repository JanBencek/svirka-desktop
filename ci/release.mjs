// The release files for a v* tag, from dist/: the names that the release and Svirka's download links use, latest.json
// for the app's updater, and latest.yml / latest-linux.yml, which move Svirka 1.x (Electron) installs to this version.
//   node ci/release.mjs              Windows and Linux (the build job): writes dist/latest.json
//   node ci/release.mjs mac <file>   the Mac app (the mac job): adds it to the latest.json in <file>
import { createHash } from 'node:crypto'
import fs from 'node:fs'

const { version } = JSON.parse(fs.readFileSync('package.json', 'utf8'))
const base = `https://git.bencit.com/jan/svirka-desktop/releases/download/v${version}/`

const find = (pattern) => {
  const name = fs.readdirSync('dist').find((n) => pattern.test(n))
  if (!name) throw new Error(`no ${pattern} in dist/`)
  return name
}
// rename a bundle and take its update signature (the .sig file's text goes into latest.json)
const entry = (from, to) => {
  const signature = fs.readFileSync(`dist/${from}.sig`, 'utf8')
  fs.rmSync(`dist/${from}.sig`)
  fs.renameSync(`dist/${from}`, `dist/${to}`)
  return { signature, url: base + to }
}
// what electron-updater reads (Svirka 1.x)
const electron = (file) => {
  const data = fs.readFileSync(`dist/${file}`)
  const sha512 = createHash('sha512').update(data).digest('base64')
  return `version: ${version}\nfiles:\n  - url: ${file}\n    sha512: ${sha512}\n    size: ${data.length}\npath: ${file}\nsha512: ${sha512}\nreleaseDate: '${new Date().toISOString()}'\n`
}

if (process.argv[2] === 'mac') {
  const file = process.argv[3]
  const latest = JSON.parse(fs.readFileSync(file, 'utf8'))
  const app = entry(find(/\.app\.tar\.gz$/), `Svirka-${version}-mac.app.tar.gz`) // universal: both kinds of Mac
  latest.platforms['darwin-aarch64'] = app
  latest.platforms['darwin-x86_64'] = app
  fs.renameSync(`dist/${find(/\.dmg$/)}`, `dist/Svirka-${version}-mac.dmg`)
  fs.writeFileSync(file, JSON.stringify(latest, null, 2))
} else {
  const exe = `Svirka-Setup-${version}.exe`
  const appimage = `Svirka-${version}.AppImage`
  const platforms = {
    'windows-x86_64': entry(find(/-setup\.exe$/), exe),
    'linux-x86_64': entry(find(/\.AppImage$/), appimage),
  }
  fs.writeFileSync('dist/latest.json', JSON.stringify({ version, pub_date: new Date().toISOString(), platforms }, null, 2))
  fs.writeFileSync('dist/latest.yml', electron(exe))
  fs.writeFileSync('dist/latest-linux.yml', electron(appimage))
}
