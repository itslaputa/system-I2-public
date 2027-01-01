# Theme CSS

CSS files in this directory are imported by `src/styles/index.css` and bundled into the app.

Use this directory for shell tokens and component overrides:

```css
:root[data-visual-shell="my-shell"] {
  --shell-radius-xl: 14px;
}
```

Large images, gifs, and videos do not belong here. Put build-shipped media assets under `public/visual-shells/<shell-id>/` and reference them with `/visual-shells/<shell-id>/<file>`.

Theme CSS should not add app-shell rows, fixed footers, or structural page chrome. Layout structure belongs in `src/layout/` and `src/styles/app.css`; theme files should stay scoped to tokens and component surfaces.
