package com.krisstian.publixbogos

/**
 * The retailer readers live in Rust, the same ones the app uses, so the worker
 * asks Rust for every shop's offers instead of keeping a second set of adapters.
 * If the library cannot be loaded the worker leaves the check to the app.
 */
object NativeCheck {
  init {
    runCatching { System.loadLibrary("publix_bogos_lib") }
  }

  /**
   * Reads every enabled retailer and returns `{"items": [...], "errors": [...]}`
   * as JSON: normalized offers plus the shops that could not be read.
   */
  @JvmStatic external fun fetchAll(settings: String, watchlist: String): String
}
