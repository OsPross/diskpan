# Diskpan

See what fills your disk, understand it, and clean it up safely. Free, open source, no telemetry.

![Scanning a drive, then zooming into its map](docs/map.gif)

## What it does

- **Map**: every folder as a tile, coloured by kind of file. Click or use the mouse wheel to go deeper.
- **Search**: any file by name, extension and size, such as `.mp4 >1GB`.
- **Free up space**: say how much you need, and it suggests what to clean, safest first.
- **Projects**: finds folders your code projects can recreate, such as `node_modules`, `target` and `.venv`, and tells you what is safe.
- **Junk**: temporary files, caches and old logs.
- **Duplicates**: compares contents, not names. At least one copy always stays.
- **History**: shows what grew since an earlier scan.

![Finding duplicates and moving the extra copies to the bin](docs/duplicates.gif)

<sub>Recorded with sample data.</sub>

## Safe by design

- Files only ever go to the recycle bin, and only after you confirm.
- Everything is checked again right before it is moved.
- System and program folders are off limits.
- Past scans stay on your computer. The only thing Diskpan connects to is GitHub, to look for updates.

## Install

Windows 10 or 11: download the installer from [Releases](https://github.com/OsPross/diskpan/releases/latest). It does not need administrator rights.

The installer has no paid Windows certificate, so SmartScreen may warn you the first time. Choose **More info**, then **Run anyway**. Updates are signed, and Diskpan refuses any that do not match.

Linux is planned. The interface is in English and Polish.

## Development

Requires Node.js, Rust (stable) and, on Windows, the Visual Studio C++ Build Tools.

```
npm install
npm run tauri dev
```

To release: set the version in `package.json` and `src-tauri/Cargo.toml`, describe it in [CHANGELOG.md](CHANGELOG.md), and push a tag such as `v0.1.0`. GitHub Actions runs the tests, builds the installer and prepares a draft release.

## License

[MIT](LICENSE)
