# Retailers

Publix is read from Publix's own weekly-ad feed and needs no account, key or
store lookup beyond a store number. Every other chain is read through
[Scavio](https://scavio.dev), which costs credits per call, so a retailer is
only offered when it actually publishes offers the app can read.

| Retailer | How the app reads it | Store the app needs | What a row looks like |
| --- | --- | --- | --- |
| Publix | Publix `v4/savings` feed, or Scavio's Publix weekly ad | Publix store number | The ad line, e.g. "Buy 1 Get 1 FREE" |
| Kroger | `kroger/deals` | None (banner only) | Weekly digital deals, 24 per call |
| Costco | `costco/coupons`, then `costco/deals` if the book is empty | Warehouse number (optional) | "$4.00 off, now $8.99" |
| Dollar General | `dollargeneral/deals` | Store number (required) | Sale and clearance prices |
| Whole Foods Market | `wholefoods/deals` | Store id (required) | Sale and Prime prices |
| PetSmart | `petsmart/deals` | Store number (optional) | Sale price against the regular price |
| Petco | `petco/search` | None | Deal groups such as "Dry Dog Food Deals" |
| Walgreens | `walgreens/search` | Store number (optional) | "Buy 1, Get 1 50% OFF", coupons |
| CVS | `cvs/search` | Store number (optional) | Promotions, ExtraBucks, mfr coupons |
| Target | `target/search` | Store id (optional) | Target Circle offers, sale prices |
| Walmart | `walmart/search` | Store number and ZIP, or neither | "Now $7.98, was $9.98" |
| ALDI | `aldi/search` | Store id or ZIP (optional) | The sale flag and the discount |

## Two kinds of retailer

A retailer is either a **feed** retailer or a **keyword** retailer.

Feed retailers — Kroger, Costco, Dollar General, Whole Foods and PetSmart —
publish a deals, coupon or flyer endpoint, so one call returns the whole list of
offers and no watchlist is involved. That is why they cost one credit per check
regardless of how many products you watch.

Keyword retailers — Petco, Walgreens, CVS, Target, Walmart and ALDI — publish
no deals feed at all. Their offers only appear on search rows: a promotion
string, a coupon, a struck-through price or a sale flag. The app searches your
watchlist at those stores (up to three entries, longest names first) and keeps
only the rows that carry an offer. Consequences:

- With an empty watchlist these retailers return nothing.
- A product you have not put on the watchlist will not be found there, even
  when it is on sale.

This is a property of the retailers, not a shortcut: none of the six exposes a
browsable promotions endpoint, and building one would mean scraping their
websites, which breaks whenever they change a page.

## Store numbers

Retailers that need a store ask for the number their own site uses:

- **Costco** — the warehouse number, printed on the warehouse page.
- **Dollar General** — the store number from the store page.
- **Whole Foods Market** — the 5-digit store id used in the store's URL.
- **Kroger, PetSmart, Walgreens, CVS, Target, Walmart, ALDI** — optional. With
  the field left empty the app uses the saved ZIP where the endpoint accepts one
  and the endpoint's own default otherwise.

The ZIP code under Settings → Stores & retailers is used for ALDI and for
Walmart's store-scoped prices.

## Credits

Every Scavio call costs one credit (two for a store-targeted Walmart search).
A check reads each enabled retailer once: eleven retailers cost eleven calls at
least, and up to twenty-three if every watchlist search runs to its cap of three
terms (five feed retailers, six keyword retailers at up to three calls each).
Feed retailers are the cheap and predictable half; keyword retailers multiply
by the number of watchlist terms they search.

Background checks stay paced to Publix's ad week on desktop and Android: the app
only pulls automatically when Publix's week has ended or the saved offers have
expired. A manual refresh always pulls everything.

## Limits worth knowing

- **Target, Walmart and ALDI publish no promotional feed.** Target returns
  Circle offers and sale prices per product, Walmart returns a struck-through
  price, and ALDI returns only a sale flag with a discount label. Their rows are
  therefore thinner than, say, a PetSmart or Kroger row, which carries the
  promotion as text.
- **The Android background worker reads every enabled retailer**, through the
  same Rust readers the app uses, so it spends the same credits per run as an
  in-app check. It needs a Scavio key and at least one watchlist entry.
- **The ad week is real for feed retailers** and a rolling seven days for
  keyword retailers, whose search rows carry no validity window.
- **Feeds are unofficial.** They can change or disappear without notice; a
  retailer that fails only dims that retailer, and the failure is reported next
  to the offers that did load.
