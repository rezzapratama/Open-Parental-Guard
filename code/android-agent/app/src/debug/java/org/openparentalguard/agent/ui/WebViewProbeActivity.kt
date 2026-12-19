package org.openparentalguard.agent.ui

import android.app.Activity
import android.os.Bundle
import android.view.ViewGroup
import android.webkit.WebView
import android.webkit.WebViewClient

/**
 * Debug-only WebView host used to prove that embedded browsers still hit the
 * DNS filter. Launch with:
 * adb shell am start -n org.openparentalguard.agent/.ui.WebViewProbeActivity \
 *   --es url https://example.com
 */
class WebViewProbeActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val url = intent.getStringExtra("url") ?: "https://example.com"
        android.util.Log.d("WebViewProbe", "loading $url")
        val web = WebView(this).apply {
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
            settings.javaScriptEnabled = true
            webViewClient = WebViewClient()
            loadUrl(url)
        }
        setContentView(web)
    }
}
