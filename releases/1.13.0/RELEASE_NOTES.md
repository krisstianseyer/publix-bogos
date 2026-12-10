# Publix BOGOs 1.13.0

Eleven more chains join Publix: Target, Walmart, Kroger, Costco, Dollar
General, Whole Foods Market, PetSmart, Petco, Walgreens, CVS and ALDI.

## Turn a store on in Settings

Settings → Stores & retailers lists every chain with a toggle, and a store field
where the chain prices by store. One ZIP code covers the chains that work from
one. Only Publix works without a Scavio key; the rest are read through it.

## Two kinds of store

- **Kroger, Costco, Dollar General, Whole Foods and PetSmart** publish a deals,
  coupon or flyer endpoint, so one call returns the whole list: real promo text,
  end dates and prices.
- **Petco, Walgreens, CVS, Target, Walmart and ALDI** publish no promotions feed
  at all. The app searches your watchlist there (up to three entries) and keeps
  only the rows that carry an offer — a promotion string, a coupon, a
  struck-through price or a sale flag. With an empty watchlist they show
  nothing, and a product you do not watch will not be found there.

Target, Walmart and ALDI are the thinnest of the eleven: Target returns Circle
offers and sale prices, Walmart a struck-through price, ALDI a sale flag with a
discount label. None of the three publishes a promotion headline.

## In the app

- A retailer filter sits above the offer list, and each card names the store it
  came from once more than one store is on.
- Ads, the archive, product history and notifications are keyed by retailer and
  store, so two chains' weeks no longer overwrite each other.
- One store failing no longer blanks the screen: the others load, and the
  failure is listed next to the offers that did arrive.
- Automatic checks stay paced to Publix's week; a manual refresh pulls every
  enabled store.

## Costs

Each enabled store costs one Scavio credit per check, and each watchlist search
is another. Eleven stores cost eleven credits at least, up to twenty-three with
every search at its three-term cap.

## Notes

- The Android background worker still checks Publix only.
- Feeds are unofficial and may change without notice.
