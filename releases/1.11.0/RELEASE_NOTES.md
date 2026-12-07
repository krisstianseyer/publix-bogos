# Publix BOGOs 1.11.0

Accounts, sync, and alerts are here — and the app now keeps everything on this
device until you sign in.

## Sign in

- **Settings → Account** signs in with your Publix BOGOs account. Your watchlist
  then follows you between this computer, your phone, and the web app.
- The first time a new Pro account signs in, the watchlist on this device is
  offered to the account once, so upgrading does not start from an empty list.
- The list reconciles whenever the window regains focus, and on demand with
  **Sync now**.
- Signing out leaves the current list on the device.

## Free and Pro

- **Free, no account:** the weekly ad, product images, history, and a watchlist
  of up to 10 items on this device. Nothing is uploaded anywhere.
- **Pro ($3/month or $25/year, 7-day trial):** unlimited synced watchlist and
  alerts. Alerts arrive by email and web push even when this app is closed.
- Because alerts are the paid feature, this version stops raising local
  notifications for accounts without Pro. Subscribing is done on the website;
  the app opens the billing page for you and picks the plan up with
  **Refresh plan**.

## Removed: bring-your-own Turso database

The Turso URL/token sync from earlier versions is gone. Settings no longer has
a Database & sync section. If you had a Turso database configured, the local
copy of your watchlist is what the app now uses; sign in to sync it properly.
