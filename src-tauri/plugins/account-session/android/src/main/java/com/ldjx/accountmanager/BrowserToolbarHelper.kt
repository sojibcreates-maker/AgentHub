package com.ldjx.accountmanager

import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.net.URLEncoder
import java.util.concurrent.atomic.AtomicInteger

class BrowserToolbarHelper(
    private val activity: AccountWebActivity,
    private val isDarkProvider: () -> Boolean,
    private val getWebView: () -> WebView?,
    private val isDesktopMode: () -> Boolean,
    private val toggleDesktopMode: () -> Unit,
    private val clearSiteData: () -> Unit,
) {
    private val prefs = activity.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    var browserMode: Boolean = false
        private set

    var shieldEnabled: Boolean = prefs.getBoolean(KEY_SHIELD_ENABLED, true)
        private set

    var darkReaderEnabled: Boolean = prefs.getBoolean(KEY_DARK_READER, false)
        private set

    private val blockedCount = AtomicInteger(0)

    lateinit var omnibarRoot: LinearLayout
        private set
    lateinit var findBarRoot: LinearLayout
        private set
    lateinit var bottomDockRoot: LinearLayout
        private set

    private lateinit var securityIcon: TextView
    private lateinit var urlInput: EditText
    private lateinit var clearUrlBtn: TextView
    private lateinit var shieldChip: TextView

    private lateinit var findInput: EditText
    private lateinit var findCountText: TextView

    private lateinit var navBackBtn: Button
    private lateinit var navForwardBtn: Button
    private lateinit var navHomeBtn: Button
    private lateinit var navBookmarkBtn: Button
    private lateinit var navLibraryBtn: Button
    private lateinit var navToolsBtn: Button

    private var currentUrl: String = ""
    private var currentTitle: String = ""
    private var hasActiveFind: Boolean = false

    companion object {
        private const val PREFS_NAME = "maam_browser_prefs"
        private const val KEY_BOOKMARKS = "bookmarks_json"
        private const val KEY_HISTORY = "history_json"
        private const val KEY_SHIELD_ENABLED = "shield_enabled"
        private const val KEY_DARK_READER = "dark_reader_enabled"
        private const val HOME_URL = "https://www.google.com"

        private val AD_TRACKER_DOMAINS = hashSetOf(
            "doubleclick.net",
            "googlesyndication.com",
            "googleadservices.com",
            "googletagmanager.com",
            "google-analytics.com",
            "analytics.google.com",
            "adservice.google.com",
            "taboola.com",
            "outbrain.com",
            "criteo.com",
            "criteo.net",
            "scorecardresearch.com",
            "quantserve.com",
            "adsrvr.org",
            "adnxs.com",
            "rubiconproject.com",
            "pubmatic.com",
            "openx.net",
            "casalemedia.com",
            "amazon-adsystem.com",
            "ads.twitter.com",
            "static.ads-twitter.com",
            "analytics.tiktok.com",
            "ads.tiktok.com",
            "hotjar.com",
            "mixpanel.com",
            "amplitude.com",
            "yandexadexchange.net",
            "mc.yandex.ru",
            "adcolony.com",
            "applovin.com",
            "unityads.unity3d.com",
        )

        private val QUICK_SITES = listOf(
            "Google Search" to "https://www.google.com",
            "GitHub" to "https://github.com",
            "ChatGPT" to "https://chatgpt.com",
            "Claude" to "https://claude.ai",
            "Gemini" to "https://gemini.google.com",
            "Perplexity" to "https://www.perplexity.ai",
            "Hugging Face" to "https://huggingface.co",
            "DuckDuckGo" to "https://duckduckgo.com",
        )

        private const val DARK_READER_CSS_JS = """
            (() => {
              const id = '__agenthub_dark_reader__';
              const existing = document.getElementById(id);
              if (existing) existing.remove();
              const style = document.createElement('style');
              style.id = id;
              style.textContent = `
                html { filter: invert(0.92) hue-rotate(180deg) !important; background: #0e121b !important; }
                img, video, picture, canvas, svg, [style*="background-image"] {
                  filter: invert(1) hue-rotate(180deg) !important;
                }
              `;
              (document.head || document.documentElement).appendChild(style);
            })();
        """

        private const val REMOVE_DARK_READER_JS = """
            (() => {
              const el = document.getElementById('__agenthub_dark_reader__');
              if (el) el.remove();
            })();
        """
    }

    private fun dp(v: Int): Int =
        (v * activity.resources.displayMetrics.density + 0.5f).toInt()

    private fun pillBg(fill: Int, stroke: Int, radiusDp: Int = 14): GradientDrawable =
        GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = dp(radiusDp).toFloat()
            setColor(fill)
            setStroke(dp(1), stroke)
        }

    fun buildViews(): Triple<LinearLayout, LinearLayout, LinearLayout> {
        val dark = isDarkProvider()
        val surface = if (dark) Color.parseColor("#111626") else Color.parseColor("#F8FAFC")
        val inputFill = if (dark) Color.parseColor("#1C2338") else Color.parseColor("#EEF2FA")
        val stroke = if (dark) Color.parseColor("#2A334D") else Color.parseColor("#DDE3F0")
        val textPrimary = if (dark) Color.parseColor("#EEF2FF") else Color.parseColor("#0F172A")
        val textMuted = if (dark) Color.parseColor("#94A3B8") else Color.parseColor("#64748B")
        val indigoTint = if (dark) Color.parseColor("#312E81") else Color.parseColor("#E0E7FF")
        val indigoText = if (dark) Color.parseColor("#A5B4FC") else Color.parseColor("#4338CA")

        // 1. Omnibar
        omnibarRoot = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(surface)
            setPadding(dp(10), dp(6), dp(10), dp(8))
            visibility = View.GONE
        }

        val barShell = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = pillBg(inputFill, stroke, 20)
            setPadding(dp(12), dp(4), dp(8), dp(4))
        }

        securityIcon = TextView(activity).apply {
            text = "🌐"
            textSize = 13f
            setPadding(0, 0, dp(6), 0)
        }
        barShell.addView(securityIcon)

        urlInput = EditText(activity).apply {
            hint = "Search Google or type URL..."
            setHintTextColor(textMuted)
            setTextColor(textPrimary)
            textSize = 13.5f
            background = null
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            imeOptions = EditorInfo.IME_ACTION_GO
            setPadding(0, dp(6), dp(6), dp(6))
            setSelectAllOnFocus(true)
            setOnEditorActionListener { _, actionId, event ->
                if (actionId == EditorInfo.IME_ACTION_GO ||
                    actionId == EditorInfo.IME_ACTION_SEARCH ||
                    (event?.keyCode == KeyEvent.KEYCODE_ENTER && event.action == KeyEvent.ACTION_DOWN)
                ) {
                    navigateToInput(text.toString())
                    true
                } else {
                    false
                }
            }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {
                    clearUrlBtn.visibility = if (hasFocus() && !s.isNullOrEmpty()) View.VISIBLE else View.GONE
                }
                override fun afterTextChanged(s: Editable?) {}
            })
            setOnFocusChangeListener { _, focused ->
                clearUrlBtn.visibility = if (focused && !text.isNullOrEmpty()) View.VISIBLE else View.GONE
            }
        }
        barShell.addView(
            urlInput,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )

        clearUrlBtn = TextView(activity).apply {
            text = "✕"
            setTextColor(textMuted)
            textSize = 13f
            setPadding(dp(6), dp(4), dp(6), dp(4))
            visibility = View.GONE
            setOnClickListener {
                urlInput.setText("")
                urlInput.requestFocus()
            }
        }
        barShell.addView(clearUrlBtn)

        val goBtn = TextView(activity).apply {
            text = "Go"
            setTextColor(indigoText)
            textSize = 12f
            typeface = Typeface.DEFAULT_BOLD
            background = pillBg(indigoTint, Color.TRANSPARENT, 14)
            setPadding(dp(10), dp(4), dp(10), dp(4))
            setOnClickListener { navigateToInput(urlInput.text.toString()) }
        }
        barShell.addView(goBtn)

        omnibarRoot.addView(
            barShell,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )

        shieldChip = TextView(activity).apply {
            text = "🛡 0"
            setTextColor(if (shieldEnabled) Color.parseColor("#34D399") else textMuted)
            textSize = 11.5f
            typeface = Typeface.DEFAULT_BOLD
            background = pillBg(inputFill, stroke, 16)
            setPadding(dp(9), dp(7), dp(9), dp(7))
            setOnClickListener { toggleShield() }
        }
        val shieldLp = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT,
            ViewGroup.LayoutParams.WRAP_CONTENT,
        ).apply { marginStart = dp(8) }
        omnibarRoot.addView(shieldChip, shieldLp)

        // 2. Find in Page Bar
        findBarRoot = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(surface)
            setPadding(dp(12), dp(6), dp(12), dp(8))
            visibility = View.GONE
        }

        findInput = EditText(activity).apply {
            hint = "Find in page..."
            setHintTextColor(textMuted)
            setTextColor(textPrimary)
            textSize = 13.5f
            background = pillBg(inputFill, stroke, 12)
            setPadding(dp(12), dp(6), dp(12), dp(6))
            isSingleLine = true
            imeOptions = EditorInfo.IME_ACTION_SEARCH
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {
                    val q = s?.toString().orEmpty()
                    val wv = getWebView()
                    if (wv != null && q.isNotEmpty()) {
                        hasActiveFind = true
                        wv.findAllAsync(q)
                    } else {
                        hasActiveFind = false
                        wv?.clearMatches()
                        findCountText.text = "0/0"
                    }
                }
                override fun afterTextChanged(s: Editable?) {}
            })
        }
        findBarRoot.addView(
            findInput,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f),
        )

        findCountText = TextView(activity).apply {
            text = "0/0"
            setTextColor(textMuted)
            textSize = 12f
            setPadding(dp(8), 0, dp(6), 0)
        }
        findBarRoot.addView(findCountText)

        fun makeMiniBarBtn(label: String, onClick: () -> Unit): TextView =
            TextView(activity).apply {
                text = label
                setTextColor(textPrimary)
                textSize = 14f
                typeface = Typeface.DEFAULT_BOLD
                setPadding(dp(8), dp(6), dp(8), dp(6))
                setOnClickListener { onClick() }
            }
        findBarRoot.addView(makeMiniBarBtn("▲") { getWebView()?.findNext(false) })
        findBarRoot.addView(makeMiniBarBtn("▼") { getWebView()?.findNext(true) })
        findBarRoot.addView(makeMiniBarBtn("✕") { closeFindBar() })

        // 3. Bottom Browser Action Dock
        bottomDockRoot = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(surface)
            setPadding(dp(8), dp(6), dp(8), dp(8))
            visibility = View.GONE
        }

        fun makeDockBtn(label: String, onClick: () -> Unit): Button =
            Button(activity).apply {
                text = label
                isAllCaps = false
                textSize = 16f
                setTextColor(textPrimary)
                background = pillBg(Color.TRANSPARENT, Color.TRANSPARENT, 12)
                setPadding(0, dp(4), 0, dp(4))
                minimumWidth = 0
                minimumHeight = dp(38)
                setOnClickListener { onClick() }
            }

        navBackBtn = makeDockBtn("‹") {
            val wv = getWebView()
            if (wv != null && wv.canGoBack()) {
                wv.goBack()
            } else {
                Toast.makeText(activity, "No previous page", Toast.LENGTH_SHORT).show()
            }
        }
        navForwardBtn = makeDockBtn("›") {
            val wv = getWebView()
            if (wv != null && wv.canGoForward()) {
                wv.goForward()
            }
        }
        navHomeBtn = makeDockBtn("⌂") {
            getWebView()?.loadUrl(HOME_URL)
        }
        navBookmarkBtn = makeDockBtn("☆") {
            toggleCurrentBookmark()
        }
        navLibraryBtn = makeDockBtn("📑") {
            openLibraryDialog()
        }
        navToolsBtn = makeDockBtn("⚡") {
            openBrowserToolsDialog()
        }

        listOf(navBackBtn, navForwardBtn, navHomeBtn, navBookmarkBtn, navLibraryBtn, navToolsBtn).forEach { btn ->
            bottomDockRoot.addView(
                btn,
                LinearLayout.LayoutParams(0, dp(40), 1f),
            )
        }

        return Triple(omnibarRoot, findBarRoot, bottomDockRoot)
    }

    fun bindSpec(spec: AndroidAccountSessionSpec) {
        val isStandaloneBrowser = spec.providerId == "browser" || spec.allowedHosts.any { it == "*" }
        browserMode = isStandaloneBrowser
        blockedCount.set(0)
        setBrowserUiVisible(isStandaloneBrowser)
        updateUrlBar(spec.entryUrl, spec.alias)
        attachFindListener()
    }

    fun setBrowserUiVisible(visible: Boolean) {
        browserMode = visible
        val vis = if (visible) View.VISIBLE else View.GONE
        omnibarRoot.visibility = vis
        bottomDockRoot.visibility = vis
        if (!visible) {
            closeFindBar()
        }
        updateNavButtons()
        updateShieldBadge()
    }

    fun toggleBrowserChrome() {
        setBrowserUiVisible(!browserMode)
    }

    fun attachFindListener() {
        getWebView()?.setFindListener { activeMatchOrdinal, numberOfMatches, _ ->
            activity.runOnUiThread {
                val cur = if (numberOfMatches > 0) activeMatchOrdinal + 1 else 0
                findCountText.text = "$cur/$numberOfMatches"
            }
        }
    }

    fun openFindBar() {
        findBarRoot.visibility = View.VISIBLE
        findInput.requestFocus()
        showKeyboard(findInput)
    }

    fun closeFindBar() {
        findBarRoot.visibility = View.GONE
        hasActiveFind = false
        findInput.setText("")
        findCountText.text = "0/0"
        getWebView()?.clearMatches()
        hideKeyboard(findInput)
    }

    fun handleBackPressed(): Boolean {
        if (findBarRoot.visibility == View.VISIBLE) {
            closeFindBar()
            return true
        }
        val wv = getWebView()
        if (browserMode && wv != null && wv.canGoBack()) {
            wv.goBack()
            return true
        }
        return false
    }

    fun onPageNavigationUpdate(url: String?, title: String?, recordHistory: Boolean) {
        if (!url.isNullOrBlank() && url != "about:blank") {
            updateUrlBar(url, title)
            if (browserMode && recordHistory) {
                addHistoryEntry(url, title)
            }
            if (darkReaderEnabled) {
                getWebView()?.evaluateJavascript(DARK_READER_CSS_JS, null)
            }
        }
        updateNavButtons()
    }

    fun shouldBlockRequest(request: WebResourceRequest?): WebResourceResponse? {
        if (!shieldEnabled || request == null || request.isForMainFrame) return null
        val host = request.url?.host?.lowercase()?.trimStart('.') ?: return null
        val currentHost = runCatching { Uri.parse(currentUrl).host?.lowercase() }.getOrNull()
        if (host == currentHost) return null
        val matched = AD_TRACKER_DOMAINS.any { blocked ->
            host == blocked || host.endsWith(".$blocked")
        }
        if (!matched) return null
        blockedCount.incrementAndGet()
        activity.runOnUiThread { updateShieldBadge() }
        return WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(ByteArray(0)))
    }

    private fun updateShieldBadge() {
        val dark = isDarkProvider()
        val count = blockedCount.get()
        shieldChip.text = if (shieldEnabled) "🛡 $count" else "🛡 Off"
        shieldChip.setTextColor(
            when {
                shieldEnabled -> Color.parseColor("#10B981")
                dark -> Color.parseColor("#94A3B8")
                else -> Color.parseColor("#64748B")
            },
        )
    }

    private fun toggleShield() {
        shieldEnabled = !shieldEnabled
        prefs.edit().putBoolean(KEY_SHIELD_ENABLED, shieldEnabled).apply()
        updateShieldBadge()
        Toast.makeText(
            activity,
            if (shieldEnabled) "Ad & Tracker Shield enabled" else "Ad & Tracker Shield paused",
            Toast.LENGTH_SHORT,
        ).show()
        getWebView()?.reload()
    }

    private fun toggleDarkReader() {
        darkReaderEnabled = !darkReaderEnabled
        prefs.edit().putBoolean(KEY_DARK_READER, darkReaderEnabled).apply()
        val wv = getWebView()
        if (wv != null) {
            wv.evaluateJavascript(if (darkReaderEnabled) DARK_READER_CSS_JS else REMOVE_DARK_READER_JS, null)
        }
        Toast.makeText(
            activity,
            if (darkReaderEnabled) "Night Reader Mode enabled" else "Night Reader Mode off",
            Toast.LENGTH_SHORT,
        ).show()
    }

    private fun updateUrlBar(url: String, title: String?) {
        currentUrl = url
        if (!title.isNullOrBlank()) currentTitle = title
        val parsed = runCatching { Uri.parse(url) }.getOrNull()
        securityIcon.text = when (parsed?.scheme?.lowercase()) {
            "https" -> "🔒"
            "http" -> "⚠"
            else -> "🌐"
        }
        if (!urlInput.hasFocus()) {
            urlInput.setText(url)
        }
        navBookmarkBtn.text = if (isBookmarked(url)) "★" else "☆"
        val isDark = isDarkProvider()
        navBookmarkBtn.setTextColor(
            if (isBookmarked(url)) Color.parseColor("#F59E0B")
            else if (isDark) Color.parseColor("#EEF2FF")
            else Color.parseColor("#0F172A"),
        )
    }

    private fun updateNavButtons() {
        val wv = getWebView()
        val backOk = wv?.canGoBack() == true
        val fwdOk = wv?.canGoForward() == true
        navBackBtn.alpha = if (backOk) 1.0f else 0.35f
        navForwardBtn.alpha = if (fwdOk) 1.0f else 0.35f
    }

    fun navigateToInput(rawInput: String) {
        val trimmed = rawInput.trim()
        hideKeyboard(urlInput)
        urlInput.clearFocus()
        if (trimmed.isEmpty()) return
        val target = when {
            trimmed.startsWith("https://", ignoreCase = true) ||
                trimmed.startsWith("http://", ignoreCase = true) -> trimmed
            !trimmed.contains(' ') && trimmed.contains('.') -> {
                val lower = trimmed.lowercase()
                if (lower.startsWith("localhost") || lower.matches(Regex("^\\d+\\.\\d+\\.\\d+\\.\\d+.*"))) {
                    "http://$trimmed"
                } else {
                    "https://$trimmed"
                }
            }
            else -> {
                val encoded = URLEncoder.encode(trimmed, "UTF-8")
                "https://www.google.com/search?q=$encoded"
            }
        }
        getWebView()?.loadUrl(target)
    }

    private fun loadJsonArray(key: String): JSONArray {
        val raw = prefs.getString(key, "[]") ?: "[]"
        return runCatching { JSONArray(raw) }.getOrDefault(JSONArray())
    }

    private fun isBookmarked(url: String): Boolean {
        if (url.isBlank() || url == "about:blank") return false
        val arr = loadJsonArray(KEY_BOOKMARKS)
        for (i in 0 until arr.length()) {
            if (arr.optJSONObject(i)?.optString("url") == url) return true
        }
        return false
    }

    private fun toggleCurrentBookmark() {
        val url = currentUrl.ifBlank { getWebView()?.url.orEmpty() }
        if (url.isBlank() || url == "about:blank") return
        val title = getWebView()?.title?.takeIf { it.isNotBlank() } ?: currentTitle.ifBlank { url }
        val arr = loadJsonArray(KEY_BOOKMARKS)
        val next = JSONArray()
        var removed = false
        for (i in 0 until arr.length()) {
            val item = arr.optJSONObject(i) ?: continue
            if (item.optString("url") == url) {
                removed = true
            } else {
                next.put(item)
            }
        }
        if (!removed) {
            next.put(
                JSONObject().apply {
                    put("title", title.take(80))
                    put("url", url)
                    put("ts", System.currentTimeMillis())
                },
            )
        }
        prefs.edit().putString(KEY_BOOKMARKS, next.toString()).apply()
        updateUrlBar(url, title)
        Toast.makeText(
            activity,
            if (removed) "Bookmark removed" else "Saved to bookmarks",
            Toast.LENGTH_SHORT,
        ).show()
    }

    private fun addHistoryEntry(url: String, title: String?) {
        if (url.startsWith("about:") || url.startsWith("data:")) return
        val arr = loadJsonArray(KEY_HISTORY)
        val next = JSONArray()
        val label = title?.takeIf { it.isNotBlank() } ?: Uri.parse(url).host ?: url
        next.put(
            JSONObject().apply {
                put("title", label.take(80))
                put("url", url)
                put("ts", System.currentTimeMillis())
            },
        )
        var kept = 1
        for (i in 0 until arr.length()) {
            if (kept >= 30) break
            val item = arr.optJSONObject(i) ?: continue
            if (item.optString("url") != url) {
                next.put(item)
                kept++
            }
        }
        prefs.edit().putString(KEY_HISTORY, next.toString()).apply()
    }

    private fun openLibraryDialog() {
        val bookmarks = loadJsonArray(KEY_BOOKMARKS)
        val history = loadJsonArray(KEY_HISTORY)
        val labels = ArrayList<String>()
        val urls = ArrayList<String>()

        for (i in 0 until bookmarks.length()) {
            val obj = bookmarks.optJSONObject(i) ?: continue
            val u = obj.optString("url")
            val t = obj.optString("title", u)
            if (u.isNotBlank()) {
                labels.add("★ $t")
                urls.add(u)
            }
        }
        for ((name, siteUrl) in QUICK_SITES) {
            labels.add("⚡ $name")
            urls.add(siteUrl)
        }
        for (i in 0 until minOf(history.length(), 12)) {
            val obj = history.optJSONObject(i) ?: continue
            val u = obj.optString("url")
            val t = obj.optString("title", u)
            if (u.isNotBlank()) {
                labels.add("🕒 $t")
                urls.add(u)
            }
        }

        AlertDialog.Builder(activity)
            .setTitle("Bookmarks & Quick Sites")
            .setItems(labels.toTypedArray()) { _, idx ->
                urls.getOrNull(idx)?.let { getWebView()?.loadUrl(it) }
            }
            .setNeutralButton("Clear History") { _, _ ->
                prefs.edit().remove(KEY_HISTORY).apply()
                Toast.makeText(activity, "Browsing history cleared", Toast.LENGTH_SHORT).show()
            }
            .setNegativeButton("Close", null)
            .show()
    }

    private fun openBrowserToolsDialog() {
        val items = arrayOf(
            if (shieldEnabled) "Ad & Tracker Shield: ON (Tap to Disable)" else "Ad & Tracker Shield: OFF (Tap to Enable)",
            "Find in Page",
            if (darkReaderEnabled) "Night Reader Filter: ON (Tap to Disable)" else "Night Reader Filter: OFF (Tap to Enable)",
            if (isDesktopMode()) "Switch to Mobile Site" else "Request Desktop Site",
            "Copy Current URL",
            "Open in External Browser",
            "Clear Browser Cache & Cookies",
        )
        AlertDialog.Builder(activity)
            .setTitle("Browser Tools")
            .setItems(items) { _, idx ->
                when (idx) {
                    0 -> toggleShield()
                    1 -> openFindBar()
                    2 -> toggleDarkReader()
                    3 -> toggleDesktopMode()
                    4 -> {
                        val url = currentUrl.ifBlank { getWebView()?.url.orEmpty() }
                        if (url.isNotBlank()) {
                            val cm = activity.getSystemService(Context.CLIPBOARD_SERVICE) as? android.content.ClipboardManager
                            cm?.setPrimaryClip(android.content.ClipData.newPlainText("URL", url))
                            Toast.makeText(activity, "URL copied", Toast.LENGTH_SHORT).show()
                        }
                    }
                    5 -> {
                        val url = currentUrl.ifBlank { getWebView()?.url.orEmpty() }
                        if (url.isNotBlank()) {
                            runCatching {
                                activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                            }
                        }
                    }
                    6 -> clearSiteData()
                }
            }
            .setNegativeButton("Close", null)
            .show()
    }

    private fun showKeyboard(view: View) {
        view.post {
            val imm = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
            imm?.showSoftInput(view, InputMethodManager.SHOW_IMPLICIT)
        }
    }

    private fun hideKeyboard(view: View) {
        val imm = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
        imm?.hideSoftInputFromWindow(view.windowToken, 0)
    }
}
