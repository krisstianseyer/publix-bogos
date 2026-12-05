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
import java.net.HttpURLConnection
import java.net.URL
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

/**
 * Fetches the weekly ad while the app is closed, matches it against the saved
 * watchlist and posts a notification for each product that appears.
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
    val store = settings.optString("storeNumber").trim()
    if (store.isEmpty()) return

    val prefs = BackgroundChecks.prefs(context)
    val interval = settings.optInt("checkIntervalHours", 6).coerceIn(1, 24) * 3_600_000L
    val now = System.currentTimeMillis()
    val last = prefs.getLong("lastCheck", 0L)
    if (last > 0 && now - last < interval) return

    val items = fetchAd(store) ?: return
    prefs.edit().putLong("lastCheck", now).apply()

    val weekKey = weekKey(items)
    val notified = prefs.getStringSet("notified", emptySet())!!.toMutableSet()
    if (prefs.getString("weekKey", "") != weekKey) {
      notified.clear()
      prefs.edit().putString("weekKey", weekKey).apply()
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
        val prefix = if (item.bogo) "BOGO" else "In the ad"
        fresh +=
          prefix + ": " + truncate(item.title, 80) to
            (item.deal + " · matches \"" + watch.optString("name") + "\"")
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
    notes.take(3).forEachIndexed { index, (title, body) ->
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
    if (notes.size > 3) {
      val extra = notes.size - 3
      val notification =
        NotificationCompat.Builder(context, BackgroundChecks.CHANNEL_ID)
          .setSmallIcon(R.drawable.ic_stat_bogo)
          .setContentTitle("More Publix BOGOs found")
          .setContentText("$extra more watched products are on sale this week.")
          .setAutoCancel(true)
          .setContentIntent(open)
          .build()
      try {
        manager.notify(1003, notification)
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
  )

  private fun fetchAd(store: String): List<AdItem>? {
    val connection = URL(SAVINGS_URL).openConnection() as HttpURLConnection
    return try {
      connection.connectTimeout = 15_000
      connection.readTimeout = 30_000
      connection.setRequestProperty("accept", "application/json, text/plain, */*")
      connection.setRequestProperty("referer", "https://www.publix.com/")
      connection.setRequestProperty("publixstore", store)
      connection.setRequestProperty("user-agent", USER_AGENT)
      if (connection.responseCode != 200) return null
      val body = connection.inputStream.bufferedReader().use { it.readText() }
      parse(body)
    } catch (_: Exception) {
      null
    } finally {
      connection.disconnect()
    }
  }

  private fun parse(body: String): List<AdItem> {
    val savings = JSONObject(body).optJSONArray("Savings") ?: return emptyList()
    val cutoff = isoNow(offsetHours = -12)
    val items = mutableListOf<AdItem>()
    for (index in 0 until savings.length()) {
      val raw = savings.optJSONObject(index) ?: continue
      val title = clean(raw.optString("title"))
      if (title.isEmpty()) continue
      val endDate = raw.optString("wa_endDate")
      if (endDate.isEmpty() || endDate < cutoff) continue
      val deal = clean(raw.optString("savings"))
      items +=
        AdItem(
          id = if (raw.optString("id").isEmpty()) "$title\u001f$endDate" else raw.optString("id"),
          title = title,
          brand = clean(raw.optString("brand")),
          deal = deal,
          endDate = endDate,
          bogo = isBogo(deal) || isBogo(title),
        )
    }
    return items
  }

  private fun weekKey(items: List<AdItem>): String {
    val counts = items.groupingBy { it.endDate }.eachCount()
    return counts.maxByOrNull { it.value }?.key ?: ""
  }

  private fun isoNow(offsetHours: Int): String {
    val format = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US)
    format.timeZone = TimeZone.getTimeZone("UTC")
    return format.format(Date(System.currentTimeMillis() + offsetHours * 3_600_000L))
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

  private fun isBogo(text: String): Boolean {
    val normalized =
      text.lowercase().replace("&", " and ").replace(Regex("[^a-z0-9]+"), " ").trim()
    if (normalized.contains("bogo") || normalized.contains("b1g1")) return true
    val compact =
      normalized.split(" ").filter { it.isNotEmpty() && it != "and" && it != "any" }.joinToString(" ")
    return compact.contains("buy 1 get 1 free") || compact.contains("buy one get one free")
  }

  private fun truncate(text: String, max: Int): String =
    if (text.length <= max) text else text.take(max - 1) + "…"

  companion object {
    private val STOP_WORDS =
      setOf("and", "the", "with", "for", "of", "or", "a", "an", "to")

    private const val USER_AGENT =
      "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36"

    private const val SAVINGS_URL =
      "https://services.publix.com/api/v4/savings?smImg=235&enImg=368&fallbackImg=false&isMobile=false&page=1&pageSize=0&includePersonalizedDeals=false&includeSneakPeekForAnon=true&languageID=1&getSavingType=weeklyAd&isWeb=true"
  }
}
