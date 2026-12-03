# Ports

| Base | Port | Purpose |
| ---- | ---- | ------- |
| 27600 | 27600 | Tauri dev server (Vite) |
| 27600 | 27610 | Vite HMR websocket |

The production app does not listen on any port; the webview loads bundled assets.
