# Publix BOGOs 1.10.0

Your weekly ad can now use cards, a table, or a list, and the Watchlist uses the same card style as the ad.

## Weekly ad layout

- Settings has a new **Weekly ad layout** section with three display types: **Cards**, **Table**, and **List**.
- Cards stay the default and can be shown in **2 or 3 columns**.
- Table view puts products, deals, dates, and watch actions in one compact list you can scan.
- List view keeps the deal and product on a single row with the watch and ad-link actions at the right.
- The layout choice is saved in the database, so it follows you between devices that share the same database.

## Watchlist cards

- Watchlist entries are now cards that match the Weekly Ad layout, with a bookmark tile, the watch type, match status, and keyword chips.
- Exact-product watches light up in the accent color while they are in the current ad.
- Removing an entry is still one click from the card's trash button.

## Platform

- Windows desktop and Android both read the new settings; older databases are upgraded in place with the new columns.
- The two remaining layouts use the same product data, filters, and watch actions as the card grid.
