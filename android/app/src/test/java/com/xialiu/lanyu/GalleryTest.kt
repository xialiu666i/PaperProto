package com.xialiu.lanyu

import org.junit.Assert.*
import org.junit.Test

class GalleryTest {
    private fun photo(id: String, width: Int = 2160, height: Int = 3840) =
        Photo(id, width, height, "https://example.org/thumb", "https://example.org/full", "", "", "")

    @Test fun resolutionUsesLongSideAndIncludesBoundaries() {
        assertNull(photo("a", 3839, 2000).tier)
        assertEquals("4K", photo("a").tier)
        assertEquals("4K", photo("a", 5119, 2000).tier)
        assertEquals("5K", photo("a", 2400, 5120).tier)
        assertFalse(Filter(highRes = true).matches(photo("a", 1080, 1920)))
    }

    @Test fun wideScreensAndInvalidSizes() {
        val wide = Filter(format = Format.UltraWide)
        assertTrue(wide.matches(photo("a", 3440, 1440)))
        assertTrue(wide.matches(photo("a", 5120, 1440)))
        assertFalse(wide.matches(photo("a", 3840, 2160)))
        assertFalse(wide.matches(photo("a", 3840, 0)))
        assertFalse(Filter().matches(photo("a", 2000, 2000)))
    }

    @Test fun independentRotationIgnoresFeedTopicAndKeepsQuality() {
        val filter = Filter(setOf(Source.Photo, Source.Nasa), Topic.Nature, highRes = true)
        val settings = Settings(filter, rotationFormat = Format.Landscape, rotationSources = setOf(Source.Met))
        assertEquals(setOf(Source.Wallhaven), settings.rotationFilter.active)
        assertEquals(filter.sources, filter.copy(topic = Topic.All).active)
        val separate = settings.copy(followFeed = false).rotationFilter
        assertEquals(setOf(Source.Met), separate.active)
        assertEquals(Format.Landscape, separate.format)
        assertTrue(separate.highRes)
        assertEquals(Format.Portrait, settings.filter.format)
    }

    @Test fun unevenPagesKeepOrderAndDropDuplicates() {
        val a = photo("a")
        val b = photo("b")
        val c = photo("c")
        val page = mixedPage(listOf(Page(listOf(a, c), false), Page(emptyList(), true), Page(listOf(b, a), false)))
        assertEquals(listOf(a, b, c), page.photos)
        assertTrue(page.more)
    }

    @Test fun strictFitAndCrossSourceDuplicates() {
        val wide=Filter(format=Format.All, fit=true, native=true,screenW=3440,screenH=1440)
        assertTrue(wide.matches(photo("wide",3840,1600)))
        assertFalse(wide.matches(photo("small",1720,720)))
        assertFalse(wide.matches(photo("cropped",3840,2160)))
        val page=mixedPage(listOf(Page(listOf(photo("a"),photo("wh-b")),false)))
        assertEquals(listOf("a"),page.photos.map {it.id})
    }

    @Test fun lockAndHomeHaveIndependentSchedulesAndStopWhenDisabled() {
        val settings = Settings(automatic = true, screen = Screen.Both, different = true)
        assertEquals(Screen.Both, settings.scheduledTarget(false))
        assertNull(settings.scheduledTarget(true))
        val split = settings.copy(lockPlan = "夜空", lockMinutes = 360)
        assertEquals(Screen.Home, split.scheduledTarget(false))
        assertEquals(Screen.Lock, split.scheduledTarget(true))
        assertNull(split.copy(different = false).scheduledTarget(true))
        assertNull(split.copy(automatic = false).scheduledTarget(true))
        assertNull(split.copy(automatic = false).scheduledTarget(false))
    }

    @Test fun originalDigestMatchesAcrossBufferBoundaries() {
        val bytes = ByteArray(150000) { it.toByte() }
        val expected = java.security.MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
        val file = java.io.File.createTempFile("lanyu-test", ".part")
        try {
            assertEquals(expected, copyImage(bytes.inputStream(), file))
            assertArrayEquals(bytes, file.readBytes())
        } finally { file.delete() }
    }

    @Test fun releaseTagsUseNumericOrdering() {
        assertEquals("0.10.0", newerVersion("v0.10.0", "0.9.0"))
        assertNull(newerVersion("v0.9.1", "0.10.0"))
        assertNull(newerVersion("v0.10.0", "0.10.0"))
        assertNull(newerVersion("v0.11.0-beta", "0.10.0"))
    }
}
