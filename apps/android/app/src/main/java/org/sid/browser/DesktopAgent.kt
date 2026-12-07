package org.sid.browser

/** Builds the user agent for "request desktop site". No Android types, so JVM tests can run it. */
internal object DesktopAgent {
    private val platform = Regex("""\((?:Linux; )?Android[^)]*\)""")
    private val version = Regex(""" Version/\d+(?:\.\d+)*""")

    /**
     * The WebView's own agent with the phone parts replaced: `(Linux; Android 14; Pixel 7; wv)`
     * becomes `(X11; Linux x86_64)`, and `Mobile` and `Version/4.0` are dropped. An agent that has
     * none of these parts comes back unchanged.
     */
    fun from(mobileAgent: String): String {
        val withPlatform = platform.replace(mobileAgent, "(X11; Linux x86_64)")
        val withoutVersion = version.replace(withPlatform, "")
        return withoutVersion.replace(" Mobile Safari/", " Safari/")
    }
}
