# Visual Shell Assets

Files under `public/visual-shells/` are copied by Vite into `dist/visual-shells/` and are available in the packaged Tauri app with absolute paths like:

`/visual-shells/<shell-id>/background.webm`

Use one folder per shell id. Keep heavy generated media out of `src/`.

Custom runtime themes do not read files from this directory. They live under `<AppConfigDir>/themes/<theme-id>/theme.json` and can only override allowed tokens.
