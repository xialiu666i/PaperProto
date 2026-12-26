package com.xialiu.lanyu

import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.OpenInNew
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import coil.request.ImageRequest
import coil.size.Precision
import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive

private enum class Preview(val label: String) { Original("原图"), Lock("锁屏"), Home("桌面") }
private val Glass = Color.Black.copy(alpha = .53f)

@Composable
fun Detail(model: LanyuModel, photo: Photo, onBack: () -> Unit) {
    val context = LocalContext.current
    var preview by rememberSaveable(photo.id) { mutableStateOf(Preview.Original) }
    var controls by rememberSaveable(photo.id) { mutableStateOf(true) }
    var targets by remember { mutableStateOf(false) }
    var original by remember(photo) { mutableStateOf<File?>(null) }
    var decoded by remember(photo) { mutableStateOf(false) }
    var failed by remember(photo) { mutableStateOf(false) }
    var attempt by remember(photo) { mutableIntStateOf(0) }
    val favorite = model.favorites.any { it.id == photo.id }
    var focus by remember(photo.id) { mutableFloatStateOf(model.focus(photo)) }
    val display=android.content.res.Resources.getSystem().displayMetrics
    val fit=(photo.retention(display.widthPixels,display.heightPixels)*100).toInt()
    val immersive = preview != Preview.Original
    val compact = with(LocalDensity.current) { LocalWindowInfo.current.containerSize.height.toDp() < 500.dp }

    LaunchedEffect(photo, attempt) {
        try {
            failed = false
            original = model.images.original(photo)
        } catch (e: Exception) {
            currentCoroutineContext().ensureActive()
            android.util.Log.w("Lanyu", "原图加载失败 ${photo.id}", e)
            failed = true
        }
    }

    Box(Modifier.fillMaxSize().background(Color.Black)) {
        if (!immersive) {
            // 只需在原图两侧延续主色。放大低分辨率色块，避免弹层动画逐帧模糊整张屏幕。
            val backdrop = remember(photo, context) {
                ImageRequest.Builder(context).data(photo.thumb).size(12, 12)
                    .precision(Precision.EXACT).crossfade(false).build()
            }
            AsyncImage(backdrop, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, alpha = .32f)
        }
        val frame = if (immersive || !controls || compact) Modifier.fillMaxSize()
        else Modifier.fillMaxSize().safeDrawingPadding().padding(top = 58.dp, bottom = 203.dp)
        Box(frame, contentAlignment = Alignment.Center) {
            val scale = if (immersive) ContentScale.Crop else ContentScale.Fit
            // 摄影接口的缩略图会被裁成横图，用原图比例约束占位，避免原图就绪后边缘露出缩略图。
            val frameSize = if (immersive) Modifier.fillMaxSize() else Modifier.aspectRatio(photo.ratio)
            Box(frameSize) {
                if (!decoded) AsyncImage(photo.thumb, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                original?.let { file ->
                    AsyncImage(file, photo.title, Modifier.fillMaxSize(), contentScale = scale,
                        alignment=androidx.compose.ui.BiasAlignment(focus*2-1,focus*2-1),
                        onSuccess = { decoded = true }, onError = { failed = true })
                }
            }
        }
        if (immersive) AndroidPreview(preview)
        Box(Modifier.fillMaxSize().clickable(interactionSource = null, indication = null,
            onClickLabel = if (controls) "隐藏操作栏" else "显示操作栏") { controls = !controls })
        if (controls) {
            if (!immersive) {
                Box(Modifier.fillMaxSize().background(Brush.verticalGradient(
                    0f to Glass, .18f to Color.Transparent, .57f to Color.Transparent, 1f to Color(0xF2000000))))
            }
            Row(Modifier.fillMaxWidth().safeDrawingPadding().padding(horizontal = 14.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                GlassButton(Icons.AutoMirrored.Rounded.ArrowBack, "返回", onClick = onBack)
                Spacer(Modifier.weight(1f))
                if (original == null && !failed) {
                    CircularProgressIndicator(Modifier.padding(10.dp).size(18.dp), color = Color.White, strokeWidth = 2.dp)
                }
                if (!immersive) {
                    PhotoOptions(model,photo)
                    GlassButton(Icons.Rounded.Share, "分享") {
                        val intent = Intent(Intent.ACTION_SEND).setType("text/plain")
                            .putExtra(Intent.EXTRA_TEXT, photo.link.ifEmpty { photo.full })
                        context.startActivity(Intent.createChooser(intent, "分享壁纸"))
                    }
                    GlassButton(if (favorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                        if (favorite) "取消收藏" else "收藏壁纸", if (favorite) Coral else Color.White) {
                        model.toggle(photo)
                    }
                }
            }
            if (failed) {
                TextButton({ attempt++ }, Modifier.align(Alignment.Center).background(Glass, CircleShape)) {
                    Text("原图加载失败，点击重试", color = Color.White)
                }
            }
            Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().safeDrawingPadding()
                .padding(horizontal = 20.dp, vertical = if (compact) 6.dp else 18.dp),
                horizontalAlignment = Alignment.CenterHorizontally) {
                if(immersive) {
                    Column(Modifier.background(Glass,androidx.compose.foundation.shape.RoundedCornerShape(16.dp)).padding(horizontal=14.dp)) {
                        Text("裁剪位置 · 保留 $fit%",color=Color.White,modifier=Modifier.padding(top=10.dp))
                        Slider(focus,{focus=it},onValueChangeFinished={model.setFocus(photo,focus)})
                    }
                    Spacer(Modifier.height(8.dp))
                }
                Row(Modifier.clip(CircleShape).background(Glass).padding(4.dp)) {
                    for (mode in Preview.entries) {
                        val active = preview == mode
                        Text(mode.label, Modifier.clip(CircleShape).semantics { selected = active }
                            .background(if (active) Color.White else Color.Transparent)
                            .clickable { preview = mode }.padding(horizontal = 20.dp, vertical = 9.dp),
                            color = if (active) Color.Black else Color.White,
                            fontSize = 14.sp, fontWeight = FontWeight.Bold)
                    }
                }
                if (!immersive) {
                    if (!compact) {
                        Row(Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 18.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(photo.title.ifEmpty { photo.author }.ifEmpty { photo.source.label },
                                    color = Color.White, fontSize = 19.sp, fontWeight = FontWeight.Bold,
                                    maxLines = 1, overflow = TextOverflow.Ellipsis)
                                if (photo.title.isNotEmpty() && photo.author.isNotEmpty() &&
                                    !photo.title.contains(photo.author, ignoreCase = true)) {
                                    Text(photo.author, color = Color.White.copy(alpha = .85f), fontSize = 13.sp,
                                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                                }
                                Row(Modifier.padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Text("${photo.source.label}   ·   ${photo.resolution} · $fit%",
                                        color = Color.White.copy(alpha = .83f), fontSize = 14.sp)
                                    photo.tier?.let {
                                        Text("   $it", color = if (it == "5K") Lime else Color.White,
                                            fontSize = 13.sp, fontWeight = FontWeight.Black)
                                    }
                                }
                            }
                            if (photo.link.isNotEmpty()) {
                                GlassButton(Icons.AutoMirrored.Rounded.OpenInNew, "打开来源") { context.openLink(photo.link) }
                            }
                        }
                    } else Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Button({ model.save(photo) }, Modifier.height(46.dp).weight(1f),
                            colors = ButtonDefaults.buttonColors(containerColor = Color.White.copy(alpha = .19f),
                                contentColor = Color.White), contentPadding = PaddingValues(0.dp)) {
                            if (model.busy == "保存原图") {
                                CircularProgressIndicator(Modifier.size(19.dp), color = Color.White, strokeWidth = 2.dp)
                            } else Icon(Icons.Rounded.Download, null, Modifier.size(19.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("保存原图", fontWeight = FontWeight.Bold)
                        }
                        AccentButton("设为壁纸", Icons.Rounded.Wallpaper, Modifier.weight(1.28f),
                            loading = model.busy == "设置壁纸") { if (model.busy == null) targets = true }
                    }
                }
            }
        }
    }

    if (targets) TargetSheet(onDismiss = { targets = false }) {
        targets = false
        model.apply(photo, it)
    }
}

@Composable
internal fun GlassButton(icon: ImageVector, label: String, tint: Color = Color.White, onClick: () -> Unit) {
    IconButton(onClick, Modifier.size(46.dp).background(Glass, CircleShape)) {
        Icon(icon, label, Modifier.size(22.dp), tint = tint)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TargetSheet(onDismiss: () -> Unit, onSelect: (Screen) -> Unit) {
    ModalBottomSheet(onDismissRequest = onDismiss, containerColor = MaterialTheme.colorScheme.surface) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 20.dp)) {
            Text("设为壁纸", Modifier.padding(horizontal = 22.dp, vertical = 8.dp),
                fontWeight = FontWeight.Bold, fontSize = 22.sp)
            for (target in Screen.entries) {
                val icon = when (target) {
                    Screen.Home -> Icons.Rounded.Home
                    Screen.Lock -> Icons.Rounded.Lock
                    Screen.Both -> Icons.Rounded.Layers
                }
                Row(Modifier.fillMaxWidth().clickable { onSelect(target) }.padding(horizontal = 24.dp, vertical = 18.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Icon(icon, null, tint = MaterialTheme.colorScheme.primary)
                    Text(target.label, fontWeight = FontWeight.Medium)
                }
            }
        }
    }
}

@Composable
private fun AndroidPreview(preview: Preview) {
    var now by remember { mutableStateOf(LocalDateTime.now()) }
    LaunchedEffect(Unit) {
        while (true) {
            now = LocalDateTime.now()
            delay((60 - now.second) * 1000L)
        }
    }
    val date = now.format(DateTimeFormatter.ofPattern("M月d日  EEEE", Locale.CHINA))
    val clock = now.format(DateTimeFormatter.ofPattern("HH:mm"))
    val shadow = Shadow(color = Color.Black.copy(alpha = .4f), blurRadius = 14f)
    Box(Modifier.fillMaxSize().background(Brush.verticalGradient(
        listOf(Color.Black.copy(alpha = .22f), Color.Transparent, Color.Black.copy(alpha = .2f))))
        .safeDrawingPadding().padding(horizontal = 24.dp, vertical = 20.dp)) {
        if (preview == Preview.Lock) {
            Column(Modifier.align(Alignment.TopCenter).padding(top = 40.dp),
                horizontalAlignment = Alignment.CenterHorizontally) {
                Icon(Icons.Rounded.Lock, null, Modifier.size(21.dp), tint = Color.White)
                Spacer(Modifier.height(24.dp))
                Text(date, color = Color.White, style = TextStyle(fontSize = 18.sp, shadow = shadow))
                Text(clock, color = Color.White, style = TextStyle(fontSize = 91.sp, letterSpacing = (-4).sp,
                    fontWeight = FontWeight.Medium, shadow = shadow))
            }
            Row(Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(bottom = 66.dp),
                horizontalArrangement = Arrangement.SpaceBetween) {
                for (icon in listOf(Icons.Rounded.FlashlightOn, Icons.Rounded.PhotoCamera)) {
                    Box(Modifier.size(50.dp).background(Glass, CircleShape), contentAlignment = Alignment.Center) {
                        Icon(icon, null, tint = Color.White)
                    }
                }
            }
        } else {
            Column(Modifier.padding(top = 68.dp)) {
                Text(clock, color = Color.White, style = TextStyle(fontSize = 54.sp, shadow = shadow))
                Text(date, color = Color.White, style = TextStyle(fontSize = 17.sp, shadow = shadow))
            }
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 70.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    AppIcon(Icons.Rounded.Phone, Color(0xFF2771EA))
                    AppIcon(Icons.Rounded.ChatBubble, Color(0xFF25A776))
                    AppIcon(Icons.Rounded.Photo, Color(0xFFFF9040))
                    AppIcon(Icons.Rounded.Settings, Color(0xFF65748C))
                    AppIcon(Icons.Rounded.PhotoCamera, Color(0xFF242933))
                }
                Row(Modifier.padding(top = 20.dp).fillMaxWidth().height(52.dp)
                    .background(Color.White.copy(alpha = .88f), CircleShape).padding(horizontal = 20.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Rounded.Search, null, tint = Color.DarkGray)
                    Spacer(Modifier.weight(1f))
                    Icon(Icons.Rounded.Mic, null, tint = Color.DarkGray)
                }
            }
        }
    }
}

@Composable
private fun AppIcon(icon: ImageVector, color: Color) {
    Box(Modifier.size(49.dp).shadow(4.dp, CircleShape).background(color, CircleShape),
        contentAlignment = Alignment.Center) {
        Icon(icon, null, Modifier.size(26.dp), tint = Color.White)
    }
}
