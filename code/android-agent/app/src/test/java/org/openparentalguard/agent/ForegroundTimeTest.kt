package org.openparentalguard.agent

import org.junit.Assert.assertEquals
import org.junit.Test
import org.openparentalguard.agent.sync.ForegroundTime
import org.openparentalguard.agent.sync.ForegroundTime.DEVICE_SHUTDOWN
import org.openparentalguard.agent.sync.ForegroundTime.DEVICE_STARTUP
import org.openparentalguard.agent.sync.ForegroundTime.Event
import org.openparentalguard.agent.sync.ForegroundTime.PAUSED
import org.openparentalguard.agent.sync.ForegroundTime.RESUMED
import org.openparentalguard.agent.sync.ForegroundTime.SCREEN_OFF
import org.openparentalguard.agent.sync.ForegroundTime.STOPPED

class ForegroundTimeTest {
    private val from = 1_000L
    private val to = 10_000L

    private fun ev(type: Int, t: Long, pkg: String = "app", cls: String = "Main") = Event(pkg, cls, type, t)
    private fun perApp(vararg events: Event) = ForegroundTime.of(events.toList(), from, to).perApp

    @Test
    fun a_session_counts_from_resume_to_pause() {
        assertEquals(mapOf("app" to 2_000L), perApp(ev(RESUMED, 2_000), ev(PAUSED, 3_500), ev(RESUMED, 5_000), ev(PAUSED, 5_500)))
    }

    @Test
    fun a_session_still_open_counts_up_to_now() {
        assertEquals(mapOf("app" to 1_000L), perApp(ev(RESUMED, 9_000)))
    }

    @Test
    fun a_session_begun_before_the_window_counts_from_its_start() {
        // First event of the day is a pause: the app was on screen across midnight.
        assertEquals(mapOf("app" to 1_500L), perApp(ev(PAUSED, 2_500)))
        // Or the OS re-reports it, without a class, as the day begins.
        assertEquals(mapOf("app" to 9_000L), perApp(ev(RESUMED, 1_000, cls = "")))
        assertEquals(mapOf("app" to 2_000L), perApp(ev(RESUMED, 1_000, cls = ""), ev(PAUSED, 3_000)))
    }

    @Test
    fun a_session_open_since_before_the_window_counts_from_its_start() {
        assertEquals(mapOf("app" to 9_000L), perApp(ev(RESUMED, 500)))
    }

    @Test
    fun before_android_10_a_resume_ends_every_other_app_session() {
        // The pause of "app" was lost (power cut): the next app's resume ends it.
        val events = listOf(ev(RESUMED, 2_000), ev(RESUMED, 5_000, pkg = "other"), ev(PAUSED, 6_000, pkg = "other"))
        assertEquals(mapOf("app" to 3_000L, "other" to 1_000L), ForegroundTime.of(events, from, to, singleResumed = true).perApp)
        // From Android 10 apps can be resumed together (split screen), so both stay open.
        assertEquals(mapOf("app" to 8_000L, "other" to 1_000L), ForegroundTime.of(events, from, to).perApp)
    }

    @Test
    fun a_re_report_of_an_app_seen_today_reopens_nothing() {
        // The OS keeps re-reporting activities it believes are on screen, dead ones included.
        assertEquals(mapOf("app" to 1_000L), perApp(ev(RESUMED, 2_000), ev(PAUSED, 3_000), ev(RESUMED, 4_000, cls = "")))
    }

    @Test
    fun moving_between_pages_of_one_app_keeps_its_session() {
        val events = arrayOf(
            ev(RESUMED, 2_000, cls = "A"),
            ev(PAUSED, 3_000, cls = "A"),
            ev(RESUMED, 3_000, cls = "B"),
            ev(STOPPED, 3_200, cls = "A"), // the page it left stops after the next one resumed
            ev(PAUSED, 6_000, cls = "B"),
        )
        assertEquals(mapOf("app" to 4_000L), perApp(*events))
    }

    @Test
    fun two_pages_of_one_app_on_screen_together_count_once() {
        val events = arrayOf(
            ev(RESUMED, 2_000, cls = "A"),
            ev(RESUMED, 2_500, cls = "B"),
            ev(PAUSED, 3_000, cls = "A"),
            ev(PAUSED, 4_000, cls = "B"),
        )
        assertEquals(mapOf("app" to 2_000L), perApp(*events))
    }

    @Test
    fun a_killed_app_ends_its_session_at_its_stop() {
        assertEquals(mapOf("app" to 1_000L), perApp(ev(RESUMED, 2_000), ev(STOPPED, 3_000)))
    }

    @Test
    fun screen_off_and_shutdown_end_every_session() {
        assertEquals(mapOf("app" to 1_000L), perApp(ev(RESUMED, 2_000), ev(SCREEN_OFF, 3_000, pkg = "android", cls = "")))
        assertEquals(mapOf("app" to 1_000L), perApp(ev(RESUMED, 2_000), ev(DEVICE_SHUTDOWN, 3_000, pkg = "android", cls = "")))
    }

    @Test
    fun a_phone_that_lost_power_ends_its_sessions_at_the_last_thing_it_logged() {
        val events = arrayOf(
            ev(RESUMED, 2_000),
            ev(RESUMED, 3_000, pkg = "other"),
            ev(DEVICE_STARTUP, 8_000, pkg = "android", cls = ""),
        )
        assertEquals(mapOf("app" to 1_000L), perApp(*events))
    }

    @Test
    fun apps_on_screen_together_are_each_counted_and_screen_time_counts_once() {
        // Split screen: both apps are resumed at once.
        val events = listOf(
            ev(RESUMED, 2_000, pkg = "a"),
            ev(RESUMED, 2_500, pkg = "b"),
            ev(PAUSED, 3_000, pkg = "a"),
            ev(PAUSED, 6_000, pkg = "b"),
        )
        val usage = ForegroundTime.of(events, from, to)
        assertEquals(mapOf("a" to 1_000L, "b" to 3_500L), usage.perApp)
        assertEquals(4_000L, usage.screenTime)
    }
}
