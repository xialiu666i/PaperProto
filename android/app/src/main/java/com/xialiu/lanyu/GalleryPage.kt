package com.xialiu.lanyu

import android.util.Log
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.staggeredgrid.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PhotoGrid(model: LanyuModel, photos: List<Photo>, state: LazyStaggeredGridState,
              title: String? = null, panoramic: Boolean = false, onBack: (() -> Unit)? = null) {
    val discover = title == null
    val width = with(LocalDensity.current) { LocalWindowInfo.current.containerSize.width.toDp().value.toInt() }
    val columns = if (panoramic) maxOf(1, width / 420) else maxOf(2, width / 180)
    val favoriteIds = remember(model.favorites) { model.favorites.mapTo(hashSetOf()) { it.id } }
    val scope = rememberCoroutineScope()
    val grid: @Composable () -> Unit = {
        LazyVerticalStaggeredGrid(
            columns = StaggeredGridCells.Fixed(columns), state = state, modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 10.dp,
                bottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() +
                    if (onBack == null) 92.dp else 16.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp), verticalItemSpacing = 10.dp
        ) {
            item(span = StaggeredGridItemSpan.FullLine) {
                if (title == null) DiscoverHeader(model)
                else Row(Modifier.height(58.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (onBack != null) {
                        IconButton(onBack) { Icon(Icons.AutoMirrored.Rounded.ArrowBack, "返回") }
                    }
                    Text(title, fontSize = 26.sp, fontWeight = FontWeight.Bold)
                    Spacer(Modifier.width(10.dp))
                    Text("${photos.size} 张", fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            if (discover || onBack!=null) item(span = StaggeredGridItemSpan.FullLine) {
                if(model.selecting) BulkActions(model,photos)
            }
            if (!discover && onBack==null) item(span = StaggeredGridItemSpan.FullLine) { ShelfTools(model,photos) }
            items(photos, key = { it.id }) { photo ->
                Box {
                    PhotoTile(photo, photo.id in favoriteIds, panoramic, model, local = onBack != null)
                    if(model.selecting) {
                        val selected = photo.id in model.selected
                        Box(Modifier.matchParentSize().clip(RoundedCornerShape(14.dp)).background(if(selected)Color.Black.copy(alpha=.42f) else Color.Transparent)
                            .clickable { model.select(photo) },contentAlignment=Alignment.Center) {
                            Icon(if(selected) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked,"选择",tint=if(selected)Lime else Color.White)
                        }
                    }
                }
            }
            item(span = StaggeredGridItemSpan.FullLine) {
                when {
                    !discover && photos.isEmpty() && onBack != null -> EmptyLibrary(true)
                    !discover && photos.isEmpty() -> Text("这里还没有壁纸",Modifier.padding(18.dp))
                    discover && model.error != null -> Column(
                        Modifier.fillMaxWidth().padding(vertical = if (photos.isEmpty()) 100.dp else 16.dp),
                        horizontalAlignment = Alignment.CenterHorizontally
                    ) {
                        Text(model.error.orEmpty(), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp)
                        TextButton(onClick = { if (model.more) model.loadMore() else model.refresh() }) {
                            Text("重试")
                        }
                    }
                    discover && model.loading -> Box(
                        Modifier.fillMaxWidth().padding(vertical = if (photos.isEmpty()) 125.dp else 16.dp),
                        contentAlignment = Alignment.Center
                    ) { CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp) }
                    discover && model.more -> {
                        Spacer(Modifier.height(1.dp))
                        LaunchedEffect(photos.size) { model.loadMore() }
                    }
                }
            }
        }
    }
    if (discover) {
        PullToRefreshBox(model.refreshing, onRefresh = {
            scope.launch { state.scrollToItem(0) }
            model.refresh()
        }) { grid() }
    } else grid()
}

@Composable
private fun EmptyLibrary(cached: Boolean) {
    Column(Modifier.fillMaxWidth().padding(top = 165.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Icon(if (cached) Icons.Rounded.Collections else Icons.Rounded.FavoriteBorder, null,
            Modifier.size(46.dp), tint = MaterialTheme.colorScheme.primary)
        Spacer(Modifier.height(16.dp))
        Text(if (cached) "还没有缓存图片" else "还没有收藏", fontSize = 18.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(6.dp))
        Text(if (cached) "浏览过的原图会保存在这里" else "轻点壁纸上的爱心，收藏喜欢的图片",
            color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp)
    }
}

@Composable
private fun DiscoverHeader(model: LanyuModel) {
    val filter = model.settings.filter
    var sources by remember { mutableStateOf(false) }
    var format by remember { mutableStateOf(false) }
    fun change(value: Filter) = model.change(model.settings.copy(filter = value))

    Column {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Image(painterResource(R.drawable.brand), null, Modifier.size(42.dp))
            Spacer(Modifier.width(10.dp))
            Text("岚屿", fontSize = 27.sp, fontWeight = FontWeight.Black, letterSpacing = 2.sp)
            Spacer(Modifier.weight(1f))
            IconButton({if(model.selecting)model.finishSelection() else model.selecting=true}) {
                Icon(Icons.Rounded.Checklist,"批量选择")
            }
            SearchOptions(model)
            AccentButton("随机一张", Icons.Rounded.Shuffle, loading = model.shuffling, onClick = model::shuffle)
        }
        Row(Modifier.padding(top = 17.dp).horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (topic in Topic.entries) {
                val active = filter.topic == topic
                Box(Modifier.clip(CircleShape).background(if (active) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surface)
                    .semantics { selected = active }.clickable { change(filter.copy(topic = topic, keyword="",color="")) }
                    .height(39.dp).padding(horizontal = 17.dp), contentAlignment = Alignment.Center) {
                    Text(topic.label, fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                        color = if (active) Color.Black else MaterialTheme.colorScheme.onSurface, fontSize = 15.sp)
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 4.dp).horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            val active = filter.active
            FilterAction(if (active.size == 1) active.first().label else "混搭 · ${active.size}",
                Icons.Rounded.Layers, dropdown = true) { sources = true }
            Box {
                FilterAction(filter.format.label, Icons.Rounded.AspectRatio, dropdown = true) { format = true }
                DropdownMenu(expanded = format, onDismissRequest = { format = false }) {
                    for (item in Format.entries) {
                        DropdownMenuItem(text = { Text(item.label) }, trailingIcon = {
                            if (item == filter.format) Icon(Icons.Rounded.Check, null)
                        }, onClick = {
                            format = false
                            change(filter.copy(format = item))
                        })
                    }
                }
            }
            FilterAction("4K+", active = filter.highRes) { change(filter.copy(highRes = !filter.highRes)) }
            FilterAction(if (filter.latest) "最新" else "推荐", Icons.Rounded.SwapVert,
                active = filter.latest) { change(filter.copy(latest = !filter.latest)) }
        }
    }
    if (sources) SourceSheet(model.gallery, filter.sources, onDismiss = { sources = false }) {
        change(filter.copy(sources = it, topic = Topic.All,keyword="",color=""))
        sources = false
    }
}

@Composable
private fun FilterAction(label: String, icon: ImageVector? = null, active: Boolean = false,
                         dropdown: Boolean = false, onClick: () -> Unit) {
    val tint = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
    Row(Modifier.height(44.dp).clip(CircleShape).clickable(onClick = onClick).padding(horizontal = 5.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        if (icon != null) Icon(icon, null, Modifier.size(17.dp), tint = tint)
        Text(label, color = tint, fontSize = 14.sp, fontWeight = if (active) FontWeight.ExtraBold else FontWeight.Medium)
        if (dropdown) Icon(Icons.Rounded.KeyboardArrowDown, null, Modifier.size(15.dp), tint = tint)
    }
}

@Composable
private fun PhotoTile(photo: Photo, favorite: Boolean, panoramic: Boolean, model: LanyuModel, local: Boolean) {
    var failed by remember(photo) { mutableStateOf(false) }
    var attempt by remember(photo) { mutableIntStateOf(0) }
    val ratio = if (panoramic) photo.ratio.coerceIn(1f, 3.6f) else photo.ratio.coerceIn(.62f, 1.45f)
    Box(Modifier.fillMaxWidth().aspectRatio(ratio).clip(RoundedCornerShape(16.dp))
        .background(MaterialTheme.colorScheme.surfaceVariant).clickable {
            model.cancelShuffle()
            model.detail = photo
        }) {
        val image = remember(photo, attempt, local, favorite) {
            val file = model.images.file(photo)
            if (photo.id.startsWith("local-") || local || (favorite && file.isFile)) file else photo.thumb
        }
        key(attempt) {
            AsyncImage(image, photo.title.ifEmpty { photo.author },
                Modifier.fillMaxSize(), contentScale = ContentScale.Crop, onError = {
                    failed = true
                    Log.w("Lanyu", "缩略图加载失败 ${photo.id} ${it.result.throwable.message}")
                }, onSuccess = { failed = false })
        }
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(
            0.56f to Color.Transparent, 1f to Color.Black.copy(alpha = .67f))))
        if (failed) {
            IconButton({ failed = false; attempt++ }, Modifier.align(Alignment.Center)) {
                Icon(Icons.Rounded.Refresh, "重试加载图片")
            }
        }
        photo.tier?.let { tier ->
            Text(tier, Modifier.padding(10.dp).background(Color.Black.copy(alpha = .63f),
                RoundedCornerShape(6.dp)).padding(horizontal = 6.dp, vertical = 3.dp),
                color = if (tier == "5K") Lime else Color.White, fontSize = 11.sp,
                lineHeight = 13.sp, fontWeight = FontWeight.Black)
        }
        IconButton({ model.toggle(photo) }, Modifier.align(Alignment.TopEnd)) {
            Box(Modifier.size(31.dp).background(Color.Black.copy(alpha = .48f), CircleShape),
                contentAlignment = Alignment.Center) {
                Icon(if (favorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                    if (favorite) "取消收藏" else "收藏壁纸", Modifier.size(17.dp), tint = if (favorite) Coral else Color.White)
            }
        }
        Text(photo.author.ifBlank { photo.resolution }, Modifier.align(Alignment.BottomStart).padding(12.dp),
            fontSize = 12.sp, fontWeight = FontWeight.Medium, color = Color.White,
            maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
