package com.xialiu.lanyu

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.service.wallpaper.WallpaperService
import android.view.SurfaceHolder
import kotlinx.coroutines.*
import kotlin.math.sin

// 本地动态壁纸只在桌面可见时移动。每次切图从导入目录解码一张采样图。
class LiveBackdrop: WallpaperService() {
    override fun onCreateEngine(): Engine = LocalEngine()
    private inner class LocalEngine:Engine() {
        private val handler=Handler(Looper.getMainLooper())
        private val scope=CoroutineScope(SupervisorJob()+Dispatchers.Main)
        private val paint=Paint(Paint.FILTER_BITMAP_FLAG)
        private var job:Job?=null
        private var frame:Bitmap?=null
        private var position=0
        private var tick=0
        private val redraw=Runnable {drawFrame()}

        override fun onVisibilityChanged(visible:Boolean) {
            handler.removeCallbacks(redraw)
            if(visible) {
                if(frame==null) loadNext()
                drawFrame()
            } else release()
        }
        private fun release() {
            handler.removeCallbacks(redraw)
            job?.cancel()
            job=null
            frame=null
        }

        private fun loadNext() {
            if(job?.isActive==true)return
            job=scope.launch {
                val app=application as LanyuApp
                val index=position++
                val next=withContext(Dispatchers.IO) {
                    val list=app.library.vault.poolLocal(app)
                    if(list.isEmpty())return@withContext null
                    val file=app.images.file(list[index%list.size])
                    val options=BitmapFactory.Options().apply {inJustDecodeBounds=true}
                    BitmapFactory.decodeFile(file.path,options)
                    options.inJustDecodeBounds=false
                    while(maxOf(options.outWidth,options.outHeight)/options.inSampleSize.coerceAtLeast(1)>2560) {
                        options.inSampleSize=options.inSampleSize.coerceAtLeast(1)*2
                    }
                    BitmapFactory.decodeFile(file.path,options)
                }
                if(isVisible && next!=null)frame=next
            }
        }
        override fun onSurfaceDestroyed(holder:SurfaceHolder) {
            release()
            super.onSurfaceDestroyed(holder)
        }
        override fun onDestroy(){
            release()
            scope.cancel()
            super.onDestroy()
        }
        private fun drawFrame() {
            handler.removeCallbacks(redraw)
            if(!isVisible || !surfaceHolder.surface.isValid)return
            val canvas=surfaceHolder.lockCanvas() ?: return
            try {
                val bitmap=frame
                canvas.drawColor(Color.rgb(21,26,33))
                if(bitmap!=null) {
                    val scale=maxOf(canvas.width.toFloat()/bitmap.width,canvas.height.toFloat()/bitmap.height)*1.07f
                    val w=bitmap.width*scale
                    val h=bitmap.height*scale
                    val phase=tick*2*Math.PI/900
                    val left=(canvas.width-w)*(.5f+.42f*sin(phase).toFloat())
                    val top=(canvas.height-h)*(.5f+.40f*sin(phase*.5).toFloat())
                    canvas.drawBitmap(bitmap,null,RectF(left,top,left+w,top+h),paint)
                }else{
                    val text=Paint(Paint.ANTI_ALIAS_FLAG).apply {
                        color=Color.WHITE
                        textSize=android.util.TypedValue.applyDimension(android.util.TypedValue.COMPLEX_UNIT_SP,16f,resources.displayMetrics)
                        textAlign=Paint.Align.CENTER
                    }
                    canvas.drawText("在岚屿壁纸库导入图片",canvas.width/2f,canvas.height/2f,text)
                }
            } finally { surfaceHolder.unlockCanvasAndPost(canvas) }
            tick=(tick+1)%900
            if(tick==0 || frame==null && tick%8==0)loadNext()
            handler.postDelayed(redraw,if(frame==null)500 else 66)
        }
    }
}

private fun Vault.poolLocal(app:LanyuApp)=photos("f:").filter {
    it.id.startsWith("local-") && !active("b:"+it.id) && app.images.file(it).isFile
}
