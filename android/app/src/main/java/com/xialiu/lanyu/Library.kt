package com.xialiu.lanyu

import android.content.SharedPreferences
import android.util.Log
import androidx.core.content.edit
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

internal fun JSONArray.objects() = (0 until length()).mapNotNull { optJSONObject(it) }

internal fun JSONObject.text(key: String) = if (isNull(key)) "" else optString(key).trim()

// 摄影接口、共享图录与本地收藏使用相同的字段，离线打开时仍保留原始尺寸、署名和来源。
internal fun JSONObject.photo(): Photo? {
    val urls = optJSONObject("urls") ?: return null
    val full = listOf("full", "wp", "raw", "small").map(urls::text).firstOrNull { it.startsWith("https://") }
        ?: return null
    val thumb = urls.text("thumb").ifEmpty { urls.text("small") }.ifEmpty { full }
    return Photo(
        text("id"), optInt("width"), optInt("height"), thumb, full,
        if (optBoolean("linkable", true)) text("link") else "", text("heading"), text("creator")
    ).takeIf { it.id.isNotEmpty() && it.width > 0 && it.height > 0 }
}

internal fun Photo.json(): JSONObject = JSONObject()
    .put("id", id).put("width", width).put("height", height)
    .put("link", link).put("heading", title).put("creator", author)
    .put("urls", JSONObject().put("thumb", thumb).put("full", full))

class Library(private val prefs: SharedPreferences, available: (Photo) -> Boolean) {
    val vault = Vault(prefs, available)
    init {
        val legacy = try {
            JSONArray(prefs.getString("favorites", "[]")).objects().mapNotNull { it.photo() }
        } catch (e: JSONException) {
            Log.w("Lanyu", "旧版收藏读取失败", e)
            emptyList()
        }
        vault.migrate(legacy)
    }
    private inline fun <reified T : Enum<T>> option(key: String, fallback: T): T {
        val name = prefs.getString(key, null)
        return enumValues<T>().firstOrNull { it.name == name } ?: fallback
    }

    private fun sources(key: String): Set<Source> {
        val names = prefs.getStringSet(key, null).orEmpty()
        return Source.entries.filter { it.name in names }.toSet().ifEmpty { Source.entries.toSet() }
    }

    fun settings() = Settings(
        filter = Filter(sources("feed"), option("topic", Topic.All), option("format", Format.Portrait),
            prefs.getBoolean("highRes", false), prefs.getBoolean("latest", false),
            prefs.getString("keyword","").orEmpty(),prefs.getString("color","").orEmpty(),prefs.getInt("edge",0),
            prefs.getBoolean("fit",false),prefs.getBoolean("native",false),
            android.content.res.Resources.getSystem().displayMetrics.widthPixels,
            android.content.res.Resources.getSystem().displayMetrics.heightPixels),
        appearance = option("appearance", Appearance.System),
        followWallpaper = prefs.getBoolean("followWallpaper", true),
        useFavorites = prefs.getBoolean("useFavorites", false),
        automatic = prefs.getBoolean("automatic", false),
        minutes = prefs.getInt("minutes", 60),
        screen = option("screen", Screen.Home),
        rotationFormat = option("rotationFormat", Format.Portrait),
        followFeed = prefs.getBoolean("followFeed", true),
        rotationSources = sources("rotation"),
        smart=prefs.getInt("smart",0),avoidDays=prefs.getInt("days",0),battery=prefs.getBoolean("battery",false),
        unmetered=prefs.getBoolean("wifi",false),charge=prefs.getBoolean("charge",false),offline=prefs.getBoolean("offline",false),
        prefetch=prefs.getBoolean("prefetch",false),different=prefs.getBoolean("different",false),
        lockPlan=prefs.getString("lockPlan", "").orEmpty(),
        lockMinutes=prefs.getInt("lockMinutes", 0)
    )

