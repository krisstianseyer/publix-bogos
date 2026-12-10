# Publix BOGOs

Windows and Android app that pulls the current Publix weekly ad and tells you
when the products you watch appear in it. With a Scavio key it also follows the
deals, coupons and promos of eleven other chains: Kroger, Costco, Dollar
General, Whole Foods Market, PetSmart, Petco, Walgreens, CVS, Target, Walmart
and ALDI.

This is a personal project shared as open source. It is not affiliated with or
endorsed by Publix Super Markets, Inc. Publix, the Publix logo and related
marks are trademarks of Publix Super Markets, Inc. The retailers above are
trademarks of their own owners.

## What it does

- Fetches the weekly ad for your Publix store from Publix's public savings
  service.
- Optionally reads the offers of eleven other chains through Scavio: five have a
  real deals feed, and six are searched from your watchlist because they publish
  no promotions feed.
- Lists every product in the ad, with buy-one-get-one offers first and clearly
  labelled.
- Filters the list by retailer when more than one store is on.
- Lets you watch any product straight from its card; watches stay until you
  remove them, across ad weeks.
- Matches the ad against your watchlist and shows the matches in-app.
- Notifies you the first time a watched product appears: a Windows toast on
  desktop, a system notification on Android.
- Finds your store by ZIP code, city and state, or by your current location.
- Saves product images to the app cache, so each image is downloaded once.
- Checks in the background at the interval you choose: from the tray on
  Windows, and through WorkManager while the app is closed on Android.

## Your data

The app is local-only. Each install keeps its own database on the device: the
watchlist and settings live in a local SQLite/libSQL file, and the weekly ad
archive sits next to it. Nothing is sent anywhere except the requests the app
makes to Publix.

Account support is being added. Signing in will sync the watchlist through the
account; until then the app stays fully local.

## Stack

- Tauri 2 (Rust backend)
- Vue 3 + TypeScript + Vite
- Tailwind CSS 4
- Lucide icons
- libSQL (local SQLite file)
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

Windows artifacts land in `src-tauri/target/release/bundle/nsis/` and the
portable executable in `src-tauri/target/release/publix-bogos.exe`.

The desktop app updates itself from GitHub Releases when the check is enabled
in Settings. Update artifacts are signed with `TAURI_SIGNING_PRIVATE_KEY`; the
matching public key lives in `src-tauri/tauri.conf.json`.

## Android

The Android build uses the same Vue frontend and Rust backend through Tauri's
mobile support, with a phone layout (bottom tab bar) and a WorkManager job that
checks the ad while the app is closed.

```sh
npm run tauri android dev
npm run tauri android build -- --apk
```

Environment: Android SDK with NDK 27 (`NDK_HOME`), JDK 17, and the
`aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android` and
`x86_64-linux-android` Rust targets.

Release signing reads `src-tauri/gen/android/keystore.properties` (kept out of
version control). Without it the release build is signed with the debug key.

Background checks are scheduled the first time the app runs and rescheduled on
every launch, so a changed interval applies after the next launch. On both
desktop and Android a scheduled check only fetches once the saved Publix ad week
has ended, so the interval paces the retries on the day the new ad is due rather
than pulling four times a day. Android may delay checks while the phone is in
Doze mode.

## How matching works

Every meaningful word in a watchlist entry must appear in the ad item's name or
brand. Case, punctuation, plurals and filler words (`the`, `with`, `and`, …) are
ignored. So `Ben & Jerry's` matches “Ben & Jerry's Ice Cream” but not “Ben &
Jerry's Cookies” if you add `ice cream`. Bookmarking a card adds that product's
exact title, so it keeps matching as long as Publix lists the product under the
same name.

## Data source

The app reads `https://services.publix.com/api/v4/savings`, the same weekly-ad
feed the publix.com weekly ad page uses, sending a `publixstore` header. Store
search uses `https://services.publix.com/storelocator/api/v1/stores`. Neither
needs an account or API key. The feeds are unofficial and may change without
notice.

Ad checks are timed to the store's ad start (local midnight after the saved ad
week ends), not a fixed interval. An optional Scavio key in Settings switches
the backend to [Scavio's Publix weekly-ad API](https://scavio.dev/publix-api),
which costs one credit per store per check and returns parsed deal types and
prices; with no key the app reads Publix directly.

Publix runs two ad calendars at once: Thursday–Wednesday for Florida stores on
Eastern time, Wednesday–Tuesday everywhere else. The store locator reports a
store's calendar as `weeklyAd.breakDay`. Details, API fields and a one-request
check: [docs/publix-ad-calendar.md](./docs/publix-ad-calendar.md).

## Other retailers

The other eleven chains are read through Scavio, which costs credits per call,
so each one is only listed when it publishes offers the app can read. Five have
a deals or coupon endpoint (Kroger, Costco, Dollar General, Whole Foods,
PetSmart). Six publish no promotions feed at all (Petco, Walgreens, CVS, Target,
Walmart, ALDI), so the app searches your watchlist there and keeps only the rows
that carry a promotion, a coupon, a struck-through price or a sale flag.

Which retailer needs a store number, what each one returns, what a check costs
and where the limits are: [docs/retailers.md](./docs/retailers.md).

## License

[MIT](./LICENSE)

## Ports

See [PORTS.md](./PORTS.md).
