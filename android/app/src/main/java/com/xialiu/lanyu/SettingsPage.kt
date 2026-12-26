package com.xialiu.lanyu

import android.text.format.Formatter
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.OpenInNew
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

@Composable
fun SettingsPage(model: LanyuModel, scroll: ScrollState, openCache: () -> Unit) {
    val context = LocalContext.current
    var notify by remember {mutableStateOf(context.getSharedPreferences("lanyu",0).getBoolean("notify",false))}
    val permission=androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()){
        notify=it
        notifications(context,it)
    }
    val settings = model.settings
    var sources by remember { mutableStateOf(false) }
    var clear by remember { mutableStateOf<String?>(null) }
    val cacheSize = Formatter.formatShortFileSize(context, model.cache.bytes)
    val version = model.update
    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = 16.dp)
        .navigationBarsPadding().padding(top = 18.dp, bottom = 98.dp)) {
        Text("设置", fontSize = 28.sp, fontWeight = FontWeight.Bold)
        Section("外观") {
            Row(Modifier.fillMaxWidth().padding(6.dp)) {
                Appearance.entries.forEach { appearance ->
                    val active = settings.appearance == appearance
                    Box(Modifier.weight(1f).height(42.dp).clip(RoundedCornerShape(13.dp))
                        .background(if (active) MaterialTheme.colorScheme.primaryContainer else Color.Transparent)
                        .semantics { selected = active }.clickable { model.change(settings.copy(appearance = appearance)) },
                        contentAlignment = Alignment.Center) {
                        Text(appearance.label, fontSize = 14.sp, fontWeight = FontWeight.Bold,
                            color = if (active) Color.Black else MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
            Toggle("主题色跟随壁纸", Icons.Rounded.Palette, settings.followWallpaper) {
                model.change(settings.copy(followWallpaper = it))
            }
        }
        Section("壁纸库") {
            CloudSettings(model)
            Option("本地动态壁纸",Icons.Rounded.Wallpaper,"从导入图片轮播",{
                val intent=android.content.Intent(android.app.WallpaperManager.ACTION_CHANGE_LIVE_WALLPAPER)
                    .putExtra(android.app.WallpaperManager.EXTRA_LIVE_WALLPAPER_COMPONENT,android.content.ComponentName(context,LiveBackdrop::class.java))
                try {context.startActivity(intent)}
                catch(e:android.content.ActivityNotFoundException){android.widget.Toast.makeText(context,"系统不支持动态壁纸",android.widget.Toast.LENGTH_SHORT).show()}
            })
            Toggle("通知栏快捷换图",Icons.Rounded.Notifications,notify) {
                if(it && android.os.Build.VERSION.SDK_INT>=33) permission.launch(android.Manifest.permission.POST_NOTIFICATIONS)
                else {notify=it; notifications(context,it)}
            }
            Option("恢复上一张", Icons.Rounded.History, "", model::previous)
        }
        Section("随机与自动换壁纸") {
            Choice("随机来源", Icons.Rounded.Shuffle, settings.useFavorites, listOf(false, true),
                { if (it) "我的收藏" else "在线随机" }) { model.change(settings.copy(useFavorites = it)) }
            Toggle("定时换壁纸", Icons.Rounded.Schedule, settings.automatic) {
                model.change(settings.copy(automatic = it))
            }
            if (settings.automatic) {
                Choice("更换间隔", Icons.Rounded.Timer, settings.minutes, listOf(30, 60, 120, 240, 360, 720, 1440),
                    { if (it == 30) "30 分钟" else "${it / 60} 小时" }) { model.change(settings.copy(minutes = it)) }
            }
            Choice("应用到", Icons.Rounded.Wallpaper, settings.screen, Screen.entries, { it.label }) {
                model.change(settings.copy(screen = it))
            }
            Choice("轮换比例", Icons.Rounded.AspectRatio, settings.rotationFormat, Format.entries, { it.label }) {
                model.change(settings.copy(rotationFormat = it))
            }
            if (!settings.useFavorites) {
                Toggle("跟随发现页图库", Icons.Rounded.Layers, settings.followFeed) {
                    model.change(settings.copy(followFeed = it))
                }
                if (!settings.followFeed) {
                    Option("轮换图库", Icons.Rounded.Collections, "${settings.rotationSources.size} 个", { sources = true })
                }
            }
            Row(Modifier.fillMaxWidth().padding(14.dp), horizontalArrangement = Arrangement.Center) {
                AccentButton("立即换一张", Icons.Rounded.AutoAwesome, Modifier.fillMaxWidth(),
                    loading = model.busy == "随机换图", onClick = model::rotate)
            }
        }
        Section("轮换方案") {
            SavedPlans(model)
            Choice("按场景选图",Icons.Rounded.Schedule, settings.smart,listOf(0,1,2,3,4),
                {listOf("使用图库","分时段","工作日与周末","系统深浅色","按收藏偏好混搭")[it]}) {
                model.change(settings.copy(smart=it,useFavorites=if(it>0) false else settings.useFavorites))
            }
            Choice("避免重复",Icons.Rounded.History,settings.avoidDays,listOf(0,7,30),
                { if(it==0)"优先避开最近使用" else "$it 天" }) {model.change(settings.copy(avoidDays=it))}
            if(settings.screen==Screen.Both) Toggle("桌面与锁屏使用不同图片",Icons.Rounded.Layers,settings.different) {
                model.change(settings.copy(different=it))
            }
            if (settings.screen == Screen.Both && settings.different) {
                val plans = remember(model.revision) {
                    model.vault.entries("p:").map { it.first.removePrefix("p:") }
                }
                Choice("锁屏方案", Icons.Rounded.Bookmarks, settings.lockPlan, listOf("") + plans, {
                    when {
                        it.isEmpty() -> "跟随桌面"
                        it in plans -> it
                        else -> "方案已移除，请重选"
                    }
                }) { model.change(settings.copy(lockPlan = it)) }
                if (settings.automatic) {
                    Choice("锁屏间隔", Icons.Rounded.Timer, settings.lockMinutes, listOf(0, 30, 60, 120, 240, 360, 720, 1440), {
                        when (it) {
                            0 -> "跟随桌面"
                            30 -> "30 分钟"
                            else -> "${it / 60} 小时"
                        }
                    }) { model.change(settings.copy(lockMinutes = it)) }
                }
            }
            Toggle("预下载下一张",Icons.Rounded.Download,settings.prefetch){model.change(settings.copy(prefetch=it))}
            Toggle("离线时使用缓存",Icons.Rounded.Folder,settings.offline){model.change(settings.copy(offline=it))}
            Toggle("仅不限流量网络",Icons.Rounded.Wifi,settings.unmetered){model.change(settings.copy(unmetered=it))}
            Toggle("低电量暂停",Icons.Rounded.BatterySaver,settings.battery){model.change(settings.copy(battery=it))}
            Toggle("仅充电时轮换",Icons.Rounded.Bolt,settings.charge){model.change(settings.copy(charge=it))}
        }
        if (settings.automatic) {
            Text("首次更换在所选间隔后执行，省电模式下可能延迟。", fontSize = 12.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(start = 8.dp, top = 6.dp))
        }
        Section("壁纸库") {
            Option("已缓存图片", Icons.Rounded.Collections, "${model.cache.photos.size} 张", openCache)
            Option("清除图片缓存", Icons.Rounded.CleaningServices, cacheSize, { clear = "图片缓存" })
            Option("清空收藏", Icons.Rounded.FavoriteBorder, "${model.favorites.size} 张", { clear = "收藏" })
        }
        Section("关于岚屿") {
            Option("检查更新", Icons.Rounded.SystemUpdate,
                if (model.checking) "检查中…" else "v${BuildConfig.VERSION_NAME}", { model.checkUpdate(true) })
            if (version != null) {
                Option("下载 v$version", Icons.Rounded.Download, "APK", {
                    context.openLink("$RELEASES/download/v$version/Lanyu-Android-$version.apk")
                })
            }
            Option("查看发布页", Icons.AutoMirrored.Rounded.OpenInNew, "GitHub", { context.openLink(RELEASES) })
        }
    }
    if (sources) SourceSheet(model.gallery, settings.rotationSources, onDismiss = { sources = false }) {
        model.change(settings.copy(rotationSources = it))
        sources = false
    }
    if (clear != null) {
        val favorites = clear == "收藏"
        AlertDialog(onDismissRequest = { clear = null }, title = {
            Text(if (favorites) "清空所有收藏？" else "清除图片缓存？")
        }, text = {
            Text(if (favorites) "将删除 ${model.favorites.size} 条收藏记录，此操作无法撤销。"
                else "将释放 $cacheSize，之后可重新下载收藏的图片。")
        }, confirmButton = {
            TextButton({
                if (favorites) model.clearFavorites() else model.clearCache()
                clear = null
            }) { Text(if (favorites) "清空" else "清除", color = MaterialTheme.colorScheme.error) }
        }, dismissButton = { TextButton({ clear = null }) { Text("取消") } })
    }
}

@Composable
private fun Section(title: String, content: @Composable ColumnScope.() -> Unit) {
    Text(title, Modifier.padding(start = 6.dp, top = 22.dp, bottom = 9.dp),
        fontWeight = FontWeight.Bold, fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(MaterialTheme.colorScheme.surface),
        content = content)
}

@Composable
internal fun Option(title: String, icon: ImageVector, value: String, onClick: () -> Unit,
                   end: @Composable () -> Unit = { Icon(Icons.Rounded.ChevronRight, null, Modifier.size(18.dp)) }) {
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = 55.dp).padding(horizontal = 17.dp),
        horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, null, Modifier.size(21.dp), tint = MaterialTheme.colorScheme.primary)
        Text(title, Modifier.weight(1f), fontWeight = FontWeight.Medium, fontSize = 15.sp)
        if (value.isNotEmpty()) Text(value, fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onSurfaceVariant, content = end)
    }
}