    fun save(settings: Settings, resetPage: Boolean) {
        val filter = settings.filter
        prefs.edit {
            putStringSet("feed", filter.sources.map { it.name }.toSet())
            putString("topic", filter.topic.name)
            putString("format", filter.format.name)
            putBoolean("highRes", filter.highRes)
            putBoolean("latest", filter.latest)
            putString("keyword",filter.keyword)
            putString("color",filter.color)
            putInt("edge",filter.edge)
            putBoolean("fit",filter.fit)
            putBoolean("native",filter.native)
            putInt("smart",settings.smart)
            putInt("days",settings.avoidDays)
            putBoolean("wifi",settings.unmetered)
            putBoolean("battery",settings.battery)
            putBoolean("charge",settings.charge)
            putBoolean("offline",settings.offline)
            putBoolean("prefetch",settings.prefetch)
            putBoolean("different",settings.different)
            putString("lockPlan", settings.lockPlan)
            putInt("lockMinutes", settings.lockMinutes)
            putString("appearance", settings.appearance.name)
            putBoolean("followWallpaper", settings.followWallpaper)
            putBoolean("useFavorites", settings.useFavorites)
            putBoolean("automatic", settings.automatic)
            putInt("minutes", settings.minutes)
            putString("screen", settings.screen.name)
            putString("rotationFormat", settings.rotationFormat.name)
            putBoolean("followFeed", settings.followFeed)
            putStringSet("rotation", settings.rotationSources.map { it.name }.toSet())
            if (resetPage) remove("startPage")
        }
    }

    var startPage: Int
        get() = prefs.getInt("startPage", 1)
        set(value) = prefs.edit { putInt("startPage", value) }

    val favorites: List<Photo> get() = vault.photos("f:")

    // 跨端方案使用稳定的图源名。时间间隔、设备比例、目标屏幕均由接收端决定。
    fun savePlan(name:String, s:Settings) {
        fun ids(values:Set<Source>)=values.joinToString(","){if(it==Source.Photo)"photography" else it.name.lowercase()}
        val plan=JSONObject().put("sources",ids(s.filter.sources)).put("rotation",if(s.followFeed)"" else ids(s.rotationSources))
            .put("mode",s.smart).put("days",s.avoidDays).put("favorites",s.useFavorites)
            .put("keyword",s.filter.keyword).put("color",s.filter.color).put("edge",s.filter.edge)
            .put("hd",s.filter.highRes).put("topic",s.filter.topic.name.lowercase())
        vault.mark("p:$name",true,text=plan.toString())
    }
    fun readPlan(record:JSONObject, current:Settings):Settings {
        val plan=JSONObject(record.getString("text"))
        fun sources(value:String)=Source.entries.filter {source->
            (if(source==Source.Photo)"photography" else source.name.lowercase()) in value.split(",")
        }.toSet()
        val feed=sources(plan.getString("sources"))
        require(feed.isNotEmpty())
        val rotation=sources(plan.optString("rotation"))
        return current.copy(filter=current.filter.copy(sources=feed,highRes=plan.optBoolean("hd"),
            topic=Topic.entries.firstOrNull{it.name.equals(plan.text("topic"),true)}?:Topic.All,
            keyword=plan.text("keyword"),color=plan.text("color").takeIf{it.matches(Regex("[0-9a-f]{6}"))}.orEmpty(),
            edge=plan.optInt("edge").coerceIn(0,99999)),smart=plan.optInt("mode").coerceIn(0,3),
            avoidDays=plan.optInt("days").takeIf{it==7||it==30}?:0,useFavorites=plan.optBoolean("favorites"),
            followFeed=rotation.isEmpty(),rotationSources=rotation.ifEmpty {current.rotationSources})
    }
    fun lockSettings(current: Settings): Settings? {
        val target = current.copy(screen = Screen.Lock)
        if (current.lockPlan.isEmpty()) return target
        val plan = vault.entries("p:").firstOrNull { it.first == "p:" + current.lockPlan }
        if (plan == null) {
            Log.i("Lanyu", "锁屏方案已移除，保留锁屏壁纸")
            return null
        }
        return readPlan(plan.second, target)
    }
    fun focus(id:String)=prefs.getFloat("crop.$id",.5f)
    fun saveFocus(id:String,value:Float) = prefs.edit { putFloat("crop.$id",value.coerceIn(0f,1f)) }

    val recent get() = prefs.getString("recent", "").orEmpty().split(',').filter { it.isNotEmpty() }

    fun remember(photo: Photo, screen: Screen) {
        vault.remember(photo, screen)
        val history = (listOf(photo.id) + recent).distinct().take(50)
        prefs.edit { putString("recent", history.joinToString(",")) }
    }
}
