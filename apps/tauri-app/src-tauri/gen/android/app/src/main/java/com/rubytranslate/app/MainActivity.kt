package com.rubytranslate.app

import android.content.Intent
import android.os.Bundle
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import java.io.File

class MainActivity : TauriActivity() {
  private var webViewRef: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    ensureBaseDictionary()
    handleIncomingIntent(intent, notifyWebView = false)
    super.onCreate(savedInstanceState)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    handleIncomingIntent(intent, notifyWebView = true)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webViewRef = webView
  }

  private fun ensureBaseDictionary() {
    val targetDb = File(dataDir, "en_ja_base.sqlite")
    if (targetDb.exists() && targetDb.length() > 0L) {
      return
    }
    try {
      assets.open("en_ja_base.sqlite").use { input ->
        targetDb.outputStream().use { output ->
          input.copyTo(output)
        }
      }
    } catch (_: Exception) {
      // Fall back to empty schema initialized by Rust Storage::open
    }
  }

  private fun handleIncomingIntent(intent: Intent?, notifyWebView: Boolean) {
    if (intent == null) return
    val text = when (intent.action) {
      Intent.ACTION_SEND -> intent.getStringExtra(Intent.EXTRA_TEXT)
      Intent.ACTION_PROCESS_TEXT ->
        intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.toString()
      else -> null
    }?.trim()

    if (text.isNullOrEmpty()) return

    try {
      File(dataDir, "pending_share.txt").writeText(text, Charsets.UTF_8)
      if (notifyWebView) {
        webViewRef?.post {
          webViewRef?.evaluateJavascript(
            "window.dispatchEvent(new CustomEvent('ruby-shared-text'))",
            null
          )
        }
      }
    } catch (_: Exception) {
      // Ignore file write errors
    }
  }
}
