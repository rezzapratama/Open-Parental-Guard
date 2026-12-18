package org.openparentalguard.agent.ui

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView

/**
 * Halaman blokir singkat: menjelaskan mengapa aplikasi ditutup dan menyediakan
 * tombol kembali ke beranda. Alasan diterjemahkan di sini, bukan di service.
 */
class BlockActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val reason = intent.getStringExtra(EXTRA_REASON).orEmpty()

        val message = TextView(this).apply {
            text = messageFor(reason)
            textSize = 20f
            setTextColor(Color.BLACK)
            gravity = Gravity.CENTER
        }
        val hint = TextView(this).apply {
            text = "Minta orang tua memberi izin tambahan bila diperlukan."
            textSize = 14f
            setTextColor(Color.DKGRAY)
            gravity = Gravity.CENTER
        }
        val home = Button(this).apply {
            text = "Kembali ke beranda"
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
            setPadding(64, 64, 64, 64)
            addView(message, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(hint, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = 24 })
            addView(home, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                topMargin = 48
                gravity = Gravity.CENTER_HORIZONTAL
            })
        }
        setContentView(layout)
    }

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

        fun intent(context: Context, reason: String): Intent =
            Intent(context, BlockActivity::class.java)
                .putExtra(EXTRA_REASON, reason)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)

        fun messageFor(reason: String): String = when (reason) {
            "time_limit_exceeded" -> "Waktu pemakaian aplikasi ini hari ini sudah habis."
            "downtime" -> "Aplikasi ini sedang di luar jam pemakaian."
            "blocked_package" -> "Aplikasi ini diblokir oleh orang tua."
            else -> "Akses ini dibatasi oleh orang tua."
        }
    }
}
