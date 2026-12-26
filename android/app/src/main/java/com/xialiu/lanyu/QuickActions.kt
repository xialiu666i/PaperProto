package com.xialiu.lanyu

import android.app.*
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.*
import android.content.pm.PackageManager
import android.os.Build
import android.service.quicksettings.TileService
import android.util.Log
import android.widget.RemoteViews
import androidx.core.app.NotificationCompat
import androidx.core.content.edit
import androidx.work.*
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

private const val NOTIFICATION = 610
private const val CHANNEL = "wallpaper.shortcuts"

private fun enqueue(context:Context, previous:Boolean=false) {
    val job=OneTimeWorkRequestBuilder<QuickWorker>().setInputData(workDataOf("previous" to previous)).build()
    WorkManager.getInstance(context).enqueueUniqueWork("lanyu-quick",ExistingWorkPolicy.KEEP,job)
}

class QuickWorker(context:Context, params: WorkerParameters): CoroutineWorker(context,params) {
    override suspend fun doWork():Result {
        val app=applicationContext as LanyuApp
        return try {
            val settings=app.library.settings()
            if(inputData.getBoolean("previous",false)){
                val vault=app.library.vault
                val photo=vault.photos("h:"+vault.device+":").getOrNull(1) ?: return Result.failure()
                app.images.apply(photo,settings.screen)
            } else if(!app.rotate(settings))return Result.failure()
            Result.success()
        } catch(e:Exception) {
            currentCoroutineContext().ensureActive()
            Log.w("Lanyu","快捷换图失败 ${e.javaClass.simpleName}")
            Result.failure()
        }
    }
}

class WallpaperTile:TileService(){
    override fun onClick() {
        super.onClick()
        if(isLocked) unlockAndRun {enqueue(this)} else enqueue(this)
    }
}

class ActionReceiver:BroadcastReceiver(){
    override fun onReceive(context:Context,intent:Intent){
        enqueue(context,intent.action=="previous")
    }
}

private fun command(context:Context,previous:Boolean):PendingIntent {
    val intent=Intent(context,ActionReceiver::class.java).setAction(if(previous)"previous" else "next")
    return PendingIntent.getBroadcast(context,if(previous)1 else 2,intent,PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
}
private fun open(context:Context)=PendingIntent.getActivity(context,0,Intent(context,MainActivity::class.java),
    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

class WallpaperWidget:AppWidgetProvider(){
    override fun onUpdate(context:Context, manager:AppWidgetManager, ids:IntArray) {
        val view=RemoteViews(context.packageName,R.layout.wallpaper_widget)
        view.setOnClickPendingIntent(R.id.previous,command(context,true))
        view.setOnClickPendingIntent(R.id.next,command(context,false))
        view.setOnClickPendingIntent(R.id.open,open(context))
        manager.updateAppWidget(ids,view)
    }
}

fun notifications(context:Context,enabled:Boolean) {
    val manager=context.getSystemService(NotificationManager::class.java)
    val allowed=Build.VERSION.SDK_INT<33 || context.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)==PackageManager.PERMISSION_GRANTED
    val show=enabled && allowed
    context.getSharedPreferences("lanyu",Context.MODE_PRIVATE).edit { putBoolean("notify",show) }
    if(!show) {manager.cancel(NOTIFICATION);return}
    manager.createNotificationChannel(NotificationChannel(CHANNEL,"快捷换图",NotificationManager.IMPORTANCE_LOW))
    val item=NotificationCompat.Builder(context,CHANNEL).setSmallIcon(R.drawable.brand_mask)
        .setContentTitle("岚屿").setContentText("桌面壁纸快捷操作").setContentIntent(open(context))
        .setOngoing(true).setOnlyAlertOnce(true)
        .addAction(0,"上一张",command(context,true)).addAction(0,"下一张",command(context,false)).build()
    manager.notify(NOTIFICATION,item)
}
