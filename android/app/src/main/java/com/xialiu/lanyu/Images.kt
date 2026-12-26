package com.xialiu.lanyu

import android.app.Application
import android.app.WallpaperManager
import android.content.ContentValues
import android.content.res.Resources
import android.graphics.BitmapFactory
import android.graphics.Rect
import android.provider.MediaStore
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.core.graphics.get
import androidx.core.graphics.scale
import coil.ImageLoader
import coil.ImageLoaderFactory
import coil.imageLoader
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.security.MessageDigest
import java.util.UUID
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import okhttp3.Request
import org.json.JSONObject

class LanyuApp : Application(), ImageLoaderFactory {
    val rotationLock = Mutex()
    val library by lazy {
        Library(getSharedPreferences("lanyu", MODE_PRIVATE)) { photo ->
            !photo.id.startsWith("local-") || images.file(photo).isFile
        }
    }
    val cloud by lazy { Cloud(this) }
    val gallery by lazy { Gallery(this) }
    val images by lazy { Images(this) }
    val wallpaperTheme by lazy { WallpaperTheme(this) }

    override fun newImageLoader() = ImageLoader.Builder(this)
        .okHttpClient(http)
        .crossfade(180)
        .respectCacheHeaders(false)
        .build()
}

data class CacheInfo(val photos: List<Photo> = emptyList(), val bytes: Long = 0L)

@OptIn(coil.annotation.ExperimentalCoilApi::class)
class Images(private val app: LanyuApp) {
    private val directory = File(app.cacheDir, "originals")
    private val lock = Mutex()

    // 用 URL 生成文件名，图库 ID 只用于去重，避免把远端文件名直接作为路径。
    fun file(photo: Photo):File {
        val id=photo.id
        if (id.matches(Regex("local-[0-9a-f]{64}"))) return File(app.filesDir,"imports/$id.jpg")
        return File(directory, UUID.nameUUIDFromBytes(photo.full.toByteArray()).toString())
    }

    suspend fun importPhoto(uri: android.net.Uri): Photo = withContext(Dispatchers.IO) {
        val dir=File(app.filesDir,"imports").apply { mkdirs() }
        val temp=File.createTempFile("import-", ".part",dir)
        try {
            val source = app.contentResolver.openInputStream(uri) ?: throw IOException("无法打开图片")
            var hash = source.use { copyImage(it, temp) }
            var info = bounds(temp)
            // HEIF 等平台专用编码先转为可跨端解码的 JPEG，再按实际保存的字节命名。
            if (info.outMimeType !in setOf("image/jpeg", "image/png", "image/webp")) {
                val bitmap = android.graphics.ImageDecoder.decodeBitmap(android.graphics.ImageDecoder.createSource(temp)) { decoder, image, _ ->
                    decoder.allocator = android.graphics.ImageDecoder.ALLOCATOR_SOFTWARE
                    val edge = maxOf(image.size.width, image.size.height)
                    if (edge > 4096) decoder.setTargetSize(
                        (image.size.width * 4096L / edge).toInt().coerceAtLeast(1),
                        (image.size.height * 4096L / edge).toInt().coerceAtLeast(1)
                    )
                }
                val digest = MessageDigest.getInstance("SHA-256")
                try {
                    java.security.DigestOutputStream(temp.outputStream(), digest).use {
                        check(bitmap.compress(android.graphics.Bitmap.CompressFormat.JPEG, 95, it))
                    }
                } finally { bitmap.recycle() }
                hash = digest.digest().joinToString("") { "%02x".format(it) }
                info = bounds(temp)
            }
            val id="local-"+hash
            val url="https://local.lanyu.invalid/$id"
            val photo=Photo(id,info.outWidth,info.outHeight,url,url,"","本地图片","")
            if(!file(photo).exists() && !temp.renameTo(file(photo))) throw IOException("导入失败")
            app.library.vault.favorite(photo,true)
            photo
        } finally {temp.delete()}
    }

    // 流式校验后才替换最终文件，取消或校验失败不会把半张图片交给图库。
    fun restore(photo: Photo, source: InputStream) {
        val dest = file(photo)
        dest.parentFile?.mkdirs()
        val temp = File.createTempFile("restore-", ".part", dest.parentFile)
        try {
            check("local-" + copyImage(source, temp) == photo.id) { "备份原图校验失败" }
            bounds(temp)
            if (!dest.isFile && !temp.renameTo(dest)) throw IOException("保存备份失败")
            Log.i("Lanyu", "原图校验并恢复完成")
        } finally { temp.delete() }
    }

