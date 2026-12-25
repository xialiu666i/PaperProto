package com.xialiu.lanyu

import android.app.WallpaperManager
import android.content.Context
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.core.content.edit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

// 冷启动优先桌面。只换锁屏时跟随锁屏，直到桌面再次改变。两者共用壁纸时锁屏 ID 为负。
internal fun followLock(home: Int, lock: Int, previousHome: Int, previousLock: Int, wasLock: Boolean): Boolean {
    if (lock <= 0 || home != previousHome) return false
    return lock != previousLock || wasLock
}

// 亮色按钮承载黑字，也用于深色页面上的强调文字。浅色页面的文字单独压暗，保留原色相。
internal fun readableAccent(seed: Color, lightSurface: Boolean): Color {
    var color = seed
    if (lightSurface) {
        while (color.luminance() > .15f) color = lerp(color, Color.Black, .08f)
    } else {
        // 深色先同比例提升 RGB，尽量保留饱和度。过亮的壁纸需压暗，防止选中项融入白色卡片。
        val peak = maxOf(seed.red, seed.green, seed.blue)
        if (peak in 0.1f..0.75f) {
            val scale = .75f / peak
            color = Color(seed.red * scale, seed.green * scale, seed.blue * scale)
        }
        while (color.luminance() > .57f) color = lerp(color, Color.Black, .08f)
        while (color.luminance() < .30f) color = lerp(color, Color.White, .08f)
    }
    return color
}

class WallpaperTheme(context: Context) {
    private val manager = WallpaperManager.getInstance(context)
    private val prefs = context.getSharedPreferences("wallpaper-theme", Context.MODE_PRIVATE)
    private val lock = Mutex()
    var seed by mutableStateOf(if (prefs.contains("color")) Color(prefs.getInt("color", 0)) else null)
        private set

    // 系统回调、前台恢复和后台轮换都重新读取当前状态，串行处理避免过期回调覆盖新壁纸。
    suspend fun refresh(applied: Screen? = null) = withContext(Dispatchers.IO) {
        lock.withLock {
            try {
                val homeId = manager.getWallpaperId(WallpaperManager.FLAG_SYSTEM)
                val lockId = manager.getWallpaperId(WallpaperManager.FLAG_LOCK)
                val useLock = if (applied != null) applied == Screen.Lock && lockId > 0 else followLock(
                    homeId, lockId, prefs.getInt("home", -1), prefs.getInt("lock", -1), prefs.getBoolean("useLock", false)
                )
                val target = if (useLock) WallpaperManager.FLAG_LOCK else WallpaperManager.FLAG_SYSTEM
                // 系统可能仍在分析图片。记录目标以便颜色回调到来时继续读取，期间沿用上次的色值。
                val colors = manager.getWallpaperColors(target)
                val rgb = colors?.primaryColor?.toArgb()
                prefs.edit {
                    putInt("home", homeId)
                    putInt("lock", lockId)
                    putBoolean("useLock", useLock)
                    if (rgb != null) putInt("color", rgb)
                }
                if (rgb == null) {
                    Log.d("Lanyu", "等待系统提取壁纸颜色")
                } else if (seed != Color(rgb)) {
                    seed = Color(rgb)
                    Log.d("Lanyu", "壁纸主题色 目标=$target 色值=${rgb.toUInt().toString(16)}")
                }
            } catch (e: RuntimeException) {
                // 部分系统限制读取壁纸颜色，取色失败不能触发再次更换壁纸。
                Log.w("Lanyu", "读取系统壁纸颜色失败，沿用现有主题", e)
            }
        }
    }
}