@Composable
internal fun Toggle(title: String, icon: ImageVector, active: Boolean, update: (Boolean) -> Unit) {
    Option(title, icon, "", { update(!active) }) {
        Switch(active, null, colors = SwitchDefaults.colors(checkedTrackColor = MaterialTheme.colorScheme.primaryContainer, checkedThumbColor = Color.Black,
            uncheckedTrackColor = MaterialTheme.colorScheme.surfaceVariant,
            uncheckedThumbColor = MaterialTheme.colorScheme.onSurfaceVariant, uncheckedBorderColor = Color.Transparent))
    }
}

@Composable
internal fun <T> Choice(title: String, icon: ImageVector, selected: T, values: List<T>,
                       label: (T) -> String, update: (T) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Option(title, icon, label(selected), { open = true }) {
        Box {
            Icon(Icons.Rounded.UnfoldMore, null, Modifier.size(18.dp))
            DropdownMenu(open, { open = false }) {
                for (item in values) {
                    DropdownMenuItem(text = { Text(label(item)) }, trailingIcon = {
                        if (selected == item) Icon(Icons.Rounded.Check, null)
                    }, onClick = {
                        update(item)
                        open = false
                    })
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SourceSheet(gallery: Gallery, initial: Set<Source>, onDismiss: () -> Unit, onSelect: (Set<Source>) -> Unit) {
    val colors = MaterialTheme.colorScheme
    var chosen by remember { mutableStateOf(initial) }
    var generation by remember { mutableIntStateOf(0) }
    val health = remember { mutableStateMapOf<Source, Boolean>() }

    LaunchedEffect(generation) {
        health.clear()
        for (source in Source.entries) {
            launch {
                val cached = if (generation == 0) gallery.health(source) else null
                health[source] = cached ?: gallery.probe(source)
            }
        }
    }
    ModalBottomSheet(onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = colors.surface) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(bottom = 16.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text("混搭图库", fontWeight = FontWeight.Bold, fontSize = 23.sp, modifier = Modifier.weight(1f))
                TextButton({ generation++ }) {
                    Icon(Icons.Rounded.Refresh, null, Modifier.size(17.dp))
                    Text(" 重新检测")
                }
            }
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                for (source in Source.entries) {
                    val active = source in chosen
                    val icon = when (source) {
                        Source.Photo -> Icons.Rounded.PhotoCamera
                        Source.Wallhaven -> Icons.Rounded.Wallpaper
                        Source.Commons -> Icons.Rounded.Landscape
                        Source.Nasa -> Icons.Rounded.Public
                        Source.Eso -> Icons.Rounded.AutoAwesome
                        Source.Met -> Icons.Rounded.AccountBalance
                    }
                    Row(Modifier.fillMaxWidth().height(60.dp).toggleable(active, role = Role.Checkbox) {
                        chosen = if (active) chosen - source else chosen + source
                    }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(13.dp)) {
                        Box(Modifier.size(38.dp).background(colors.surfaceVariant, CircleShape), Alignment.Center) {
                            Icon(icon, null, Modifier.size(20.dp), tint = colors.primary)
                        }
                        Text(source.label, Modifier.weight(1f), fontWeight = FontWeight.Medium, maxLines = 1,
                            overflow = TextOverflow.Ellipsis)
                        when (health[source]) {
                            null -> CircularProgressIndicator(Modifier.size(14.dp), strokeWidth = 1.5.dp)
                            false -> Text("暂不可用", color = colors.onSurfaceVariant, fontSize = 12.sp)
                            true -> Text("可用", color = colors.primary, fontSize = 12.sp)
                        }
                        Checkbox(active, null, colors = CheckboxDefaults.colors(checkedColor = colors.primaryContainer, checkmarkColor = Color.Black))
                    }
                }
            }
            Spacer(Modifier.height(16.dp))
            Button({ onSelect(chosen) }, Modifier.fillMaxWidth().height(50.dp), enabled = chosen.isNotEmpty(),
                colors = ButtonDefaults.buttonColors(containerColor = colors.primaryContainer, contentColor = Color.Black)) {
                Text(if (chosen.isEmpty()) "至少选择一个图库" else "应用 · ${chosen.size} 个图库", fontWeight = FontWeight.Bold)
            }
        }
    }
}
