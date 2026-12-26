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
    private var batching=false
    private fun persist() {
        if(!batching) prefs.edit { putString("records", data.toString()) }
    }
    // 一次批量操作只序列化一次，避免处理大量收藏时反复重写整个库。
    @Synchronized fun batch(block:()->Unit) {
        val nested=batching
        batching=true
        try {block()} finally { batching=nested;persist() }
    }
    fun cover(group:String):Photo? {
        val id=entries("cover:$group").firstOrNull {it.first=="cover:$group"}?.second?.text("text")
        val members=members(group)
        return members.firstOrNull {it.id==id} ?: members.firstOrNull()
    }
    fun rename(group:String,to:String?)=batch {
        val items=photos("m:$group:")
        val cover=cover(group)
        if(to!=null){
            mark("g:$to",true)
            mark("r:$to",active("r:$group"))
            if(cover!=null)mark("cover:$to",true,text=cover.id)
        }
        for(photo in items){
            if(to!=null)mark("m:$to:"+photo.id,true,photo)
            mark("m:$group:"+photo.id,false,photo)
        }
        mark("g:$group",false)
        mark("r:$group",false)
        mark("cover:$group",false)
    }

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

    @Synchronized fun snapshot(): JSONObject =
        JSONObject().put("version",1).put("records",JSONObject(data.toString()))

    @Synchronized fun merge(doc: JSONObject) {
        require(doc.getInt("version")==1)
        val incoming=doc.getJSONObject("records")
        // 校验整份文档后才提交本地修改。并列时间戳按设备 ID 确定唯一顺序。
        val updates = incoming.keys().asSequence().filter { key ->
            val row=incoming.getJSONObject(key)
            val at=row.getLong("at")
            val by=row.getString("by")
            require(at in 0..System.currentTimeMillis()+86_400_000 && row.get("on") is Boolean)
            require(row.get("text") is String)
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
