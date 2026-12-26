package com.xialiu.lanyu

import android.content.Context
import android.util.Log
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

// 收藏没有可靠的主题标签，只校验方向、清晰度。在线请求失败时才回退到同图库的收藏。
suspend fun LanyuApp.candidates(filter: Filter, favorites: Boolean): List<Photo> {
    val vault=library.vault
    val groups=vault.groups.filter { vault.active("r:$it") }
    if (favorites) {
        val pool=if(groups.isEmpty()) library.favorites else groups.flatMap { vault.members(it) }.distinctBy {it.id}
        return pool.filter(filter::matches).filterNot { vault.active("b:"+it.id) }.shuffled()
    }
    val result=try {
        gallery.page(filter, 1, random = true).photos
    } catch (e: IOException) {
        if (filter.topic != Topic.All || filter.keyword.isNotEmpty() || filter.color.isNotEmpty()) throw e
        Log.w("Lanyu", "在线随机失败，尝试匹配的收藏")
        library.favorites.filter { it.source in filter.active && filter.matches(it) }.shuffled().ifEmpty { throw e }
    }
    return result.filterNot { vault.active("b:"+it.id) }
}

suspend fun LanyuApp.rotate(settings: Settings): Boolean {
    val recent = library.recent
    val now=java.time.LocalDateTime.now()
    val dark=(resources.configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK)==android.content.res.Configuration.UI_MODE_NIGHT_YES
    val keyword=when(settings.smart) {
        1-> when(now.hour) { in 6..8->"sunrise"; in 9..17->"minimalism"; in 18..20->"sunset"; else->"night sky" }
        2-> if(now.dayOfWeek.value>5)"nature" else "minimalism"
        3-> if(dark)"dark" else "light"
        else->settings.rotationFilter.keyword
    }
    val filter=settings.rotationFilter.copy(keyword=keyword)
    val cutoff=System.currentTimeMillis()-settings.avoidDays*86_400_000L
    val skipped=library.vault.entries("h:").filter { it.second.getLong("at")>cutoff }
        .mapNotNull {it.second.optJSONObject("photo")?.text("id")}.toSet()
    val queued=library.vault.entries("q:"+library.vault.device+":").asReversed().firstNotNullOfOrNull { (key,row)->
        row.optJSONObject("photo")?.photo()?.takeIf {filter.matches(it) && !library.vault.active("b:"+it.id)}?.let {key to it}
    }
    if(queued!=null) {
        images.apply(queued.second,settings.screen)
        library.vault.mark(queued.first,false,text="done")
        return true
    }
    val pool=try {
        candidates(filter,settings.useFavorites)
    } catch (e:IOException) {
        if(!settings.offline || settings.useFavorites || keyword.isNotBlank() || filter.topic!=Topic.All) throw e
        images.info().photos.filter { it.source in filter.active && filter.matches(it) }
    }
    val choices=pool.filterNot { it.id in skipped || library.vault.active("b:"+it.id) }
    if (choices.isEmpty()) return false
    // 先尝试未用过的壁纸。收藏很少时从最久未使用的开始，防止用尽后停止轮换。
    val ordered = choices.sortedBy { photo ->
        val index = recent.indexOf(photo.id)
        if (index < 0) 0 else recent.size - index
    }
    for (photo in ordered.take(3)) {
        try {
            images.original(photo)
        } catch (e: IOException) {
            currentCoroutineContext().ensureActive()
            Log.w("Lanyu", "轮换原图不可用 ${photo.id}，尝试下一张 ${e.message}")
            continue
        }
        currentCoroutineContext().ensureActive()
        val split=settings.screen==Screen.Both && settings.different
        images.apply(photo, if(split) Screen.Home else settings.screen)
        val next=ordered.firstOrNull {it.id!=photo.id}
        if(next!=null && (split || settings.prefetch)) {
            try {
                if(split) images.apply(next,Screen.Lock) else images.original(next)
            } catch(e:IOException) {Log.w("Lanyu","第二张壁纸不可用")}
        }
        return true
    }
    throw IOException("候选壁纸下载失败")
}

class RotationWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val app = applicationContext as LanyuApp
        val settings = app.library.settings()
        if (!settings.automatic) return Result.success()
        return try {
            if(app.cloud.automatic) {
                try { app.cloud.sync() }
                catch(e:Exception){ currentCoroutineContext().ensureActive();Log.w("Lanyu","轮换前同步失败，使用本机库") }
            }
            if (!app.rotate(settings)) Log.i("Lanyu", "轮换没有符合条件的图片，等待下一周期")
            Result.success()
        } catch (e: Exception) {
            currentCoroutineContext().ensureActive()
            val retry = e is IOException && runAttemptCount < 2
            Log.w("Lanyu", "轮换失败，重试=$retry ${e.message}")
            if (retry) Result.retry() else Result.success()
        }
    }

    companion object {
        private const val TASK = "lanyu-wallpaper"

        fun schedule(context: Context, settings: Settings) {
            val manager = WorkManager.getInstance(context)
            if (!settings.automatic) {
                manager.cancelUniqueWork(TASK)
                Log.i("Lanyu", "已取消定时换壁纸")
                return
            }
            val interval = settings.minutes.toLong()
            // 第一次到期再换图，调整间隔时重置倒计时，避免重复创建任务。
            val builder = PeriodicWorkRequestBuilder<RotationWorker>(interval, TimeUnit.MINUTES)
                .setInitialDelay(interval, TimeUnit.MINUTES)
            val constraints = Constraints.Builder()
                .setRequiresBatteryNotLow(settings.battery)
                .setRequiresCharging(settings.charge)
            if (!settings.useFavorites) {
                if(settings.unmetered) constraints.setRequiredNetworkType(NetworkType.UNMETERED)
                else if(!settings.offline) constraints.setRequiredNetworkType(NetworkType.CONNECTED)
            }
            builder.setConstraints(constraints.build())
            manager.enqueueUniquePeriodicWork(TASK, ExistingPeriodicWorkPolicy.CANCEL_AND_REENQUEUE, builder.build())
            Log.i("Lanyu", "启用定时换壁纸 间隔=$interval 分钟，收藏=${settings.useFavorites}")
        }
    }
}
