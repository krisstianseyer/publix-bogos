# Publix BOGOs 1.4.1

Product titles and deal text now show the real characters instead of raw HTML
codes such as `&reg;`, `&eacute;` and `&ntilde;`.

- Ad text is decoded once when it arrives, so registered, trademark and
  accented characters, quotes, dashes and symbols render correctly everywhere
  the title, brand, description or deal line appears.
- Already saved ads are cleaned when the app starts, so the current week looks
  right without waiting for the next refresh.
- Unknown `&...;` text and plain ampersands are left untouched.
