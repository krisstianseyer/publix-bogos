# Publix BOGOs 1.12.0

Ads now arrive when the ad week turns, and the fetch can run through Scavio.

## Checks follow the ad start

- A new ad is fetched at the store's ad start: local midnight after the saved ad
  week ends — Thursday in Florida on Eastern time, Wednesday everywhere else.
- The "Check for ad updates" interval now paces retries: the first tick after
  midnight, and again while the new week has not been posted yet.
- A check missed at midnight runs at the next launch instead of waiting out an
  interval, so a laptop that was asleep gets the new ad when it wakes.

## Optional Scavio source

- Settings → Ad & checks has a Scavio API key field. With a key, the backend
  reads the weekly ad from Scavio's Publix API, which returns parsed deal types,
  prices and save-up-to text. With the field empty it reads Publix directly, as
  before.
- One Scavio credit is used per store per check, so a normal week costs about
  two credits.
- The key is stored in this device's local database only; nothing leaves the
  machine except the request to Scavio.

## Known limits

- The Android background worker still reads Publix directly on its own interval
  schedule. Only the desktop backend has the ad-start timing and Scavio support.
