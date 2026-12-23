package com.ldjx.accountmanager

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import com.journeyapps.barcodescanner.BarcodeCallback
import com.journeyapps.barcodescanner.BarcodeResult
import com.journeyapps.barcodescanner.DecoratedBarcodeView

object QrScannerBridge {
    @Volatile
    private var pendingCallback: ((String?, Boolean, String?) -> Unit)? = null

    fun setCallback(cb: (String?, Boolean, String?) -> Unit) {
        pendingCallback?.invoke(null, true, null)
        pendingCallback = cb
    }

    fun complete(content: String?, cancelled: Boolean, error: String?) {
        val cb = pendingCallback
        pendingCallback = null
        cb?.invoke(content, cancelled, error)
    }
}

class QrScannerActivity : AppCompatActivity() {
    private var barcodeView: DecoratedBarcodeView? = null
    private var finished = false
    private var torchEnabled = false

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private fun pillDrawable(fillColor: Int, strokeColor: Int): GradientDrawable =
        GradientDrawable().apply {
            setColor(fillColor)
            cornerRadius = dp(999).toFloat()
            setStroke(dp(1), strokeColor)
        }

    private val cameraPermissionLauncher =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            if (granted) {
                startScanner()
            } else {
                finishWith(null, false, "Allow camera access in system settings to scan a code.",)
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        AccountSessionLanguage.init(this)
        super.onCreate(savedInstanceState)

        val root = FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
        }

        val scanner = DecoratedBarcodeView(this).apply {
            setStatusText("Align the sync QR code inside the frame",)
        }
        barcodeView = scanner
        root.addView(
            scanner,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        )

        val glassBg = Color.argb(176, 17, 21, 30)
        val glassStroke = Color.argb(68, 255, 255, 255)
        val activeFill = Color.parseColor("#4F46E5")
        val activeStroke = Color.parseColor("#818CF8")

        val cancelBtn = Button(this).apply {
            text = "Cancel"
            textSize = 13f
            isAllCaps = false
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(Color.WHITE)
            minHeight = 0
            minimumHeight = 0
            setPadding(dp(14), dp(8), dp(14), dp(8))
            background = pillDrawable(glassBg, glassStroke)
            setOnClickListener {
                finishWith(null, true, null)
            }
        }
        val cancelLp = FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT,
            ViewGroup.LayoutParams.WRAP_CONTENT,
            Gravity.TOP or Gravity.START
        ).apply {
            topMargin = dp(20)
            marginStart = dp(16)
        }
        root.addView(cancelBtn, cancelLp)

        val titleView = TextView(this).apply {
            text = "QR Sync"
            setTextColor(Color.WHITE)
            textSize = 14f
            setTypeface(typeface, Typeface.BOLD)
            setPadding(dp(14), dp(8), dp(14), dp(8))
            background = pillDrawable(glassBg, glassStroke)
        }
        val titleLp = FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT,
            ViewGroup.LayoutParams.WRAP_CONTENT,
            Gravity.TOP or Gravity.CENTER_HORIZONTAL
        ).apply {
            topMargin = dp(20)
        }
        root.addView(titleView, titleLp)

        val hasFlash = packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_FLASH)
        if (hasFlash) {
            val torchBtn = Button(this).apply {
                text = "Torch"
                textSize = 13f
                isAllCaps = false
                setTypeface(typeface, Typeface.BOLD)
                setTextColor(Color.WHITE)
                minHeight = 0
                minimumHeight = 0
                setPadding(dp(14), dp(8), dp(14), dp(8))
                background = pillDrawable(glassBg, glassStroke)
                setOnClickListener {
                    torchEnabled = !torchEnabled
                    if (torchEnabled) {
                        runCatching { barcodeView?.setTorchOn() }
                        text = "Torch On"
                        background = pillDrawable(activeFill, activeStroke)
                    } else {
                        runCatching { barcodeView?.setTorchOff() }
                        text = "Torch"
                        background = pillDrawable(glassBg, glassStroke)
                    }
                }
            }
            val torchLp = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.TOP or Gravity.END
            ).apply {
                topMargin = dp(20)
                marginEnd = dp(16)
            }
            root.addView(torchBtn, torchLp)
        }

        setContentView(root)

        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) ==
            PackageManager.PERMISSION_GRANTED
        ) {
            startScanner()
        } else {
            cameraPermissionLauncher.launch(Manifest.permission.CAMERA)
        }
    }

    private fun startScanner() {
        val view = barcodeView ?: return
        view.resume()
        view.decodeSingle(object : BarcodeCallback {
            override fun barcodeResult(result: BarcodeResult?) {
                val text = result?.text?.trim().orEmpty()
                if (text.isNotEmpty()) {
                    finishWith(text, false, null)
                }
            }
        })
    }

    override fun onResume() {
        super.onResume()
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) ==
            PackageManager.PERMISSION_GRANTED
        ) {
            barcodeView?.resume()
        }
    }

    override fun onPause() {
        if (torchEnabled) {
            runCatching { barcodeView?.setTorchOff() }
            torchEnabled = false
        }
        barcodeView?.pause()
        super.onPause()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        finishWith(null, true, null)
    }

    private fun finishWith(content: String?, cancelled: Boolean, error: String?) {
        if (finished) return
        finished = true
        QrScannerBridge.complete(content, cancelled, error)
        finish()
    }
}
