# Publix BOGOs 1.14.0

## Android background checks now read every store

The phone's background check used to read the Publix weekly ad and nothing else.
It now reads every retailer you turned on, so a BOGO at Kroger, a markdown at
Target or a clearance row at Petco can reach your phone while the app is closed.

- The worker calls the app's own Rust readers through a small JNI bridge, so
  there is still one implementation per retailer. A shop that changes shape is
  fixed once and the phone picks it up.
- Notifications now name the store: "BOGO at Kroger: …", with the deal text, the
  shop and the watch that matched.
- A background check only starts when there is something to read: a Publix
  store, or a Scavio key plus at least one enabled shop.
- Notification bookkeeping resets when the Publix ad week turns over. The
  search-driven shops carry rolling seven-day windows, which used to look like a
  new week every day and could re-announce the same offers.
- If the retailer readers cannot be reached, the run is skipped rather than
  retried in a loop; the app checks for itself the next time it opens.

## Cost

A background check spends credits exactly like an in-app check: one per enabled
store, plus one per watchlist search, up to three searches per search-driven
shop. With every shop on, that is roughly 11 to 23 credits per run, at whatever
interval you saved. Turn shops off, or lengthen the interval, to spend less. 📉

## Notes

- The Scavio key and the shops are read from the same settings the app writes,
  so toggle a shop in Settings and the next background run follows it.
- Windows and macOS behaviour is unchanged.
