package org.sid.browser

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SuggestionRowsTest {
    private fun page(address: String, title: String = address, bookmark: Boolean = false) =
        SuggestionRow.Page(title = title, host = "example.org", address = address, bookmark = bookmark)

    private fun merge(
        typed: String = "rust",
        opensAddress: Boolean = false,
        answers: List<SuggestionRow.Answer> = emptyList(),
        pages: List<SuggestionRow.Page> = emptyList(),
        tabs: List<SuggestionRow.Tab> = emptyList(),
        engine: List<String> = emptyList(),
        limit: Int = SuggestionRows.LIMIT,
    ): List<SuggestionRow> = SuggestionRows.merge(typed, opensAddress, answers, pages, tabs, engine, limit)

    @Test
    fun nothing_typed_gives_no_rows_whatever_else_is_known() {
        val pages = listOf(page("https://example.org/a"))
        val engine = listOf("rust")
        assertTrue(merge(typed = "", pages = pages, engine = engine).isEmpty())
        assertTrue(merge(typed = "   \t ", pages = pages, engine = engine).isEmpty())
    }

    @Test
    fun the_typed_text_comes_first_and_is_trimmed() {
        val rows = merge(typed = "  rust  ", pages = listOf(page("https://example.org/a")))
        assertEquals(SuggestionRow.Typed("rust", opensAddress = false), rows.first())
    }

    @Test
    fun the_typed_row_remembers_whether_it_opens_an_address() {
        assertEquals(
            listOf<SuggestionRow>(SuggestionRow.Typed("example.org", opensAddress = true)),
            merge(typed = "example.org", opensAddress = true),
        )
        assertEquals(
            listOf<SuggestionRow>(SuggestionRow.Typed("cats", opensAddress = false)),
            merge(typed = "cats", opensAddress = false),
        )
    }

    @Test
    fun rows_come_in_the_documented_order() {
        val answer = SuggestionRow.Answer(sum = "2+2", result = "4")
        val bookmark = page("https://example.org/b", title = "Bookmark", bookmark = true)
        val visit = page("https://example.org/v", title = "Visit")
        val tab = SuggestionRow.Tab(id = 7UL, title = "Open tab", host = "example.org")
        val rows = merge(
            typed = "rust",
            answers = listOf(answer),
            pages = listOf(bookmark, visit),
            tabs = listOf(tab),
            engine = listOf("rust lang", "rust book"),
        )
        assertEquals(
            listOf<SuggestionRow>(
                SuggestionRow.Typed("rust", opensAddress = false),
                answer,
                bookmark,
                visit,
                tab,
                SuggestionRow.Search("rust lang"),
                SuggestionRow.Search("rust book"),
            ),
            rows,
        )
    }

    @Test
    fun a_page_is_listed_once_by_address_and_the_first_one_wins() {
        val first = page("https://example.org/a", title = "As a bookmark", bookmark = true)
        val again = page("https://example.org/a", title = "As a visit", bookmark = false)
        val other = page("https://example.org/b")
        val rows = merge(pages = listOf(first, again, other))
        assertEquals(listOf<SuggestionRow>(SuggestionRow.Typed("rust", false), first, other), rows)
    }

    @Test
    fun engine_suggestions_that_repeat_the_text_or_each_other_are_dropped_ignoring_case() {
        val rows = merge(
            typed = "Rust",
            engine = listOf("rust", "RUST lang", "Rust Lang", "  rust book  ", "", "   "),
        )
        assertEquals(
            listOf<SuggestionRow>(
                SuggestionRow.Typed("Rust", opensAddress = false),
                SuggestionRow.Search("RUST lang"),
                SuggestionRow.Search("rust book"),
            ),
            rows,
        )
    }

    @Test
    fun open_tabs_keep_their_order() {
        val tabs = listOf(
            SuggestionRow.Tab(3UL, "Three", "three.example"),
            SuggestionRow.Tab(1UL, "One", "one.example"),
            SuggestionRow.Tab(2UL, "Two", "two.example"),
        )
        assertEquals(tabs, merge(tabs = tabs).drop(1))
    }

    @Test
    fun the_default_limit_is_ten() {
        assertEquals(10, SuggestionRows.LIMIT)
    }

    @Test
    fun the_limit_cuts_from_the_end_so_pages_win_over_tabs_and_engine_suggestions() {
        val answer = SuggestionRow.Answer("1+1", "2")
        val pages = (1..12).map { page("https://example.org/$it") }
        val rows = merge(
            answers = listOf(answer),
            pages = pages,
            tabs = listOf(SuggestionRow.Tab(9UL, "Tab", "example.org")),
            engine = listOf("rust lang"),
        )
        assertEquals(SuggestionRows.LIMIT, rows.size)
        assertEquals(SuggestionRow.Typed("rust", opensAddress = false), rows[0])
        assertEquals(answer, rows[1])
        assertEquals(pages[7], rows.last())
        assertFalse(rows.any { it is SuggestionRow.Tab || it is SuggestionRow.Search })
    }

    @Test
    fun a_custom_limit_is_honoured() {
        val pages = (1..5).map { page("https://example.org/$it") }
        assertEquals(1, merge(pages = pages, limit = 1).size)
        assertEquals(
            listOf<SuggestionRow>(SuggestionRow.Typed("rust", false), pages[0], pages[1]),
            merge(pages = pages, limit = 3),
        )
    }

    @Test
    fun a_list_within_the_limit_is_not_cut() {
        val pages = (1..9).map { page("https://example.org/$it") }
        val rows = merge(pages = pages)
        assertEquals(10, rows.size)
        assertEquals(pages, rows.drop(1))
    }

    @Test
    fun the_typed_row_carries_the_name_of_the_search_engine() {
        assertEquals(
            SuggestionRow.Typed("cats", opensAddress = false, engineName = "Example"),
            SuggestionRows.merge("cats", false, emptyList(), emptyList(), emptyList(), emptyList(), engineName = "Example").first(),
        )
    }

    @Test
    fun an_answer_splits_into_the_sum_and_its_result() {
        assertEquals("2+2*3 =", SuggestionRow.Answer(sum = "2+2*3 = 8", result = "8").question)
        assertEquals("12 km to mi =", SuggestionRow.Answer(sum = "12 km to mi = 7.46 mi", result = "7.46 mi").question)
    }
}
