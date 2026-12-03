package com.krisstian.publixbogos

import android.os.Bundle
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  private var webView: WebView? = null
  private var insetTop = 0f
  private var insetBottom = 0f

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    BackgroundChecks.start(this)
    if (BuildConfig.DEBUG && intent?.getBooleanExtra("runCheck", false) == true) {
      BackgroundChecks.runOnce(this)
    }
    watchInsets()
  }

  override fun onResume() {
    super.onResume()
    applyInsets()
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    this.webView = webView
    // The page can take a moment to load, which replaces the document these
    // variables live on, so keep re-applying them for the first few seconds.
    applyInsets()
    for (delay in longArrayOf(200, 800, 2000, 4000)) {
      webView.postDelayed({ applyInsets() }, delay)
    }
  }

  /**
   * Android WebView does not expose safe-area insets to CSS, so the system bar
   * sizes are forwarded as CSS variables once the view is attached.
   */
  private fun watchInsets() {
    val root = findViewById<ViewGroup>(android.R.id.content) ?: return
    val density = resources.displayMetrics.density
    ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
      val bars =
        insets.getInsets(
          WindowInsetsCompat.Type.systemBars() or
            WindowInsetsCompat.Type.displayCutout(),
        )
      insetTop = bars.top / density
      insetBottom = bars.bottom / density
      applyInsets()
      insets
    }
    ViewCompat.requestApplyInsets(root)
  }

  private fun applyInsets() {
    val script =
      "document.documentElement.style.setProperty('--inset-top','${insetTop}px');" +
        "document.documentElement.style.setProperty('--inset-bottom','${insetBottom}px');"
    webView?.evaluateJavascript(script, null)
  }
}
