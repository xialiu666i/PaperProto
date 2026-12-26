package com.xialiu.lanyu

import android.app.Application
import android.util.Log
import android.widget.Toast
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.io.IOException
import kotlin.random.Random
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch

class LanyuModel(application: Application) : AndroidViewModel(application) {
    private val app = application as LanyuApp
    private val library = app.library
    val images = app.images
    val gallery = app.gallery
    val cloud = app.cloud
    val vault = library.vault
    fun focus(photo:Photo)=library.focus(photo.id)
    fun setFocus(photo:Photo,value:Float)=library.saveFocus(photo.id,value)
    var shelf by mutableStateOf("全部")
    var query by mutableStateOf("")
    var pairLink by mutableStateOf<android.net.Uri?>(null)
    var goLibrary by mutableStateOf(false)
    var selecting by mutableStateOf(false)
    var selected by mutableStateOf(setOf<String>())
    fun select(photo:Photo) {
        selected=if(photo.id in selected) selected-photo.id else selected+photo.id
    }
    fun finishSelection(){ selecting=false; selected=emptySet() }
    fun batch(items:List<Photo>,action:String,group:String="") {
        if(action=="save") {
            perform("批量保存") {
                var count=0
                for(photo in items) {
                    try{images.save(photo);count++}
                    catch(e:Exception){currentCoroutineContext().ensureActive();Log.w("Lanyu","跳过未能保存的图片")}
                }
                "已保存 $count / ${items.size} 张"
            }
        } else {
            vault.batch { for(photo in items) {
                when(action){
                    "restore" ->vault.favorite(photo,true)
                    "remove" ->vault.favorite(photo,false)
                    "move" ->{
                        if(shelf.startsWith("夹 · ")) vault.mark("m:"+shelf.removePrefix("夹 · ")+":"+photo.id,false,photo)
                        vault.mark("m:$group:"+photo.id,true,photo)
                        vault.favorite(photo,true)
                    }
                    "hide"->vault.mark("b:"+photo.id,true,photo)
                    "show"->vault.mark("b:"+photo.id,false,photo)
                }
            } }
            editsDone()
        }
        finishSelection()
    }
    var revision by mutableIntStateOf(0)
    var syncing by mutableStateOf(false)
    var status by mutableStateOf("")
    private var syncJob: Job? = null
    private var syncPending=false

    fun refreshLibrary() {
        favorites=library.favorites
        photos=photos.filterNot {vault.active("b:"+it.id)}
        revision++
    }

    fun editsDone() {
        refreshLibrary()
        if (cloud.automatic) sync(false)
    }

    fun sync(manual:Boolean=true) {
        if (syncing) { syncPending=true; return }
        if(cloud.address.isEmpty())return
        syncJob?.cancel()
        syncJob=viewModelScope.launch {
            if(!manual) kotlinx.coroutines.delay(1200)
            syncing=true
            try {
                cloud.sync()
                status="同步完成"
                refreshLibrary()
                if(manual) message(status)
            } catch(e:Exception) {
                currentCoroutineContext().ensureActive()
                status="同步失败 · "+(e.message ?: "检查连接")
                Log.w("Lanyu","同步失败 ${e.javaClass.simpleName}")
                if(manual) message(status)
            } finally {
                syncing=false
                if(syncPending) {syncPending=false;sync(true)}
            }
        }
    }
    fun sendDevice(key:String, action:String,photo: Photo?=null) {
        if(photo?.id?.startsWith("local-")==true && !cloud.backup) {
            message("请先开启本地原图同步")
            return
        }
        val kind=if(action=="queue")"q" else "c"
        vault.mark("$kind:"+key.removePrefix("d:")+":"+java.util.UUID.randomUUID(),true,photo,action)
        sync()
    }
    fun backupPhoto(photo:Photo)=perform("备份原图") {
        val file=images.original(photo)
        images.importPhoto(android.net.Uri.fromFile(file))
        editsDone()
        "已保存本地副本，开启原图同步可上传"
    }
    fun importImages(uris: List<android.net.Uri>) = perform("导入图片") {
        var count=0
        for (uri in uris) {
            try {images.importPhoto(uri); count++}
            catch(e:Exception){currentCoroutineContext().ensureActive();Log.w("Lanyu","导入失败 ${e.javaClass.simpleName}")}
        }
        editsDone()
        "已导入 $count / ${uris.size} 张"
    }
    fun hide(photo: Photo) {
        val key="b:"+photo.id
        vault.mark(key,!vault.active(key),photo)
        if(vault.active(key)) photos=photos.filterNot {it.id==photo.id}
        editsDone()
    }
    fun addTo(group:String, selection:List<Photo>) {
        vault.mark("g:$group",true)
        for(photo in selection) {
            if(!vault.active("f:"+photo.id)) vault.favorite(photo,true)
            vault.mark("m:$group:"+photo.id,true,photo)
        }
        editsDone()
    }
    fun savePlan(name:String){
        library.savePlan(name,settings)
        editsDone()
    }
    fun loadPlan(row:org.json.JSONObject){
        try{change(library.readPlan(row,settings));message("已应用方案")}
        catch(e:Exception){message("方案格式有误")}
    }
    fun previous() {
        val list=vault.photos("h:"+vault.device+":")
        val photo=list.getOrNull(1)
        if(photo==null) message("还没有上一张壁纸") else apply(photo,settings.screen)
    }
    fun shown():List<Photo> {
        val list=when(shelf){
            "全部"-> favorites
            "历史"-> vault.photos("h:")
            "今日精选" -> (favorites+photos).distinctBy {it.id}
                .filter { !vault.active("b:"+it.id) && settings.filter.matches(it)}
                .sortedBy { (java.time.LocalDate.now().toString()+it.id).hashCode() }.take(12)
            "待换" -> vault.photos("q:"+vault.device+":")
            "常用" -> {
                val counts=vault.entries("h:").mapNotNull {it.second.optJSONObject("photo")?.text("id")}.groupingBy {it}.eachCount()
                vault.photos("h:").sortedByDescending {counts[it.id]?:0}
            }
            "屏蔽"-> vault.photos("b:")
            "最近删除"-> vault.photos("f:",false)
            "本地"-> favorites.filter {it.id.startsWith("local-")}
            else -> {
                val name=shelf.removePrefix("夹 · ")
                val cover=vault.cover(name)
                vault.members(name).sortedByDescending {it.id==cover?.id}
            }
        }
        return list.filter { query.isBlank() || listOf(it.title,it.author,it.source.label,it.resolution,it.id).any { value-> value.contains(query,true) } }
    }

