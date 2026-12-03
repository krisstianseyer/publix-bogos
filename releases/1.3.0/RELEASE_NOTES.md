# Publix BOGOs 1.3.0

Saved weekly ads now keep their history instead of overwriting the last one.

- Every weekly ad is written to `ads.json` in the app config folder and kept.
  Ads no longer share space with settings, so `state.json` stays small.
- Settings → **Weekly ad archive** lists every saved ad with its store, product
  count, save date, and size on disk.
- Retention options: **Keep every ad** (default), **Keep the last N ads**, or
  **Delete ads older than N days**. The rule runs after each ad update.
- **Purge now** applies the retention rule immediately. The current ad is never
  deleted.
- Ads saved by 1.2.0 and earlier are migrated into the archive automatically.
