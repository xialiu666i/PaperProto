package com.xialiu.lanyu

import android.content.SharedPreferences
import android.util.Log
import androidx.core.content.edit
import org.json.JSONObject
import java.util.UUID

// 各端共用独立条目。取消收藏也留下时间标记，离线设备上线时不会把它重新加回来。
class Vault(private val prefs: SharedPreferences) {
    val device = prefs.getString("device", null) ?: UUID.randomUUID().toString().also { id ->
        prefs.edit { putString("device", id) }
    }
    private val data = JSONObject(prefs.getString("records", "{}")!!)
    private var clock = data.keys().asSequence().maxOfOrNull { data.getJSONObject(it).getLong("at") } ?: 0L

    @Synchronized fun migrate(old: List<Photo>) {
        if (prefs.contains("records")) return
        old.reversed().forEachIndexed { i, photo ->
            data.put("f:"+photo.id, record(i+1L,true,photo,""))
        }
        persist()
    }
    private fun record(at: Long, on: Boolean, photo: Photo?, text: String) = JSONObject()
        .put("at",at).put("by",device).put("on",on).put("photo",photo?.json()).put("text",text)
    private fun persist() = prefs.edit { putString("records", data.toString()) }

    @Synchronized fun mark(key: String, on: Boolean, photo: Photo? = null, text: String = "") {
        clock = maxOf(System.currentTimeMillis(), clock+1)
        data.put(key, record(clock,on,photo,text))
        persist()
    }

    @Synchronized fun active(key: String) = data.optJSONObject(key)?.optBoolean("on") == true

    @Synchronized fun entries(prefix: String, on: Boolean = true): List<Pair<String,JSONObject>> =
        data.keys().asSequence().filter { it.startsWith(prefix) && active(it)==on }
            .map { it to data.getJSONObject(it) }.sortedByDescending { it.second.getLong("at") }.toList()

    fun photos(prefix: String, on: Boolean = true) = entries(prefix,on)
        .mapNotNull { it.second.optJSONObject("photo")?.photo() }.distinctBy { it.id }

    val groups get() = entries("g:").map { it.first.removePrefix("g:") }
    fun members(name: String) = photos("m:$name:").filter { active("f:"+it.id) }

    @Synchronized fun favorite(photo: Photo, on: Boolean) = mark("f:"+photo.id,on,photo)

    @Synchronized fun remember(photo: Photo) {
        val at = maxOf(System.currentTimeMillis(),clock+1)
        mark("h:$device:$at",true,photo)
        entries("h:").drop(300).forEach { data.remove(it.first) }
        persist()
    }

    @Synchronized fun snapshot(images: Boolean = true): JSONObject {
        val copy = JSONObject(data.toString())
        if (!images) {
            data.keys().forEach { key ->
                if (data.getJSONObject(key).optJSONObject("photo")?.text("id")?.startsWith("local-")==true) copy.remove(key)
            }
        }
        return JSONObject().put("version",1).put("records",copy)
    }

    @Synchronized fun merge(doc: JSONObject) {
        require(doc.getInt("version")==1)
        val incoming=doc.getJSONObject("records")
        // 校验整份文档后才提交本地修改。并列时间戳按设备 ID 确定唯一顺序。
        val updates = incoming.keys().asSequence().filter { key ->
            val row=incoming.getJSONObject(key)
            val at=row.getLong("at")
            val by=row.getString("by")
            require(at in 0..System.currentTimeMillis()+86_400_000 && row.get("on") is Boolean)
            val old=data.optJSONObject(key)
            old==null || at>old.getLong("at") || (at==old.getLong("at") && by>old.getString("by"))
        }.toList()
        updates.forEach { key ->
            val row=incoming.getJSONObject(key)
            clock=maxOf(clock,row.getLong("at"))
            data.put(key,row)
        }
        entries("h:").drop(300).forEach { data.remove(it.first) }
        persist()
        Log.i("Lanyu","合并壁纸库 更新=${updates.size}")
    }
}
