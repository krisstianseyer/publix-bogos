# Publix BOGOs 1.6.0

The watchlist and settings now live in a real database instead of JSON files,
the app can find your store, and the desktop build updates itself.

## Shared database

- Every install keeps its own SQLite/libSQL database on the device.
- Optional Turso support: paste a Turso URL and auth token into
  **Settings → Database & sync** on your phone and desktop and both apps share
  one watchlist and one set of settings. The token stays on the device.
- An empty Turso database receives the current device's watchlist on first
  connect; a database that already has a watchlist is adopted as is.
- The other device's changes appear when the window regains focus or when you
  refresh the ad.
- Upgrading from 1.5.x imports the existing watchlist and settings
  automatically.

## Store finder

- **Find my store** in Settings searches by ZIP code or by “City, ST” and lists
  nearby Publix stores with address and distance.
- “Use my location” uses GPS on Android and the public IP on desktop.

## Updates

- The desktop app checks GitHub Releases for a newer version, on a schedule you
  pick, and installs it when you say so.
- Android shows the new version and opens its release page.
- Settings → Updates has the automatic-check toggle, the interval, a manual
  check and the install button.

## Other

- New installs start with an empty watchlist; each user picks their own store.
- The repository is public under the MIT license. Source and a “Give Back” link
  are in the About dialog.
