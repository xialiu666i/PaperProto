package com.xialiu.lanyu

import android.content.Context
import android.os.SystemClock
import android.text.Html
import android.util.Log
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resumeWithException
import kotlin.coroutines.resume
import kotlin.random.Random
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import okhttp3.Call
import okhttp3.Callback
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.ResponseBody
import org.json.JSONObject

internal val http = OkHttpClient.Builder()
    .connectTimeout(8, TimeUnit.SECONDS)
    .readTimeout(15, TimeUnit.SECONDS)
    .addInterceptor { chain ->
        val agent = "Lanyu-Android/${BuildConfig.VERSION_NAME} (+https://github.com/xialiu666i/PaperProto)"
        chain.proceed(chain.request().newBuilder().header("User-Agent", agent).build())
    }.build()

// 切换筛选、关闭预览或停止后台任务时取消相应 HTTP 请求。响应体只在回调内读取和关闭。
internal suspend fun <T> request(builder: Request.Builder, seconds: Long, read: (ResponseBody) -> T): T =
    suspendCancellableCoroutine { continuation ->
        val call = http.newCall(builder.build())
        call.timeout().timeout(seconds, TimeUnit.SECONDS)
        continuation.invokeOnCancellation { call.cancel() }
        call.enqueue(object : Callback {
            override fun onFailure(call: Call, e: IOException) = continuation.resumeWithException(e)
            override fun onResponse(call: Call, response: Response) {
                try {
                    val result = response.use {
                        if (!it.isSuccessful) throw IOException("HTTP ${it.code} ${it.request.url.host}")
                        read(it.body ?: throw IOException("缺少响应内容"))
                    }
                    continuation.resume(result)
                } catch (e: Exception) {
                    continuation.resumeWithException(e)
                }
            }
        })
    }

internal suspend fun document(url: String, body: JSONObject? = null): JSONObject {
    val builder = Request.Builder().url(url)
    if (body != null) builder.post(body.toString().toRequestBody("application/json".toMediaType()))
    return request(builder, 14) { JSONObject(it.string()) }
}

class Gallery(private val context: Context) {
    private val catalog by lazy {
        context.resources.openRawResource(R.raw.gallery).bufferedReader().use { JSONObject(it.readText()) }
    }
    private val checks = ConcurrentHashMap<Source, Pair<Long, Boolean>>()

    fun health(source: Source): Boolean? {
        val (checkedAt, valid) = checks[source] ?: return null
        return valid.takeIf { SystemClock.elapsedRealtime() - checkedAt < 600_000L }
    }

    // 部分图站的拦截页也返回 200。缩略图、原图都通过文件头检查后才算可用。
    private suspend fun imageHeader(url: String): Boolean {
        val builder = Request.Builder().url(url).header("Range", "bytes=0-511")
        return request(builder, 8) { body ->
            val bytes = body.source().readByteString(12)
            bytes.hex().startsWith("ffd8ff") || bytes.hex().startsWith("89504e47") ||
                (bytes.utf8().startsWith("RIFF") && bytes.utf8().endsWith("WEBP"))
        }
    }

    suspend fun probe(source: Source): Boolean {
        val candidates = attempt(source) { load(source, Filter(format = Format.All), 1, false) }
        val valid = candidates?.photos.orEmpty().take(2).any { photo ->
            attempt(source) {
                coroutineScope {
                    val thumb = async { imageHeader(photo.thumb) }
                    val full = async { imageHeader(photo.full) }
                    thumb.await() && full.await()
                }
            } == true
        }
        currentCoroutineContext().ensureActive()
        checks[source] = SystemClock.elapsedRealtime() to valid
        Log.i("Lanyu", "图库检测 ${source.label} 可用=$valid")
        return valid
    }

    private suspend fun <T> attempt(source: Source, block: suspend () -> T): T? = try {
        block()
    } catch (e: Exception) {
        currentCoroutineContext().ensureActive()
        Log.w("Lanyu", "${source.label} 请求失败 ${e.message}")
        null
    }

