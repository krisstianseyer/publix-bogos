# Publix BOGOs

Desktop and Android app that pulls the current Publix weekly ad and tells you when the products you watch appear in it.

## What it does

- Fetches the weekly ad for your Publix store from Publix's public savings service.
- Lists every product in the ad, with buy-one-get-one offers sorted first and clearly labelled.
- Lets you watch any product straight from its card; watches stay until you remove them, across ad weeks.
- Matches the ad against your watchlist and shows the matches in-app.
- Sends a notification the first time a watched product appears in the ad — a Windows toast on desktop, a system notification on Android.
- Saves product images to the app cache, so each image is downloaded only once.
- Keeps checking in the background at the interval you choose: from the system tray on Windows, and through Android's WorkManager on the phone.

## Stack

- Tauri 2 (Rust backend)
- Vue 3 + TypeScript + Vite
- Tailwind CSS 4
- Lucide icons
- Kotlin + WorkManager for the Android background checks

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

## Android

The Android build uses the same Vue frontend and Rust backend through Tauri's mobile support, with a phone layout (bottom tab bar) and a WorkManager job that checks the ad while the app is closed.

```sh
npm run tauri android dev
npm run tauri android build -- --apk
```

Environment: Android SDK with NDK 27 (`NDK_HOME`), JDK 17, and the `aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android` and `x86_64-linux-android` Rust targets.

Release signing reads `src-tauri/gen/android/keystore.properties` (kept out of version control). Without it the release build is signed with the debug key.

Background checks are scheduled the first time the app runs and rescheduled on every launch, so a changed interval applies after the next launch. Android may delay them while the phone is in Doze mode.

## How matching works

Every meaningful word in a watchlist entry must appear in the ad item's name or brand. Case, punctuation, plurals and filler words (`the`, `with`, `and`, …) are ignored. So `Ben & Jerry's` matches “Ben & Jerry's Ice Cream” but not “Ben & Jerry's Cookies” if you add `ice cream`. Bookmarking a card adds that product's exact title, so it keeps matching as long as Publix lists the product under the same name.

## Data source

The app reads `https://services.publix.com/api/v4/savings`, the same weekly-ad feed the publix.com weekly ad page uses, sending a `publixstore` header. No account or API key is required. The feed is unofficial and may change without notice.

Publix, the Publix logo and related marks are trademarks of Publix Super Markets, Inc. This app is not affiliated with or endorsed by Publix.

## Ports

See [PORTS.md](./PORTS.md).