    var settings by mutableStateOf(library.settings())
        private set
    var favorites by mutableStateOf(library.favorites)
        private set
    var cache by mutableStateOf(CacheInfo())
        private set
    var photos by mutableStateOf(emptyList<Photo>())
        private set
    var loading by mutableStateOf(false)
        private set
    var refreshing by mutableStateOf(false)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var more by mutableStateOf(false)
        private set
    var detail by mutableStateOf<Photo?>(null)
    var shuffling by mutableStateOf(false)
        private set
    var busy by mutableStateOf<String?>(null)
        private set
    var checking by mutableStateOf(false)
        private set
    var update by mutableStateOf<String?>(null)
        private set

    private var feedJob: Job? = null
    private var randomJob: Job? = null
    private var nextPage = 1
    private var nextCheck = 0L

    init {
        fetch(library.startPage)
    }

    fun change(new: Settings) {
        val old = settings
        val reset = old.filter != new.filter
        library.save(new, reset)
        settings = new
        if (old.automatic != new.automatic || (new.automatic &&
                (old.minutes != new.minutes || old.useFavorites != new.useFavorites || old.battery!=new.battery || old.charge!=new.charge || old.unmetered!=new.unmetered || old.offline!=new.offline))) {
            RotationWorker.schedule(app, new)
        }
        if (reset || old.useFavorites != new.useFavorites) {
            cancelShuffle()
        }
        if (reset) {
            photos = emptyList()
            fetch(1)
        }
    }

    fun toggle(photo: Photo) {
        vault.favorite(photo,!vault.active("f:"+photo.id))
        editsDone()
    }

    fun clearFavorites() {
        vault.batch { favorites.forEach { vault.favorite(it,false) } }
        editsDone()
        Log.i("Lanyu", "已清空收藏")
    }

    fun refresh() = fetch(Random.nextInt(1, 25))

    fun loadMore() {
        if (!loading && more) fetch(nextPage, append = true)
    }

    private fun fetch(start: Int, append: Boolean = false) {
        feedJob?.cancel()
        val filter = settings.filter
        val previous = if (append) photos else emptyList()
        loading = true
        refreshing = !append && photos.isNotEmpty()
        error = null
        more = false
        feedJob = viewModelScope.launch {
            try {
                var page = start
                var first = start
                var result: Page
                var fresh: List<Photo>
                var preview = emptyList<Photo>()
                val seen = previous.mapTo(hashSetOf()) { it.id }
                // 稀有比例可能整页无匹配。最多连续查三页，短目录随机越界时从第一页重试。
                do {
                    result = if (photos.isEmpty()) {
                        gallery.page(filter, page) { ready ->
                            preview = ready.filterNot {vault.active("b:"+it.id)}.take(8)
                            photos = preview
                        }
                    } else gallery.page(filter, page)
                    fresh = result.photos.filter { it.id !in seen && !vault.active("b:"+it.id) }
                    if (fresh.isNotEmpty()) break
                    if (!append && first > 1) {
                        first = 1
                        page = 1
                    } else if (result.more && page - first < 2) {
                        page++
                    } else break
                } while (true)
                currentCoroutineContext().ensureActive()
                // 首批卡片可能已经被用户点选。慢图库返回后只补齐缺少的图片，避免重排首屏。
                photos = if (preview.isEmpty()) previous + fresh else (preview + fresh).distinctBy { it.id }
                more = result.more && fresh.isNotEmpty()
                nextPage = page + 1
                if (!append) library.startPage = first
                if (photos.isEmpty()) error = "没有符合条件的壁纸，试试调整筛选"
            } catch (e: Exception) {
                currentCoroutineContext().ensureActive()
                Log.w("Lanyu", "第 $start 页加载失败", e)
                more = append
                error = "图库连接失败，请检查网络或更换图库"
            } finally {
                // 过期请求退出时不能重置新请求的加载状态。
                if (currentCoroutineContext()[Job]?.isActive == true) {
                    loading = false
                    refreshing = false
                }
            }
        }
    }

