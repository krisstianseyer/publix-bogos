# Publix BOGOs

Desktop app that pulls the current Publix weekly ad and tells you when the products you watch are buy one, get one free.

## What it does

- Fetches the weekly ad for your Publix store from Publix's public savings service.
- Keeps only buy-one-get-one offers (including digital-coupon BOGOs, clearly labelled).
- Matches those offers against an editable watchlist and shows them in-app.
- Sends a Windows notification the first time a watched product becomes a BOGO.
- Keeps checking in the background (system tray) at the interval you choose.

## Stack

- Tauri 2 (Rust backend)
- Vue 3 + TypeScript + Vite
- Tailwind CSS 4
- Lucide icons

## Development

```sh
npm install
npm run tauri dev
```

Frontend checks:

```sh
npm run typecheck
npm run lint
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Production build

```sh
npm run tauri build
```

Windows artifacts land in `src-tauri/target/release/bundle/nsis/` and the portable executable in `src-tauri/target/release/publix-bogos.exe`.

## How matching works

Every meaningful word in a watchlist entry must appear in the ad item's name or brand. Case, punctuation, plurals and filler words (`the`, `with`, `and`, …) are ignored. So `Ben & Jerry's` matches “Ben & Jerry's Ice Cream” but not “Ben & Jerry's Cookies” if you add `ice cream`.

## Data source

The app reads `https://services.publix.com/api/v4/savings`, the same weekly-ad feed the publix.com weekly ad page uses, sending a `publixstore` header. No account or API key is required. The feed is unofficial and may change without notice.

Publix, the Publix logo and related marks are trademarks of Publix Super Markets, Inc. This app is not affiliated with or endorsed by Publix.

## Ports

See [PORTS.md](./PORTS.md).
