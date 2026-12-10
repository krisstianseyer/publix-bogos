package com.krisstian.publixbogos

import android.Manifest
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.work.Worker
import androidx.work.WorkerParameters
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Reads every enabled retailer while the app is closed — the Rust side does the
 * fetching, so the phone and the app see the same offers — matches them against
 * the saved watchlist and posts a notification for each product that appears.
 */
class BackgroundCheckWorker(
  context: Context,
  params: WorkerParameters,
) : Worker(context, params) {
  override fun doWork(): Result {
    val context = applicationContext
    return try {
      check(context)
      Result.success()
    } catch (error: Exception) {
      android.util.Log.w("PublixBogoCheck", "Check failed: ${error.message}")
      Result.retry()
    }
  }

  private fun check(context: Context) {
    val stateFile = BackgroundChecks.stateFile(context)
    android.util.Log.i("PublixBogoCheck", "Checking ${stateFile.absolutePath} exists=${stateFile.exists()}")
    if (!stateFile.exists()) return
    val state = JSONObject(stateFile.readText())
    val settings = state.optJSONObject("settings") ?: return
    if (!settings.optBoolean("autoCheck", true)) return
    if (!settings.optBoolean("notificationsEnabled", true)) return

    val watchlist = state.optJSONArray("watchlist") ?: JSONArray()
    if (watchlist.length() == 0) return
    if (!canCheck(settings)) return

    val prefs = BackgroundChecks.prefs(context)
    val interval = settings.optInt("checkIntervalHours", 6).coerceIn(1, 24) * 3_600_000L
    val now = System.currentTimeMillis()
    // A new ad only appears once the saved Publix week has ended. Until then the
    // interval gate only paces retries, exactly like the desktop scheduler.
    if (prefs.getLong("weekEnd", 0L) > now) return
    val last = prefs.getLong("lastCheck", 0L)
    if (last > 0 && now - last < interval) return

    // The app checks for itself whenever it is open, so a run that cannot reach
    // the retailer readers is skipped rather than retried.
    val offers = fetchOffers(settings, watchlist) ?: return
    val items = offers.items
    prefs.edit().putLong("lastCheck", now).apply()

    // The app clears its notification bookkeeping when an ad week turns over.
    // Only the Publix week anchors that: the search-driven shops carry rolling
    // windows, which would clear the set every day and re-announce everything.
    val week = publixWeek(items)
    if (week.isNotEmpty()) prefs.edit().putLong("weekEnd", stamp(week)).apply()
    val notified = prefs.getStringSet("notified", emptySet())!!.toMutableSet()
    if (week.isNotEmpty() && prefs.getString("weekKey", "") != week) {
      notified.clear()
      prefs.edit().putString("weekKey", week).apply()
    }

    val fresh = mutableListOf<Pair<String, String>>()
    for (item in items) {
      val haystack = matchTokens("${item.title} ${item.brand}")
      val titleWords = watchTokens(item.title)
      for (index in 0 until watchlist.length()) {
        val watch = watchlist.optJSONObject(index) ?: continue
        val wanted = watch.optJSONArray("tokens") ?: continue
        val words = (0 until wanted.length()).map { wanted.optString(it) }
        if (words.isEmpty()) continue
        // A card watch follows one exact product; a keyword watch matches any
        // ad item that contains all of its words.
        val matched =
          if (watch.optString("kind") == "product") titleWords == words
          else words.all { haystack.contains(it) }
        if (!matched) continue
        val key = "${watch.optString("id")}|${item.id}"
        if (!notified.add(key)) continue
        val prefix = if (item.bogo) "BOGO" else "On sale"
        val shop = offers.shops[item.retailer] ?: item.retailer
        fresh +=
          prefix + ": " + truncate(item.title, 80) to
            listOf(item.deal, shop, "matches \"${watch.optString("name")}\"")
              .filter { it.isNotEmpty() }
              .joinToString(" · ")
      }
    }

    prefs.edit().putStringSet("notified", notified).apply()
    android.util.Log.i("PublixBogoCheck", "New matches: ${fresh.size}")
    if (fresh.isNotEmpty()) {
      notify(context, fresh)
      rememberNotified(stateFile, state, notified)
    }
  }

  private fun notify(context: Context, notes: List<Pair<String, String>>) {
    if (
      Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
        ContextCompat.checkSelfPermission(
          context,
          Manifest.permission.POST_NOTIFICATIONS,
        ) != PackageManager.PERMISSION_GRANTED
    ) {
      return
    }
    BackgroundChecks.createChannel(context)
    val open =
      PendingIntent.getActivity(
        context,
        0,
        Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
      )
    val manager = NotificationManagerCompat.from(context)
    // Three or more matches arrive as one summary; one or two still name their
    // product, so a small week stays as readable as it was.
    if (notes.size >= 3) {
      val head = notes.take(3).joinToString(" · ") { it.first }
      val summary =
        NotificationCompat.Builder(context, BackgroundChecks.CHANNEL_ID)
          .setSmallIcon(R.drawable.ic_stat_bogo)
          .setContentTitle("${notes.size} watched products are on sale")
          .setContentText(head)
          .setStyle(NotificationCompat.BigTextStyle().bigText(head))
          .setAutoCancel(true)
          .setContentIntent(open)
          .build()
      try {
        manager.notify(1000, summary)
      } catch (_: SecurityException) {
        return
      }
      return
    }
    notes.forEachIndexed { index, (title, body) ->
      val notification =
        NotificationCompat.Builder(context, BackgroundChecks.CHANNEL_ID)
          .setSmallIcon(R.drawable.ic_stat_bogo)
          .setContentTitle(title)
          .setContentText(body)
          .setStyle(NotificationCompat.BigTextStyle().bigText(body))
          .setAutoCancel(true)
          .setContentIntent(open)
          .build()
      try {
        manager.notify(1000 + index, notification)
      } catch (_: SecurityException) {
        return
      }
    }
  }

  /** Keep the in-app state in step so the next launch knows what was sent. */
  private fun rememberNotified(file: File, state: JSONObject, keys: Set<String>) {
    try {
      val notified = state.optJSONArray("notified") ?: JSONArray()
      val merged = mutableListOf<String>()
      for (index in 0 until notified.length()) merged += notified.optString(index)
      for (key in keys) if (key !in merged) merged += key
      state.put("notified", JSONArray(merged))
      val temp = File(file.parentFile, "state.json.tmp")
      temp.writeText(state.toString(2))
      if (!temp.renameTo(file)) {
        temp.copyTo(file, overwrite = true)
        temp.delete()
      }
    } catch (_: Exception) {
      // A missed merge only risks a duplicate notification later.
    }
  }

  private data class AdItem(
    val id: String,
    val title: String,
    val brand: String,
    val deal: String,
    val endDate: String,
    val bogo: Boolean,
    val retailer: String,
  )

  /** A check needs somewhere to look: a Publix store, or a key and a store. */
  private fun canCheck(settings: JSONObject): Boolean {
    if (settings.optString("storeNumber").trim().isNotEmpty()) return true
    if (settings.optString("scavioApiKey").trim().isEmpty()) return false
    val retailers = settings.optJSONArray("retailers") ?: return false
    return (0 until retailers.length()).any { index ->
      retailers.optJSONObject(index)?.optBoolean("enabled") == true
    }
  }

  /**
   * Every enabled retailer, read by the Rust side. Null means the retailer
   * readers could not be reached, so this run is skipped.
   */
  private fun fetchOffers(settings: JSONObject, watchlist: JSONArray): Offers? {
    val body =
      try {
        NativeCheck.fetchAll(settings.toString(), watchlist.toString())
      } catch (error: Throwable) {
        android.util.Log.w("PublixBogoCheck", "Retailer readers unavailable: ${error.message}")
        return null
      }
    val parsed =
      try {
        JSONObject(body)
      } catch (_: Exception) {
        return null
      }
    val errors = parsed.optJSONArray("errors")
    if (errors != null) {
      for (index in 0 until errors.length()) {
        android.util.Log.w("PublixBogoCheck", errors.optString(index))
      }
    }
    val shops = mutableMapOf<String, String>()
    val table = parsed.optJSONObject("shops")
    if (table != null) {
      for (id in table.keys()) shops[id] = table.optString(id)
    }
    val rows = parsed.optJSONArray("items") ?: return Offers(emptyList(), shops)
    val items = mutableListOf<AdItem>()
    for (index in 0 until rows.length()) {
      val raw = rows.optJSONObject(index) ?: continue
      val title = clean(raw.optString("title"))
      if (title.isEmpty()) continue
      val id = raw.optString("id")
      val endDate = raw.optString("endDate")
      items +=
        AdItem(
          id = if (id.isEmpty()) "$title\u001f$endDate" else id,
          title = title,
          brand = clean(raw.optString("brand")),
          deal = clean(raw.optString("deal")),
          endDate = endDate,
          bogo = raw.optBoolean("bogo"),
          retailer = raw.optString("retailer"),
        )
    }
    return Offers(items, shops)
  }

  /** One check: the offers that came back and the store names to label them. */
  private class Offers(val items: List<AdItem>, val shops: Map<String, String>)

  /** The Publix ad week the offers belong to, or "" when Publix came back empty. */
  private fun publixWeek(items: List<AdItem>): String {
    val counts =
      items.filter { it.retailer == "publix" }.groupingBy { it.endDate }.eachCount()
    return counts.maxByOrNull { it.value }?.key ?: ""
  }

  /** An ad end date as epoch millis, or 0 when it does not parse. */
  private fun stamp(value: String): Long =
    try {
      java.text.SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", java.util.Locale.US)
        .apply { timeZone = java.util.TimeZone.getTimeZone("UTC") }
        .parse(value)
        ?.time ?: 0L
    } catch (_: Exception) {
      0L
    }

  private fun clean(value: String): String =
    android.text.Html.fromHtml(value, android.text.Html.FROM_HTML_MODE_LEGACY)
      .toString()
      .replace('\u00a0', ' ')
      .trim()

  private fun matchTokens(text: String): Set<String> = tokens(text).toSet()

  /** Watch words skip the filler words that [singular] keeps in titles. */
  private fun watchTokens(text: String): List<String> =
    tokens(text).filter { it !in STOP_WORDS }

  private fun tokens(text: String): List<String> =
    text.lowercase()
      .split(Regex("[^\\p{L}\\p{N}]+"))
      .filter { it.length >= 2 }
      .map(::singular)

  private fun singular(token: String): String =
    if (token.length > 3 && token.endsWith("s") && !token.endsWith("ss")) {
      token.dropLast(1)
    } else {
      token
    }

  private fun truncate(text: String, max: Int): String =
    if (text.length <= max) text else text.take(max - 1) + "…"

  companion object {
    private val STOP_WORDS =
      setOf("and", "the", "with", "for", "of", "or", "a", "an", "to")
  }
}
