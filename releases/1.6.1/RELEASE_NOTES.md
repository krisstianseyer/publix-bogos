# Publix BOGOs 1.6.1

The local database now has an app-specific file name so it cannot be mistaken
for another Publix tool's data.

## Database

- The local libSQL file is now `publix-bogos.db` instead of `publix.db`.
- Upgrading from 1.6.0 moves the existing `publix.db` (and its `-wal`/`-shm`
  files) to the new name automatically on first launch. The watchlist,
  settings, and Turso configuration are kept.
- Connections to a Turso database are unchanged.
