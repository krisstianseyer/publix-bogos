# Publix BOGOs 1.15.0

## Stores get their own tabs — and the phone stops over-checking

The eleven extra retailers were switchable but invisible: nothing in the app
showed where their offers were. This release gives them a place to live, and
fixes the phone's background check, which was pulling every six hours and could
spend a $100/month plan's worth of credits on its own.

## What changed

- **Tabs on "This week's ad":** one tab per switched-on store, plus an
  "All stores" tab that merges them. Each tab carries its offer count, the bar
  scrolls on narrow windows, and the app reopens on the tab you left. A store
  you turned off stays reachable while its saved offers are kept.
- **Failures name the store:** when two of eleven stores cannot be read, the
  banner above the grid says which ones and why, instead of one anonymous
  message.
- **Fewer toasts:** a check that finds three or more matches now sends one
  summary instead of up to four notifications. One or two matches still name
  their product.
- **History has a store filter:** every saved row already carried its store;
  the page now has an "All stores" chip row beside the search box when more than
  one store is in the archive.
- **Android checks on the ad-week pace:** the phone used to fetch whenever six
  hours had passed, four times a day, even when the ad had not changed. It now
  waits until the saved Publix ad week ends, like the desktop scheduler; the
  interval setting only paces retries on the day the new ad is due.

## Cost 💰

- A full check is unchanged: one credit per enabled store, plus up to three
  watchlist searches per search-driven store — roughly 11–23 credits.
- The difference is frequency. A phone that checked four times a day could
  spend ~35,000 credits a year on its own (~$175 at Hobby rates, comfortably
  past the 3,000/month plan). On the ad-week pace, both devices together cost
  about 2,600 credits a year, around $13. 📉
- A check that finds 3+ matches now spends no less, but interrupts far less.

## Notes

- Nothing changes for existing watchlists: an entry still matches any store you
  switch on, and notifications still name the shop.
- Stores, their numbers, the ZIP code and the Scavio key stay in Settings.
