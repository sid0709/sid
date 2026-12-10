package org.sid.browser

/** One row under the address bar. Plain Kotlin so the ordering can be tested on the JVM. */
internal sealed interface SuggestionRow {
    /** What was typed: opened as an address, or searched for with the engine called [engineName] (empty when unknown). */
    data class Typed(val text: String, val opensAddress: Boolean, val engineName: String = "") : SuggestionRow

    /** The answer to a sum or a unit conversion: [sum] reads "2+2 = 4" and [result] is "4". */
    data class Answer(val sum: String, val result: String) : SuggestionRow {
        /** The sum without its answer, "2+2 =", the line above the answer. */
        val question: String get() = sum.removeSuffix(result).trimEnd()
    }

    /** A bookmark or a visited page. */
    data class Page(val title: String, val host: String, val address: String, val bookmark: Boolean) : SuggestionRow

    /** An open tab to switch to. */
    data class Tab(val id: ULong, val title: String, val host: String) : SuggestionRow

    /** A suggestion from the search engine. */
    data class Search(val text: String) : SuggestionRow
}

internal object SuggestionRows {
    /** Most rows shown at once. */
    const val LIMIT = 10

    /**
     * Typed text first, then what the library knows (answers, then pages), then open tabs, then the
     * engine's suggestions. A page is listed once; an engine suggestion that repeats the typed text or
     * an earlier suggestion is dropped.
     */
    fun merge(
        typed: String,
        opensAddress: Boolean,
        answers: List<SuggestionRow.Answer>,
        pages: List<SuggestionRow.Page>,
        tabs: List<SuggestionRow.Tab>,
        engine: List<String>,
        limit: Int = LIMIT,
        engineName: String = "",
    ): List<SuggestionRow> {
        val text = typed.trim()
        if (text.isEmpty()) return emptyList()
        val rows = ArrayList<SuggestionRow>()
        rows += SuggestionRow.Typed(text, opensAddress, engineName)
        rows += answers
        val seenPages = HashSet<String>()
        for (page in pages) if (seenPages.add(page.address)) rows += page
        rows += tabs
        val seenWords = HashSet<String>()
        seenWords += text.lowercase()
        for (word in engine) {
            val clean = word.trim()
            if (clean.isNotEmpty() && seenWords.add(clean.lowercase())) rows += SuggestionRow.Search(clean)
        }
        return if (rows.size > limit) rows.subList(0, limit).toList() else rows
    }
}
