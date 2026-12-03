# Publix BOGOs 1.5.0

Publix BOGOs now runs on Android. The phone build shares the weekly ad feed,
watchlist and matching rules with the desktop app, and adds a layout and a
background checker built for a phone.

## Android

- Bottom tab bar with Weekly Ad, Matches, Watchlist and Settings; the desktop
  side navigation stays as it was.
- Full-width product cards, phone-sized tap targets and safe-area padding, so
  nothing hides under the status or navigation bars.
- Checks the ad in the background through Android WorkManager at the interval
  picked in Settings and posts a notification for each watched product that
  appears, even while the app is closed.
- Asks for the Android notification permission on first launch, and offers a
  test notification in Settings.
- Settings drop the desktop-only options (close to tray) and explain the
  background checks instead.

## Desktop

- Unchanged behaviour: tray checking, Windows toasts, ad archive and the
  portable build all work as before.

Installing: the APK is signed with the project's release key, so later builds
install over it without uninstalling.