    private fun metadata(file: File) = File(directory, file.name + ".json")

    private fun bounds(file: File): BitmapFactory.Options {
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.path, options)
        if (options.outWidth <= 0 || options.outHeight <= 0) throw IOException("图片格式无效")
        return options
    }

    private fun originals() = directory.listFiles().orEmpty()
        .filter { it.extension.isEmpty() }.sortedByDescending { it.lastModified() }

    suspend fun info() = withContext(Dispatchers.IO) {
        lock.withLock {
            val files = originals()
            val photos = files.mapNotNull { file ->
                try {
                    JSONObject(metadata(file).readText()).photo()
                } catch (e: Exception) {
                    Log.w("Lanyu", "缓存索引失效 ${e.message}")
                    null
                }
            }
            CacheInfo(photos, files.sumOf { it.length() } + (app.imageLoader.diskCache?.size ?: 0L))
        }
    }

    suspend fun clear() = withContext(Dispatchers.IO) {
        lock.withLock {
            app.imageLoader.memoryCache?.clear()
            app.imageLoader.diskCache?.clear()
            if (!directory.deleteRecursively()) throw IOException("清理缓存失败")
            Log.i("Lanyu", "已清除图片缓存")
        }
    }

    suspend fun original(photo: Photo): File = withContext(Dispatchers.IO) {
        // 详情、保存和轮换共享原图。串行提交文件和索引，取消时只删除临时文件。
        lock.withLock {
            val dest = file(photo)
            if(photo.id.startsWith("local-")) {
                if(!dest.isFile) throw IOException("本地原图不可用")
                return@withLock dest
            }
            if (dest.isFile && metadata(dest).isFile) {
                dest.setLastModified(System.currentTimeMillis())
                return@withLock dest
            }
            directory.mkdirs()
            val temp = File.createTempFile("download-", ".part", directory)
            try {
                Log.d("Lanyu", "下载原图 ${photo.source.label} ${photo.id}")
                request(Request.Builder().url(photo.full), 90) { body ->
                    temp.outputStream().use { output -> body.byteStream().copyTo(output) }
                }
                currentCoroutineContext().ensureActive()
                bounds(temp)
                metadata(dest).writeText(photo.json().toString())
                if (!temp.renameTo(dest)) throw IOException("缓存写入失败")
                // 原图缓存按最近访问保留约 384 MiB，收藏记录独立保存。
                var size = dest.length()
                for (old in originals()) {
                    if (old == dest) continue
                    size += old.length()
                    if (size > 384L * 1024 * 1024 && old.delete()) metadata(old).delete()
                }
                dest
            } finally {
                temp.delete()
                if (!dest.exists()) metadata(dest).delete()
            }
        }
    }

    suspend fun similar(photos: List<Photo>): Set<String> = withContext(Dispatchers.IO) {
        val seen = mutableListOf<Pair<String, Signature>>()
        val result = mutableSetOf<String>()
        for (photo in photos) {
            currentCoroutineContext().ensureActive()
            // 只解码已经下载的文件，缩略图快照在读取期间持有，避免被缓存清理中断。
            val sample = try {
                val path = file(photo)
                if (path.isFile) signature(path) else app.imageLoader.diskCache?.openSnapshot(photo.thumb)?.use {
                    signature(it.data.toFile())
                }
            } catch (e: IOException) { null } ?: continue
            for ((other, old) in seen) {
                if (sample.matches(old)) {
                    result.add(photo.id)
                    result.add(other)
                }
            }
            seen.add(photo.id to sample)
        }
        Log.i("Lanyu", "检查本机收藏 ${seen.size} 张，疑似相似 ${result.size} 张")
        result
    }

    private data class Signature(val edges: Long, val color: IntArray) {
        fun matches(other: Signature) = (edges xor other.edges).countOneBits() <= 5 &&
            color.indices.all { kotlin.math.abs(color[it] - other.color[it]) <= 72 * 24 }
    }

    private fun signature(file: File): Signature? {
        val info = bounds(file)
        info.inJustDecodeBounds = false
        info.inSampleSize = Integer.highestOneBit((maxOf(info.outWidth, info.outHeight) / 128).coerceAtLeast(1))
        val image = BitmapFactory.decodeFile(file.path, info) ?: return null
        val sample = image.scale(9, 8, true)
        val color = IntArray(3)
        var edges = 0L
        try {
            for (y in 0 until 8) {
                var previous = 0
                for (x in 0 until 9) {
                    val pixel = sample[x, y]
                    val r = android.graphics.Color.red(pixel)
                    val g = android.graphics.Color.green(pixel)
                    val b = android.graphics.Color.blue(pixel)
                    color[0] += r
                    color[1] += g
                    color[2] += b
                    val light = 3 * r + 6 * g + b
                    if (x > 0) edges = (edges shl 1) or (if (light > previous) 1L else 0L)
                    previous = light
                }
            }
        } finally {
            sample.recycle()
            if (image !== sample) image.recycle()
        }
        return Signature(edges, color)
    }

    suspend fun save(photo: Photo) = withContext(Dispatchers.IO) {
        val file = original(photo)
        val mime = bounds(file).outMimeType ?: throw IOException("无法识别原图")
        val extension = MimeTypeMap.getSingleton().getExtensionFromMimeType(mime) ?: "jpg"
        val resolver = app.contentResolver
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, "Lanyu-${System.currentTimeMillis()}.$extension")
            put(MediaStore.Images.Media.MIME_TYPE, mime)
            put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/岚屿")
            put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        // 原文件流式写入，提交前对相册隐藏，失败时回收未完成的记录。
        val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
            ?: throw IOException("无法创建图片")
        try {
            file.inputStream().use { input ->
                val output = resolver.openOutputStream(uri) ?: throw IOException("无法写入相册")
                output.use { input.copyTo(it) }
            }
            currentCoroutineContext().ensureActive()
            values.clear()
            values.put(MediaStore.Images.Media.IS_PENDING, 0)
            if (resolver.update(uri, values, null, null) != 1) throw IOException("相册提交失败")
            Log.i("Lanyu", "原图已保存 ${photo.id}")
        } catch (e: Exception) {
            resolver.delete(uri, null, null)
            throw e
        }
    }

    suspend fun apply(photo: Photo, screen: Screen) = withContext(Dispatchers.IO) {
        val manager = WallpaperManager.getInstance(app)
        if (!manager.isWallpaperSupported || !manager.isSetWallpaperAllowed) {
            throw SecurityException("系统限制了壁纸设置")
        }
        val file = original(photo)
        val image = bounds(file)
        val display = Resources.getSystem().displayMetrics
        val crop = cropRect(image.outWidth, image.outHeight, display.widthPixels, display.heightPixels, app.library.focus(photo.id))
        val flags = when (screen) {
            Screen.Home -> WallpaperManager.FLAG_SYSTEM
            Screen.Lock -> WallpaperManager.FLAG_LOCK
            Screen.Both -> WallpaperManager.FLAG_SYSTEM or WallpaperManager.FLAG_LOCK
        }
        // 与沉浸预览相同的居中裁切。系统直接读取原始字节，无需在应用里分配整张大图。
        lock.withLock {
            currentCoroutineContext().ensureActive()
            val id = file.inputStream().use { manager.setStream(it, crop, false, flags) }
            if (id == 0) throw IOException("系统未能应用壁纸")
            app.library.remember(photo, screen)
            Log.i("Lanyu", "壁纸已设置 ${screen.label} ${photo.id} id=$id")
        }
        app.wallpaperTheme.refresh(screen)
    }
}

internal fun copyImage(input: InputStream, temp: File): String {
    val digest = MessageDigest.getInstance("SHA-256")
    temp.outputStream().use { output ->
        val buffer = ByteArray(65536)
        var total = 0
        while (true) {
            val count = input.read(buffer)
            if (count == -1) break
            total += count
            require(total <= 64 * 1024 * 1024) { "图片超过 64 MiB" }
            digest.update(buffer, 0, count)
            output.write(buffer, 0, count)
        }
    }
    return digest.digest().joinToString("") { "%02x".format(it) }
}

private fun cropRect(width: Int, height: Int, screenWidth: Int, screenHeight: Int, focus: Float): Rect {
    val ratio = screenWidth.toDouble() / screenHeight
    val w = (height * ratio).roundToInt().coerceIn(1, width)
    val h = (width / ratio).roundToInt().coerceIn(1, height)
    val left = ((width - w)*focus).roundToInt()
    val top = ((height - h)*focus).roundToInt()
    return Rect(left, top, left + w, top + h)
}