    fun cancelShuffle() {
        randomJob?.cancel()
        shuffling = false
    }

    fun shuffle() {
        if (shuffling) return
        shuffling = true
        randomJob = viewModelScope.launch {
            try {
                val choices = app.candidates(settings.filter, settings.useFavorites)
                if (choices.isEmpty()) message(emptyMessage()) else detail = choices.first()
            } catch (e: Exception) {
                currentCoroutineContext().ensureActive()
                Log.w("Lanyu", "随机预览失败", e)
                message("随机取图失败，请检查网络")
            } finally {
                if (currentCoroutineContext()[Job]?.isActive == true) shuffling = false
            }
        }
    }

    private fun emptyMessage() = if (settings.useFavorites) "收藏里没有符合条件的壁纸" else "没有匹配的壁纸，请调整筛选"

    fun readCache() {
        viewModelScope.launch { cache = images.info() }
    }

    fun clearCache() = perform("清理缓存") {
        images.clear()
        cache = images.info()
        "已清除图片缓存"
    }

    fun save(photo: Photo) = perform("保存原图") {
        images.save(photo)
        "原图已保存至相册「岚屿」"
    }

    fun apply(photo: Photo, target: Screen) = perform("设置壁纸") {
        images.apply(photo, target)
        editsDone()
        "已设为${target.label}壁纸"
    }

    fun rotate() = perform("随机换图") {
        val snapshot = settings
        if (app.rotate(snapshot)) { editsDone(); "已更换${snapshot.screen.label}壁纸" } else emptyMessage()
    }

    private fun perform(action: String, block: suspend () -> String) {
        if (busy != null) return
        busy = action
        viewModelScope.launch {
            try {
                message(block())
            } catch (e: Exception) {
                currentCoroutineContext().ensureActive()
                Log.w("Lanyu", "$action 失败", e)
                message(if (e is SecurityException) "系统限制了此操作" else "${action}失败，请重试")
            } finally {
                busy = null
            }
        }
    }

    private fun message(text: String) = Toast.makeText(app, text, Toast.LENGTH_SHORT).show()

    fun checkUpdate(manual: Boolean = false) {
        if (checking || (!manual && System.currentTimeMillis() < nextCheck)) return
        checking = true
        viewModelScope.launch {
            try {
                update = androidRelease()
                nextCheck = System.currentTimeMillis() + 86_400_000
                if (manual && update == null) message("暂无新版安卓安装包")
            } catch (e: IOException) {
                nextCheck = System.currentTimeMillis() + 900_000
                if (manual) message("检查失败，请稍后重试")
            } finally {
                checking = false
            }
        }
    }
}

const val RELEASES = "https://github.com/xialiu666i/PaperProto/releases"

internal fun newerVersion(tag: String, current: String): String? {
    if (!tag.matches(Regex("v[0-9]+[.][0-9]+[.][0-9]+"))) return null
    val version = tag.drop(1)
    val installed = current.split('.').map { it.toInt() }
    for ((index, part) in version.split('.').withIndex()) {
        val number = part.toIntOrNull() ?: return null
        if (number != installed[index]) return version.takeIf { number > installed[index] }
    }
    return null
}

private suspend fun androidRelease(): String? {
    val endpoints = listOf("https://api.github.com/repos/xialiu666i/PaperProto/releases/latest",
        "$RELEASES/latest/download/Lanyu-update.json")
    for (endpoint in endpoints) {
        try {
            val release = document(endpoint)
            if (release.getBoolean("draft") || release.getBoolean("prerelease")) return null
            val tag = release.getString("tag_name")
            Log.i("Lanyu", "检查安卓更新 ${BuildConfig.VERSION_NAME} / $tag")
            val version = newerVersion(tag, BuildConfig.VERSION_NAME) ?: return null
            // 只接受当前仓库的正式 Android 附件，跳过仅发布了其他平台的版本。
            val name = "Lanyu-Android-$version.apk"
            return version.takeIf {
                release.getJSONArray("assets").objects().any { it.text("name") == name && it.optLong("size") > 0 }
            }
        } catch (e: Exception) {
            currentCoroutineContext().ensureActive()
            Log.w("Lanyu", "更新清单请求失败 ${e.message}")
        }
    }
    throw IOException("获取更新失败")
}