    suspend fun page(
        filter: Filter,
        number: Int,
        random: Boolean = false,
        onPreview: ((List<Photo>) -> Unit)? = null
    ): Page = coroutineScope {
        val sources = Source.entries.filter { it in filter.active && health(it) != false }
        val pages = arrayOfNulls<Page>(sources.size)
        // 慢线路不阻塞首屏。先展示已返回的图库，合并时按固定顺序轮流取图。
        val preview = onPreview?.let { show ->
            launch {
                kotlinx.coroutines.delay(1200)
                val ready = mixedPage(pages.filterNotNull()).photos
                if (ready.isNotEmpty()) show(ready)
            }
        }
        sources.mapIndexed { index, source ->
            async {
                pages[index] = attempt(source) {
                    withContext(Dispatchers.IO) { load(source, filter, number, random) }
                }
            }
        }.awaitAll()
        preview?.cancel()
        val successful = pages.filterNotNull()
        if (successful.isEmpty()) throw IOException("图库暂时无法访问")
        if (random) {
            // 每个来源各投一个候选，避免馆藏条目多的来源占据随机结果。
            Page(successful.mapNotNull { it.photos.randomOrNull() }.shuffled(), false)
        } else {
            mixedPage(successful)
        }
    }

    private suspend fun load(source: Source, filter: Filter, number: Int, random: Boolean): Page {
        val result = when (source) {
            Source.Photo -> photography(filter, number, random)
            Source.Wallhaven -> wallhaven(filter, number, random)
            Source.Commons -> commons(if (random) Random.nextInt(1, 5) else number, filter.latest)
            Source.Nasa -> nasa(if (random) Random.nextInt(1, 5) else number)
            Source.Eso, Source.Met -> {
                val rows = catalog.getJSONArray(source.name.lowercase()).objects()
                val pool = rows.mapNotNull { it.photo() }.filter(filter::matches)
                val offset = (number - 1) * 16
                return if (random) Page(pool, false) else Page(pool.drop(offset).take(16), offset + 16 < pool.size)
            }
        }
        val photos = result.photos.filter(filter::matches)
        Log.d("Lanyu", "${source.label} 第 $number 页，匹配 ${photos.size}/${result.photos.size}")
        if (source == Source.Photo && random && photos.isEmpty()) {
            return load(source, filter, Random.nextInt(1, 9), false)
        }
        return Page(photos, result.more)
    }

    private suspend fun photography(filter: Filter, page: Int, random: Boolean): Page {
        val fields = "id creator width height link linkable heading urls { thumb small full wp raw }"
        val query = if (random) {
            "query { randomPhotos(count: 24) { $fields } }"
        } else {
            "query Photos(\$after: String, \$listId: ID, \$filters: PhotosFiltersInput) {" +
                "photos(after: \$after, listId: \$listId, filters: \$filters) { after entries { $fields } } }"
        }
        // 相同栏目在主备服务上有不同 ID，重试时同步切换。
        val routes = listOf(
            Triple("api.paperapp.net", "37cbb42f-c0e0-4a62-8232-9c1bbdc757fe", "f91f9660-4168-4ca0-91dd-690e170a8b49"),
            Triple("paper.nsns.in", "2244936390884196352", "2416408299759992832")
        )
        for ((host, discover, latest) in routes) {
            val vars = JSONObject()
            if (!random) {
                vars.put("listId", if (filter.latest) latest else discover)
                if (page > 1) vars.put("after", page.toString())
                if (filter.format == Format.Portrait) vars.put("filters", JSONObject().put("orien", "portrait"))
            }
            try {
                val body = JSONObject().put("query", query).put("variables", vars)
                val data = document("https://$host/graphql", body).getJSONObject("data")
                if (random) return Page(data.getJSONArray("randomPhotos").objects().mapNotNull { it.photo() }, false)
                val photos = data.getJSONObject("photos")
                return Page(photos.getJSONArray("entries").objects().mapNotNull { it.photo() }, photos.optInt("after") > page)
            } catch (e: Exception) {
                currentCoroutineContext().ensureActive()
                Log.w("Lanyu", "摄影线路 $host 失败 ${e.message}")
            }
        }
        throw IOException("摄影主备线路均不可用")
    }

