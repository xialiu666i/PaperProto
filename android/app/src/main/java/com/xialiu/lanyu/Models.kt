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
    val latest: Boolean = false
) {
    // 主题只临时切到 Wallhaven，回到“全部”时恢复原来的勾选。
    val active get() = if (topic == Topic.All) sources else setOf(Source.Wallhaven)

    fun matches(photo: Photo): Boolean {
        if (photo.width <= 0 || photo.height <= 0 || (highRes && photo.tier == null)) return false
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
    val rotationSources: Set<Source> = Source.entries.toSet()
) {
    // 单独配置轮换时保留清晰度，但清除发现页主题，以免覆盖轮换图库。
    val rotationFilter get() = filter.copy(
        format = rotationFormat,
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
    return Page(photos.distinctBy { it.id }, pages.any { it.more })
}
