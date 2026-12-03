# Publix BOGOs 1.4.0

Product images are now saved on disk and reused, so the same image only has to
be downloaded once.

- Every product image is fetched through the app's local cache the first time it
  is shown and kept in the app cache folder.
- Later launches, ad refreshes and offline use read the saved copy instead of
  downloading the image again.
- If a saved copy cannot be produced, the card quietly falls back to the online
  image, then to the placeholder.
