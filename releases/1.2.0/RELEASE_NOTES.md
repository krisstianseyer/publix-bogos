# Publix BOGOs 1.2.0

The weekly ad is now cached until it is replaced.

- The saved ad is reused for the whole ad week, so automatic checks no longer
  hit Publix with the same request every few hours.
- A new ad is fetched only when the cached one expires, when the store number
  changes, or when no ad has been saved yet.
- The **Refresh ad** button and tray **Refresh Now** always pull a fresh copy
  from Publix.
- A failed fetch still keeps the last saved ad on screen.
