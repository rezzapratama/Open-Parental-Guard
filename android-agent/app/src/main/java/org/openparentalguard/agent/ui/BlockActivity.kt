package org.openparentalguard.agent.ui

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import java.util.Locale
import org.openparentalguard.agent.R
import org.openparentalguard.agent.sync.ExceptionRequests

/**
 * Halaman blokir: menjelaskan kategori yang diblokir dan menyediakan tombol
 * permintaan pengecualian yang dikirim ke orang tua lewat sync.
 */
class BlockActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val reason = intent.getStringExtra(EXTRA_REASON).orEmpty()
        val packageName = intent.getStringExtra(EXTRA_PACKAGE).orEmpty()
        val english = Locale.getDefault().language == "en"

        val title = TextView(this).apply {
            text = getString(R.string.block_title)
            textSize = 24f
            setTextColor(Color.BLACK)
            gravity = Gravity.CENTER
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                androidx.core.view.ViewCompat.setAccessibilityHeading(this, true)
            }
        }
        val message = TextView(this).apply {
            text = messageFor(reason, english)
            textSize = 20f
            setTextColor(Color.BLACK)
            gravity = Gravity.CENTER
        }
        val hint = TextView(this).apply {
            text = getString(R.string.block_hint)
            textSize = 16f
            setTextColor(Color.DKGRAY)
            gravity = Gravity.CENTER
        }
        val request = Button(this).apply {
            text = getString(R.string.block_request_exception)
            contentDescription = getString(R.string.block_request_exception_description)
            minHeight = dp(48)
            if (packageName.isEmpty()) visibility = View.GONE
            setOnClickListener {
                ExceptionRequests.add(this@BlockActivity, packageName, reason)
                text = getString(R.string.block_request_sent)
                contentDescription = getString(R.string.block_request_sent)
                isEnabled = false
                hint.text = getString(R.string.block_request_sent_hint)
            }
        }
        val home = Button(this).apply {
            text = getString(R.string.block_home)
            contentDescription = getString(R.string.block_home)
            minHeight = dp(48)
            setOnClickListener {
                startActivity(
                    Intent(Intent.ACTION_MAIN)
                        .addCategory(Intent.CATEGORY_HOME)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                )
                finish()
            }
        }
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setBackgroundColor(Color.WHITE)
            setPadding(dp(24), dp(24), dp(24), dp(24))
            addView(title, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(message, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(16) })
            addView(hint, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(16) })
            addView(request, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                topMargin = dp(24)
                gravity = Gravity.CENTER_HORIZONTAL
            })
            addView(home, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                topMargin = dp(16)
                gravity = Gravity.CENTER_HORIZONTAL
            })
        }
        setContentView(layout)
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    override fun onBackPressed() {
        // Jangan biarkan tombol kembali membuka aplikasi yang diblokir di belakang.
        startActivity(
            Intent(Intent.ACTION_MAIN)
                .addCategory(Intent.CATEGORY_HOME)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        )
        finish()
    }

    companion object {
        const val EXTRA_REASON = "reason"
        const val EXTRA_PACKAGE = "package"

        fun intent(context: Context, reason: String, packageName: String = ""): Intent =
            Intent(context, BlockActivity::class.java)
                .putExtra(EXTRA_REASON, reason)
                .putExtra(EXTRA_PACKAGE, packageName)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)

        fun messageFor(reason: String): String = messageFor(reason, english = false)

        fun messageFor(reason: String, english: Boolean): String = if (english) {
            when (reason) {
                "time_limit_exceeded" -> "This app's time for today is used up."
                "downtime" -> "This app is outside the allowed hours."
                "blocked_package" -> "A parent blocked this app."
                else -> "A parent limits this access."
            }
        } else {
            when (reason) {
                "time_limit_exceeded" -> "Waktu pemakaian aplikasi ini hari ini sudah habis."
                "downtime" -> "Aplikasi ini sedang di luar jam pemakaian."
                "blocked_package" -> "Aplikasi ini diblokir oleh orang tua."
                else -> "Akses ini dibatasi oleh orang tua."
            }
        }
    }
}
