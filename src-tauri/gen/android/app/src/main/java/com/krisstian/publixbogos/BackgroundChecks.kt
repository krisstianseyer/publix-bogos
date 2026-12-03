package com.krisstian.publixbogos

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.os.Build
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import org.json.JSONObject
import java.io.File
import java.util.concurrent.TimeUnit

/**
 * Periodic background checks live outside the Rust side: Android only keeps the
 * app process alive for a short while, so WorkManager owns the schedule.
 */
object BackgroundChecks {
  const val CHANNEL_ID = "publix-bogo-matches"
  private const val WORK_NAME = "publix-background-check"
  private const val PREFS = "publix-background"

  /** Tauri stores app state in the app's own data directory. */
  fun stateFile(context: Context): File =
    File(context.applicationInfo.dataDir, "state.json")

  fun prefs(context: Context) =
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

  fun createChannel(context: Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val manager = context.getSystemService(NotificationManager::class.java) ?: return
    val channel =
      NotificationChannel(
        CHANNEL_ID,
        "BOGO matches",
        NotificationManager.IMPORTANCE_DEFAULT,
      )
    channel.description = "Watched products that land in the Publix weekly ad"
    manager.createNotificationChannel(channel)
  }

  private fun settings(context: Context): JSONObject? =
    try {
      val file = stateFile(context)
      if (!file.exists()) null
      else JSONObject(file.readText()).optJSONObject("settings")
    } catch (_: Exception) {
      null
    }

  /** (Re)schedules the periodic check using the interval saved in settings. */
  fun start(context: Context) {
    createChannel(context)
    val hours = settings(context)?.optInt("checkIntervalHours", 6) ?: 6
    val minutes = (hours.coerceIn(1, 24) * 60).coerceAtLeast(15).toLong()
    // Re-enqueueing on every launch would push the next run back by a full
    // interval, so only touch the schedule when the interval actually changes.
    val prefs = prefs(context)
    if (prefs.getLong("scheduledMinutes", 0) == minutes) return
    val request =
      PeriodicWorkRequestBuilder<BackgroundCheckWorker>(minutes, TimeUnit.MINUTES)
        .setConstraints(
          Constraints.Builder()
            .setRequiredNetworkType(NetworkType.CONNECTED)
            .build(),
        )
        .build()
    WorkManager.getInstance(context)
      .enqueueUniquePeriodicWork(
        WORK_NAME,
        ExistingPeriodicWorkPolicy.UPDATE,
        request,
      )
    prefs.edit().putLong("scheduledMinutes", minutes).apply()
    android.util.Log.i("PublixBogoCheck", "Scheduled background check every $minutes minutes")
  }

  /** Debug builds can run a check immediately: adb shell am start ... --ez runCheck true */
  fun runOnce(context: Context) {
    val request =
      androidx.work.OneTimeWorkRequestBuilder<BackgroundCheckWorker>()
        .build()
    WorkManager.getInstance(context)
      .enqueueUniqueWork("publix-background-check-now", ExistingWorkPolicy.REPLACE, request)
  }
}
