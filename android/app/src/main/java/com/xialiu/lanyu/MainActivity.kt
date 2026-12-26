package com.xialiu.lanyu

import android.app.WallpaperManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import androidx.core.net.toUri
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val model by viewModels<LanyuModel>()
    private val wallpaperTheme get() = (application as LanyuApp).wallpaperTheme
    private val colorListener = WallpaperManager.OnColorsChangedListener { _, _ ->
        lifecycleScope.launch { wallpaperTheme.refresh() }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        model.pairLink=intent.data?.takeIf {it.scheme=="lanyu-wallpaper" && it.host=="pair" && it.isHierarchical}
        if (intent.action==Intent.ACTION_SEND && intent.type?.startsWith("image/")==true && savedInstanceState==null) {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra<android.net.Uri>(Intent.EXTRA_STREAM)?.takeIf { it.scheme=="content" }?.let { model.importImages(listOf(it)) }
        }
        window.isNavigationBarContrastEnforced = false
        setContent {
            val dark = when (model.settings.appearance) {
                Appearance.System -> isSystemInDarkTheme()
                Appearance.Dark -> true
                Appearance.Light -> false
            }
            val view = LocalView.current
            val lightBars = !dark && model.detail == null
            SideEffect {
                WindowCompat.getInsetsController(window, view).apply {
                    isAppearanceLightStatusBars = lightBars
                    isAppearanceLightNavigationBars = lightBars
                }
            }
            val seed = if (model.settings.followWallpaper) wallpaperTheme.seed else null
            val scheme = remember(dark, seed) {
                val base = if (dark) night else day
                val fill = seed?.let { readableAccent(it, lightSurface = false) } ?: Lime
                val tint = seed?.let { readableAccent(it, lightSurface = !dark) } ?: base.primary
                base.copy(primary = tint, primaryContainer = fill, onPrimaryContainer = Color.Black)
            }
            MaterialTheme(colorScheme = scheme) {
                Surface(color = MaterialTheme.colorScheme.background) { Lanyu(model) }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        if(getSharedPreferences("lanyu",0).getBoolean("notify",false)) notifications(this,true)
        model.refreshLibrary()
        if(model.cloud.automatic) model.sync(false)
        model.checkUpdate()
        WallpaperManager.getInstance(this).addOnColorsChangedListener(colorListener, Handler(mainLooper))
        lifecycleScope.launch { wallpaperTheme.refresh() }
    }

    override fun onStop() {
        WallpaperManager.getInstance(this).removeOnColorsChangedListener(colorListener)
        super.onStop()
    }
}

val Lime = Color(0xFFD6FF29)
val Coral = Color(0xFFFF646B)
private val day = lightColorScheme(
    background = Color(0xFFF4F6F3), surface = Color.White, surfaceContainer = Color.White,
    onSurface = Color(0xFF141712), onSurfaceVariant = Color(0xFF536052),
    surfaceVariant = Color(0xFFE8ECE6), primary = Color(0xFF356327),
    outlineVariant = Color(0xFFE5EAE3), scrim = Color.Black
)
private val night = darkColorScheme(
    background = Color(0xFF0F1013), surface = Color(0xFF1C1E23), surfaceContainer = Color(0xFF1C1E23),
    onSurface = Color(0xFFF4F5F6), onSurfaceVariant = Color(0xFFB7BCC6),
    surfaceVariant = Color(0xFF292C31), primary = Lime, outlineVariant = Color(0xFF303338)
)

private enum class Tab(val label: String, val icon: ImageVector) {
    Discover("发现", Icons.Rounded.Explore), Favorites("收藏", Icons.Rounded.Favorite),
    Settings("设置", Icons.Rounded.Settings)
}

@Composable
private fun Lanyu(model: LanyuModel) {
    var tab by rememberSaveable { mutableStateOf(Tab.Discover) }
    var cached by rememberSaveable { mutableStateOf(false) }
    val feed = rememberLazyStaggeredGridState()
    val favorites = rememberLazyStaggeredGridState()
    val library = rememberLazyStaggeredGridState()
    val scroll = rememberScrollState()
    val filter = model.settings.filter
    val detail = model.detail

    LaunchedEffect(model.pairLink){
        if(model.pairLink!=null){cached=false;tab=Tab.Settings}
    }
    LaunchedEffect(model.goLibrary){
        if(model.goLibrary){cached=false;tab=Tab.Favorites;model.goLibrary=false}
    }
    BackHandler(detail != null || cached || tab != Tab.Discover) {
        when {
            detail != null -> model.detail = null
            cached -> cached = false
            else -> tab = Tab.Discover
        }
    }

    LaunchedEffect(tab, detail, cached) {
        if (tab == Tab.Settings && detail == null) model.readCache()
    }
    if (detail != null) {
        Detail(model, detail, onBack = { model.detail = null })
        return
    }

    Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
        Box(Modifier.fillMaxSize().statusBarsPadding()) {
            when {
                cached -> PhotoGrid(model, model.cache.photos, library, "已缓存图片", onBack = { cached = false })
                tab == Tab.Discover -> PhotoGrid(model, model.photos, feed, panoramic = filter.format == Format.UltraWide)
                tab == Tab.Favorites -> PhotoGrid(model, remember(model.revision,model.query,model.shelf,model.photos,model.settings.filter) { model.shown() }, favorites, "壁纸库")
                else -> SettingsPage(model, scroll, openCache = { cached = true })
            }
        }
        if (!cached) {
            val background = MaterialTheme.colorScheme.background
            Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth()
                .background(Brush.verticalGradient(listOf(Color.Transparent, background.copy(alpha = .95f))))
                .navigationBarsPadding().padding(top = 16.dp, bottom = 12.dp), contentAlignment = Alignment.Center) {
                Surface(
                    shape = CircleShape, shadowElevation = 6.dp,
                    color = MaterialTheme.colorScheme.surface.copy(alpha = .97f)
                ) {
                    Row(Modifier.padding(5.dp)) {
                        for (item in Tab.entries) {
                            val active = item == tab
                            val color = if (active) Color.Black else MaterialTheme.colorScheme.onSurfaceVariant
                            Row(Modifier.clip(CircleShape).background(if (active) MaterialTheme.colorScheme.primaryContainer else Color.Transparent)
                                .semantics { selected = active }.clickable {
                                    if (tab != item) model.cancelShuffle()
                                    model.finishSelection()
                                    tab = item
                                }
                                .height(46.dp).padding(horizontal = 16.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                Box {
                                    Icon(item.icon, null, Modifier.size(20.dp), tint = color)
                                    if (item == Tab.Settings && model.update != null) {
                                        Box(Modifier.align(Alignment.TopEnd).size(7.dp).background(Coral, CircleShape))
                                    }
                                }
                                Text(item.label, color = color, fontSize = 14.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun AccentButton(text: String, icon: ImageVector, modifier: Modifier = Modifier, loading: Boolean = false,
               onClick: () -> Unit) {
    Button(onClick, modifier.height(46.dp), contentPadding = PaddingValues(horizontal = 17.dp),
        colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.primaryContainer, contentColor = Color.Black)) {
        if (loading) CircularProgressIndicator(Modifier.size(18.dp), color = Color.Black, strokeWidth = 2.dp)
        else Icon(icon, null, Modifier.size(19.dp))
        Spacer(Modifier.width(7.dp))
        Text(text, fontSize = 14.sp, fontWeight = FontWeight.Bold, maxLines = 1)
    }
}

fun Context.openLink(url: String) {
    if (!url.startsWith("https://") && !url.startsWith("http://")) return
    try {
        startActivity(Intent(Intent.ACTION_VIEW, url.toUri()))
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(this, "请先安装浏览器", Toast.LENGTH_SHORT).show()
    }
}
