package com.xialiu.lanyu

enum class Source(val label: String) {
    Photo("摄影"), Wallhaven("Wallhaven"), Commons("维基精选"),
    Nasa("NASA"), Eso("ESO 星空"), Met("大都会艺术")
}

enum class Topic(val label: String, val keyword: String = "") {
    All("全部"), Nature("自然", "nature"), City("城市", "city"), Ocean("海洋", "ocean"),
    Space("星空", "space"), Animals("动物", "animals"), Minimalism("极简", "minimalism"), Anime("动漫")
}

enum class Format(val label: String) {
    All("全部方向"), Portrait("竖屏"), Landscape("横屏"), UltraWide("超宽屏")
}

enum class Appearance(val label: String) {
    System("跟随系统"), Light("浅色"), Dark("深色")
}

enum class Screen(val label: String) {
    Home("桌面"), Lock("锁屏"), Both("桌面和锁屏")
}

data class Photo(
    val id: String,
    val width: Int,
    val height: Int,
    val thumb: String,
    val full: String,
    val link: String,
    val title: String,
    val author: String
) {
    val source get() = when (id.substringBefore('-')) {
        "wh" -> Source.Wallhaven
        "wiki" -> Source.Commons
        "nasa" -> Source.Nasa
        "eso" -> Source.Eso
        "met" -> Source.Met
        else -> Source.Photo
    }
    val ratio get() = width.toFloat() / height
    fun retention(sw:Int,sh:Int):Float {
        val relative=ratio*sh.coerceAtLeast(1)/sw.coerceAtLeast(1)
        return minOf(relative,1f/relative)
    }
    val resolution get() = "$width × $height"
    val tier get() = when {
        maxOf(width, height) >= 5120 -> "5K"
        maxOf(width, height) >= 3840 -> "4K"
        else -> null
    }
}

data class Filter(
    val sources: Set<Source> = Source.entries.toSet(),
    val topic: Topic = Topic.All,
    val format: Format = Format.Portrait,
    val highRes: Boolean = false,
    val latest: Boolean = false,
    val keyword:String="",
    val color:String="",
    val edge:Int=0,
    val fit:Boolean=false,
    val native:Boolean=false,
    val screenW:Int=0,
    val screenH:Int=0
) {
    // 主题只临时切到 Wallhaven，回到“全部”时恢复原来的勾选。
    val active get() = if (topic == Topic.All && keyword.isBlank() && color.isEmpty()) sources else setOf(Source.Wallhaven)

    fun matches(photo: Photo): Boolean {
        if (photo.width <= 0 || photo.height <= 0 || (highRes && photo.tier == null)) return false
        if(maxOf(photo.width,photo.height)<edge)return false
        if(native && (photo.width<screenW || photo.height<screenH))return false
        if(fit && screenW>0 && screenH>0 && photo.retention(screenW,screenH)<.9f)return false
        return when (format) {
            Format.All -> true
            Format.Portrait -> photo.height > photo.width
            Format.Landscape -> photo.width > photo.height
            Format.UltraWide -> photo.ratio >= 2.3f
        }
    }
}

data class Settings(
    val filter: Filter = Filter(),
    val appearance: Appearance = Appearance.System,
    val followWallpaper: Boolean = true,
    val useFavorites: Boolean = false,
    val automatic: Boolean = false,
    val minutes: Int = 60,
    val screen: Screen = Screen.Home,
    val rotationFormat: Format = Format.Portrait,
    val followFeed: Boolean = true,
    val rotationSources: Set<Source> = Source.entries.toSet(),
    val smart:Int=0,
    val avoidDays:Int=0,
    val unmetered:Boolean=false,
    val battery:Boolean=false,
    val charge:Boolean=false,
    val offline:Boolean=false,
    val prefetch:Boolean=false,
    val different: Boolean = false,
    val lockPlan: String = "",
    val lockMinutes: Int = 0
) {
    val separateLock get() = screen == Screen.Both && different && (lockPlan.isNotEmpty() || lockMinutes > 0)

    // 独立周期启用后，桌面任务只改桌面。取消分屏时已唤醒的锁屏任务也须跳过。
    fun scheduledTarget(lockTask: Boolean): Screen? = when {
        !automatic -> null
        !separateLock -> if (lockTask) null else screen
        lockTask -> Screen.Lock
        else -> Screen.Home
    }

    // 单独配置轮换时保留清晰度，但清除发现页主题，以免覆盖轮换图库。
    val rotationFilter get() = filter.copy(
        format = rotationFormat,
        keyword=if(followFeed) filter.keyword else "",color=if(followFeed) filter.color else "",
        sources = if (followFeed) filter.sources else rotationSources,
        topic = if (followFeed) filter.topic else Topic.All
    )
}

data class Page(val photos: List<Photo>, val more: Boolean)

fun mixedPage(pages: List<Page>): Page {
    val photos = buildList {
        repeat(pages.maxOfOrNull { it.photos.size } ?: 0) { index ->
            for (page in pages) page.photos.getOrNull(index)?.let { add(it) }
        }
    }
    // 只在不同图库之间折叠相同原图，同源条目仍以稳定 ID 为准。
    val origin=mutableMapOf<String,Source>()
    return Page(photos.distinctBy { it.id }.filter { origin.getOrPut(it.full){it.source}==it.source }, pages.any { it.more })
}
