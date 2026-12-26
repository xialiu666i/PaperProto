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
import androidx.work.workDataOf
import kotlinx.coroutines.sync.withLock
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

// 通知、桌面小组件和两条周期任务都可能同时唤醒。串行选图，防止重复消费队列。
suspend fun LanyuApp.rotate(settings: Settings, lockTask: Boolean? = null): Boolean = rotationLock.withLock {
    if (!settings.separateLock) return@withLock rotateOne(settings)
    val home = lockTask != true && rotateOne(settings.copy(screen = Screen.Home))
    if (lockTask == false) return@withLock home
    val target = library.lockSettings(settings) ?: return@withLock home
    val desktop = library.vault.history(Screen.Home).firstOrNull()
    rotateOne(target, desktop?.id, useQueue = false) || home
}

private suspend fun LanyuApp.rotateOne(settings: Settings, exclude: String? = null, useQueue: Boolean = true): Boolean {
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
    val queued=if (!useQueue) null else library.vault.entries("q:"+library.vault.device+":").asReversed().firstNotNullOfOrNull { (key,row)->
        row.optJSONObject("photo")?.photo()?.takeIf {library.vault.available(it) && filter.matches(it) && !library.vault.active("b:"+it.id)}?.let {key to it}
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
    val choices=pool.filterNot { it.id == exclude || it.id in skipped || library.vault.active("b:"+it.id) }
    if (choices.isEmpty()) return false
    // 先尝试未用过的壁纸。收藏很少时从最久未使用的开始，防止用尽后停止轮换。
    val ranked = if (settings.smart == 4 && !settings.useFavorites) {
        // 每个图源先保留一票，再按未屏蔽的在线收藏追加至多四票，优先级低于近期去重。
        val votes = library.favorites.filterNot { it.id.startsWith("local-") || library.vault.active("b:" + it.id) }
        val weights = votes.groupingBy { it.source }.eachCount()
        choices.flatMap { photo -> List(1 + minOf(4, weights[photo.source] ?: 0)) { photo } }
            .shuffled().distinctBy { it.id }
    } else choices
    val ordered = ranked.sortedBy { photo ->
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
        val lockTask = inputData.getBoolean(LOCK_TASK, false)
        val settings = app.library.settings()
        val target = settings.scheduledTarget(lockTask) ?: return Result.success()
        return try {
            if (app.cloud.automatic || app.cloud.receive) {
                val vault = app.library.vault
                fun lastChange() = vault.entries("h:" + vault.device + ":").firstOrNull()?.first
                val before = lastChange()
                try { app.cloud.sync() }
                catch(e: Exception) {
                    currentCoroutineContext().ensureActive()
                    Log.w("Lanyu", "轮换前同步失败，使用本机库")
                }
                // 即使确认上传失败，已经成功的遥控或用户手动换图也优先于周期任务。
                if (before != lastChange()) {
                    Log.i("Lanyu", "同步期间已换图，跳过本轮定时任务")
                    return Result.success()
                }
            }
            val current = app.library.settings()
            if (current.scheduledTarget(lockTask) != target) return Result.success()
            if (!app.rotate(current, lockTask)) Log.i("Lanyu", "轮换没有符合条件的图片，等待下一周期")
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

        private const val LOCK_TASK = "lanyu-wallpaper-lock"

        fun schedule(context: Context, old: Settings, settings: Settings) {
            val manager = WorkManager.getInstance(context)
            for (lockTask in listOf(false, true)) {
                val name = if (lockTask) LOCK_TASK else TASK
                val target = settings.scheduledTarget(lockTask)
                val previous = old.scheduledTarget(lockTask)
                if (target == null) {
                    if (previous != null) manager.cancelUniqueWork(name)
                    continue
                }
                fun interval(s: Settings) = if (lockTask && s.lockMinutes > 0) s.lockMinutes else s.minutes
                fun constraints(s: Settings) = Constraints.Builder()
                    .setRequiresBatteryNotLow(s.battery)
                    .setRequiresCharging(s.charge)
                    .setRequiredNetworkType(when {
                        s.unmetered -> NetworkType.UNMETERED
                        s.offline || (s.useFavorites && (!lockTask || s.lockPlan.isEmpty())) -> NetworkType.NOT_REQUIRED
                        else -> NetworkType.CONNECTED
                    }).build()

                // 只重建间隔或运行条件变化的任务，修改锁屏设置不会重置桌面的倒计时。
                if (previous != null && interval(old) == interval(settings) && constraints(old) == constraints(settings)) continue
                val minutes = interval(settings).toLong()
                val work = PeriodicWorkRequestBuilder<RotationWorker>(minutes, TimeUnit.MINUTES)
                    .setInitialDelay(minutes, TimeUnit.MINUTES)
                    .setInputData(workDataOf(LOCK_TASK to lockTask))
                    .setConstraints(constraints(settings))
                    .build()
                manager.enqueueUniquePeriodicWork(name, ExistingPeriodicWorkPolicy.CANCEL_AND_REENQUEUE, work)
                Log.i("Lanyu", "已安排${target.label}轮换 间隔=$minutes 分钟")
            }
        }
    }
}
