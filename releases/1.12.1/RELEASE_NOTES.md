# Publix BOGOs 1.12.1

Card layouts now use the width they are given.

## Responsive card columns

- The Weekly Ad and Watchlist card grids used to stop at a fixed two or three
  columns, so a wider window only made the cards wider.
- Cards now keep a readable width and the grid adds more columns as the window
  grows, then drops back down when it narrows.
- Settings → Weekly ad layout → Card columns still sets the starting density:
  two columns for larger cards, three for smaller ones. Mobile widths stay at
  one column.
