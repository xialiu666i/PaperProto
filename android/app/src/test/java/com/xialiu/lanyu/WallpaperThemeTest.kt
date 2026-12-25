package com.xialiu.lanyu

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WallpaperThemeTest {
    @Test fun lockOnlyChangePersistsUntilHomeChanges() {
        assertFalse(followLock(10, 9, -1, -1, false))
        assertTrue(followLock(10, 11, 10, 9, false))
        assertTrue(followLock(10, 11, 10, 11, true))
        assertFalse(followLock(12, 11, 10, 11, true))
        assertFalse(followLock(10, -1, 10, 11, true))
    }

    @Test fun wallpaperColorsKeepTextLegibleOnBothSurfaces() {
        val light = Color(0xFFF4F6F3).luminance()
        val dark = Color(0xFF292C31).luminance()
        for (seed in listOf(Color.Black, Color.White, Color.Blue, Color.Red, Color.Yellow, Color.Gray, Color.Cyan)) {
            val fill = readableAccent(seed, false).luminance()
            val text = readableAccent(seed, true).luminance()
            assertTrue("选中项应区别于白色卡片", fill <= .57f)
            assertTrue((fill + .05f) / (dark + .05f) >= 4.5f)
            assertTrue((light + .05f) / (text + .05f) >= 4.5f)
        }
    }
}
