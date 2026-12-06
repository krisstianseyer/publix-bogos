# Publix BOGOs 1.9.0

Only one copy of the app runs at a time.

## One instance

- Launching the app while it is already running — from the Start menu, a
  pinned taskbar icon, a desktop shortcut, or by opening the executable again —
  now brings the existing window to the front instead of starting a second copy.
- The second process exits straight away, so the window, tray icon, background
  checks and database all stay owned by a single running app.
- A hidden or minimized window is restored from the tray when you launch again.
- The portable executable and the installed app now share that single
  instance, so having both installed no longer gives you two copies.

## Platform

- This is a Windows and macOS change. The Android build already ran as a
  single task, so its behaviour is unchanged.
