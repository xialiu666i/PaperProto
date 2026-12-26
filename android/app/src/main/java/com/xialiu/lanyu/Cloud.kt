package com.xialiu.lanyu

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.util.Log
import androidx.core.content.edit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import okhttp3.Credentials
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.RequestBody.Companion.asRequestBody
import org.json.JSONObject
import java.io.IOException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

class Cloud(private val app: LanyuApp) {
    private val prefs = app.getSharedPreferences("cloud", Context.MODE_PRIVATE)
    private val lock = Mutex()
    private val vault get() = app.library.vault
    val address get() = prefs.getString("address","").orEmpty()
    val user get() = prefs.getString("user","").orEmpty()
    val name get() = prefs.getString("name", android.os.Build.MODEL).orEmpty()
    val automatic get() = prefs.getBoolean("auto",false)
    val backup get()=prefs.getBoolean("images",false)
    val receive get()=prefs.getBoolean("receive",false)
    val last get() = prefs.getLong("last",0L)
    private fun key(): SecretKey {
        val store=KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val alias="lanyu.sync"
        (store.getKey(alias,null) as? SecretKey)?.let { return it }
        val gen=KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES,"AndroidKeyStore")
        gen.init(KeyGenParameterSpec.Builder(alias,KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build())
        return gen.generateKey()
    }

    fun configure(url:String, account:String, password:String, label:String, auto:Boolean, images:Boolean,remote:Boolean) {
        val base=url.trim().trimEnd('/')
        val uri=java.net.URI(base)
        require(uri.scheme=="https" && uri.host!=null && uri.userInfo==null && uri.rawQuery==null && uri.rawFragment==null) { "请填写 HTTPS 目录地址" }
        require(account.isNotBlank() && !account.contains(':')) { "请填写账号" }
        require(password.isNotEmpty() || (base==address && account==user && prefs.contains("secret"))) { "请填写应用密码" }
        val sealed=if(password.isEmpty()) null else {
            val cipher=Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE,key())
            Base64.encodeToString(cipher.iv+cipher.doFinal(password.toByteArray()),Base64.NO_WRAP)
        }
        prefs.edit {
            putString("address",base)
            putString("user",account)
            putString("name",label.ifBlank { android.os.Build.MODEL })
            putBoolean("auto",auto)
            putBoolean("images",images)
            putBoolean("receive",remote)
            if(sealed!=null) putString("secret",sealed)
        }
    }

    fun disconnect() = prefs.edit { clear() }

    suspend fun sync() = withContext(Dispatchers.IO) {
        lock.withLock {
            val base=address
            val account=user
            val raw=Base64.decode(prefs.getString("secret",""),Base64.NO_WRAP)
            val cipher=Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE,key(),GCMParameterSpec(128,raw,0,12))
            val auth=Credentials.basic(account,String(cipher.doFinal(raw,12,raw.size-12)),Charsets.UTF_8)
            val client=http.newBuilder().followRedirects(false).build()
            val req=Request.Builder().url("$base/lanyu-v1.json").header("Authorization",auth).build()
            vault.mark("cap:" + vault.device, receive, text = "android")
            repeat(3) {
                var remote=JSONObject()
                val tag=client.newCall(req).execute().use { res ->
                    when(res.code) {
                        404 -> null
                        200 -> {
                            val etag=res.header("ETag") ?: throw IOException("服务端未提供 ETag")
                            val body=res.body ?: throw IOException("空响应")
                            if(body.source().request(16L*1024*1024+1)) throw IOException("同步库过大")
                            check(address==base && account==user)
                            val doc=JSONObject(body.string())
                            remote=doc.getJSONObject("records")
                            vault.merge(doc)
                            etag
                        }
                        else -> throw IOException("读取失败 HTTP ${res.code}")
                    }
                }
                val rows=vault.snapshot().getJSONObject("records")
                val done=mutableSetOf<String>()
                val known=remote.keys().asSequence().mapNotNull {remote.getJSONObject(it).optJSONObject("photo")?.text("id")}.toSet()
                for(k in rows.keys().asSequence().toList()) {
                    val photo=rows.getJSONObject(k).optJSONObject("photo")?.photo() ?: continue
                    if(!photo.id.matches(Regex("local-[0-9a-f]{64}")))continue
                    if(!backup) continue
                    if(!done.add(photo.id))continue
                    val file=app.images.file(photo)
                    val hash=photo.id.removePrefix("local-")
                    val resource=req.newBuilder().url("$base/image-$hash.jpg")
                    if(file.isFile && photo.id !in known) {
                        val putImage=resource.header("If-None-Match","*").put(file.asRequestBody()).build()
                        client.newCall(putImage).execute().use {check(it.isSuccessful || it.code==412){"原图备份失败"}}
                    } else if(!file.isFile && photo.id in known) {
                        client.newCall(resource.get().build()).execute().use {
                            val body=it.body ?: throw IOException("找不到备份文件")
                            check(it.isSuccessful && body.contentLength() <= 64L * 1024 * 1024) { "无法下载原图" }
                            body.byteStream().use { input -> app.images.restore(photo, input) }
                        }
                    }
                }
                check(address==base && user==account)
                // 先在本机持久化已执行的指令，再上传确认。412 重读时由更新的确认记录阻止重放。
                if (receive) receiveCommands()
                val current = vault.history(app.library.settings().screen).firstOrNull()
                vault.mark("d:" + vault.device, true, current?.takeIf { backup || !it.id.startsWith("local-") }, name)
                val doc = vault.snapshot()
                if (!backup) {
                    val output = doc.getJSONObject("records")
                    for (key in output.keys().asSequence().toList()) {
                        val id = output.getJSONObject(key).optJSONObject("photo")?.text("id")
                        if (id?.startsWith("local-") == true) output.put(key, remote.opt(key))
                    }
                }
                check(address == base && user == account)
                val put=req.newBuilder().header(if(tag==null) "If-None-Match" else "If-Match",tag?:"*")
                    .put(doc.toString().toRequestBody("application/json".toMediaType())).build()
                client.newCall(put).execute().use { res ->
                    if(res.isSuccessful) {
                        prefs.edit { putLong("last",System.currentTimeMillis()) }
                        return@withLock
                    }
                    if(res.code!=412) throw IOException("写入失败 HTTP ${res.code}")
                    android.util.Log.i("Lanyu","云端版本已变化，重新合并")
                }
            }
            throw IOException("多台设备正在修改，请稍后再试")
        }
    }

    private suspend fun receiveCommands() {
        for((key,row) in vault.entries("c:"+vault.device+":").asReversed().take(8)) {
            if(System.currentTimeMillis()-row.getLong("at")<86_400_000) {
                val settings=app.library.settings()
                when(row.text("text")) {
                    "next" -> if(!app.rotate(settings))continue
                    "previous" -> app.images.apply(vault.history(settings.screen).getOrNull(1)?:continue,settings.screen)
                    "set" -> {
                        val photo=row.optJSONObject("photo")?.photo()?:continue
                        if (!vault.available(photo)) continue
                        if(!vault.active("b:"+photo.id))app.images.apply(photo,settings.screen)
                    }
                    else->continue
                }
            }
            vault.mark(key,false,text="done")
            Log.i("Lanyu", "已确认设备换图指令")
        }
    }
}