    private suspend fun wallhaven(filter: Filter, page: Int, random: Boolean): Page {
        val sort = when {
            random -> "random"
            filter.latest -> "date_added"
            else -> "favorites"
        }
        val ratio = when (filter.format) {
            Format.All -> ""
            Format.Portrait -> "&ratios=portrait"
            Format.Landscape -> "&ratios=landscape"
            Format.UltraWide -> "&ratios=21x9,32x9"
        }
        val color=if(filter.color.isEmpty()) "" else "&colors="+filter.color
        val topic = if (filter.keyword.isNotBlank()) "&q="+android.net.Uri.encode(filter.keyword) else when (filter.topic) {
            Topic.All -> ""
            Topic.Anime -> "&categories=010"
            else -> "&q=${filter.topic.keyword}"
        }
        val data = document("https://wallhaven.cc/api/v1/search?purity=100&sorting=$sort$ratio$topic$color&page=$page")
        val photos = data.getJSONArray("data").objects().mapNotNull { row ->
            val id = row.text("id")
            if (row.text("purity") != "sfw" || id.isEmpty() || row.text("path").isEmpty()) return@mapNotNull null
            val thumbs = row.getJSONObject("thumbs")
            Photo("wh-$id", row.optInt("dimension_x"), row.optInt("dimension_y"),
                thumbs.text("original").ifEmpty { thumbs.text("large") }, row.text("path"),
                row.text("url"), "Wallhaven · $id", "")
        }
        return Page(photos, page < data.getJSONObject("meta").optInt("last_page"))
    }

    private suspend fun commons(page: Int, latest: Boolean): Page {
        val url = "https://commons.wikimedia.org/w/api.php?action=query&generator=search" +
            "&gsrsearch=filetype%3Abitmap%20incategory%3A%22Featured_pictures_of_landscapes%22" +
            "&gsrnamespace=6&gsrlimit=40&gsroffset=${(page - 1) * 40}&prop=imageinfo" +
            "&iiprop=size%7Curl%7Cextmetadata%7Cmime&iiurlwidth=500" +
            "&iiextmetadatafilter=Artist%7CLicenseShortName&format=json&formatversion=2"
        val data = document(if (latest) "$url&gsrsort=create_timestamp_desc" else url)
        if (data.has("error")) throw IOException("维基精选接口异常")
        val photos = data.optJSONObject("query")?.optJSONArray("pages")?.objects().orEmpty().mapNotNull { row ->
            val image = row.optJSONArray("imageinfo")?.optJSONObject(0) ?: return@mapNotNull null
            val mime = image.text("mime")
            val width = image.optInt("width")
            val height = image.optInt("height")
            if (mime !in listOf("image/jpeg", "image/png") || image.optLong("size") > 32_000_000 ||
                width.toLong() * height > 60_000_000 || image.text("thumburl").isBlank()) return@mapNotNull null
            val meta = image.optJSONObject("extmetadata") ?: return@mapNotNull null
            val license = meta.optJSONObject("LicenseShortName")?.text("value") ?: return@mapNotNull null
            val artist = meta.optJSONObject("Artist")?.text("value").orEmpty()
            val author = Html.fromHtml(artist, Html.FROM_HTML_MODE_COMPACT).toString().trim().ifEmpty { "Wikimedia Commons" }
            Photo("wiki-${row.getLong("pageid")}", width, height, image.text("thumburl"), image.text("url"),
                image.text("descriptionurl"), row.text("title").removePrefix("File:"), "$author · $license")
        }
        return Page(photos, data.has("continue"))
    }

    private suspend fun nasa(page: Int): Page {
        val data = document("https://images-api.nasa.gov/search?q=nebula&media_type=image&page=$page&page_size=80")
            .getJSONObject("collection")
        val photos = data.getJSONArray("items").objects().mapNotNull { row ->
            val info = row.optJSONArray("data")?.optJSONObject(0) ?: return@mapNotNull null
            // 同一记录有 TIFF 和多种 JPEG，尺寸必须来自实际选用的文件。
            val images = row.optJSONArray("links")?.objects().orEmpty().filter { asset ->
                val url = asset.text("href").lowercase()
                url.startsWith("https://") && url.substringAfterLast('.') in listOf("jpg", "jpeg", "png") &&
                    asset.optLong("width") * asset.optLong("height") in 1L..42_000_000L && asset.optLong("size") <= 30_000_000
            }
            val full = images.maxByOrNull { it.optInt("width") } ?: return@mapNotNull null
            if (maxOf(full.optInt("width"), full.optInt("height")) < 1500) return@mapNotNull null
            val thumb = images.firstOrNull { "~small." in it.text("href") } ?: images.first()
            val id = info.text("nasa_id")
            val author = info.text("secondary_creator").ifEmpty { "NASA / ${info.text("center")}" }
            Photo("nasa-$id", full.getInt("width"), full.getInt("height"), thumb.text("href"), full.text("href"),
                "https://images.nasa.gov/details/$id", info.text("title"), author)
        }
        return Page(photos, page * 80 < data.getJSONObject("metadata").optInt("total_hits"))
    }
}
