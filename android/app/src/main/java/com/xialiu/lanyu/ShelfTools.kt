package com.xialiu.lanyu

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Date

@Composable
fun ShelfTools(model:LanyuModel, photos:List<Photo>) {
    val picker=rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) {
        if(it.isNotEmpty()) model.importImages(it)
    }
    var group by remember { mutableStateOf(false) }
    var rename by remember { mutableStateOf<String?>(null) }
    var remove by remember { mutableStateOf<String?>(null) }
    val groups=remember(model.revision) { model.vault.groups }
    Column {
        Row(verticalAlignment=Alignment.CenterVertically) {
            OutlinedTextField(model.query,{model.query=it},Modifier.weight(1f),singleLine=true,
                placeholder={Text("标题、作者、分辨率")},leadingIcon={Icon(Icons.Rounded.Search,null)})
            IconButton({picker.launch(arrayOf("image/*"))}) { Icon(Icons.Rounded.AddPhotoAlternate,"导入图片") }
            IconButton({group=true}) { Icon(Icons.Rounded.CreateNewFolder,"新建收藏夹") }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()),horizontalArrangement=Arrangement.spacedBy(8.dp)) {
            val titles=listOf("全部","今日精选","历史","常用","待换","本地","相似","屏蔽","最近删除")+groups.map {"夹 · $it"}
            for (title in titles) {
                FilterChip(model.shelf == title, {
                    model.finishSelection()
                    model.shelf = title
                    if (title == "相似") model.scanSimilar()
                }, { Text(if (title == "相似" && model.busy == "检查本机收藏") "筛查中…" else title) })
            }
        }
        if(model.selecting) BulkActions(model,photos)
        else TextButton({model.selecting=true}){Text("批量管理")}
        if (model.shelf == "历史" || model.shelf == "常用") {
            Row {
                if (model.shelf == "历史") TextButton(model::previous) { Text("恢复上一张") }
                UsageSummary(model)
            }
        }
        if(model.shelf.startsWith("夹 · ")) {
            val name=model.shelf.removePrefix("夹 · ")
            val picked=model.vault.active("r:$name")
            Row(Modifier.horizontalScroll(rememberScrollState())) {
                TextButton({
                    model.vault.mark("r:$name",!picked)
                    if(!picked) model.change(model.settings.copy(useFavorites=true))
                    model.editsDone()
                }) { Text(if(picked) "移出轮换" else "加入轮换") }
                TextButton({rename=name}){Text("重命名")}
                TextButton({remove=name}){Text("删除分组")}
            }
        }

    }
    remove?.let {old->
        AlertDialog({ remove=null },title={Text("删除分组「$old」？")},text={Text("其中的图片会保留在全部收藏中。")},
            confirmButton={TextButton({model.vault.rename(old,null);model.shelf="全部";model.editsDone();remove=null}){Text("删除")}},
            dismissButton={TextButton({remove=null}){Text("取消")}})
    }
    rename?.let {old->
        var name by remember {mutableStateOf(old)}
        AlertDialog({rename=null},title={Text("重命名收藏夹")},text={OutlinedTextField(name,{name=it},singleLine=true)},
            confirmButton={TextButton({
                model.vault.rename(old,name.trim());model.shelf="夹 · "+name.trim();model.editsDone();rename=null
            },enabled=name.trim().length in 1..40 && ':' !in name && name.trim() !in groups){Text("保存")}})
    }
    if(group) GroupDialog(model,emptyList()) {group=false}
}

@Composable
private fun GroupDialog(model:LanyuModel, items:List<Photo>, dismiss:()->Unit) {
    var name by remember { mutableStateOf("") }
    AlertDialog(onDismissRequest=dismiss,title={Text("新建收藏夹")},
        text={OutlinedTextField(name,{name=it},label={Text("名称")},singleLine=true)},
        confirmButton={TextButton({
            model.addTo(name.trim(),items)
            model.shelf="夹 · "+name.trim()
            dismiss()
        },enabled=name.trim().length in 1..40 && ':' !in name) {Text("保存")}},
        dismissButton={TextButton(dismiss){Text("取消")}})
}

@Composable
fun PhotoOptions(model:LanyuModel,photo:Photo) {
    var opened by remember {mutableStateOf(false)}
    var newGroup by remember {mutableStateOf(false)}
    val vault=model.vault
    Box {
        GlassButton(Icons.Rounded.MoreHoriz,"壁纸操作") {opened=true}
        DropdownMenu(opened,{opened=false}) {
            DropdownMenuItem({Text(if(vault.active("b:"+photo.id)) "取消屏蔽" else "不感兴趣")},{
                model.hide(photo);opened=false
            })
            vault.usage(photo)?.let { label -> DropdownMenuItem({Text(label)}, {}, enabled = false) }
            if(photo.author.isNotBlank()) DropdownMenuItem({Text("收藏中查找 · "+photo.author)},{
                model.query=photo.author
                model.shelf="全部"
                model.detail=null
                model.goLibrary=true
                opened=false
            })
            DropdownMenuItem({Text("新建收藏夹并加入")},{newGroup=true;opened=false})
            if(photo.id.startsWith("wh-")) DropdownMenuItem({Text("查找相似作品")},{
                model.change(model.settings.copy(filter=model.settings.filter.copy(keyword="like:"+photo.id.removePrefix("wh-"))))
                opened=false
                model.detail=null
            })
            if(!photo.id.startsWith("local-")) DropdownMenuItem({Text("备份原图")},{model.backupPhoto(photo);opened=false})
            for((key,device) in vault.entries("d:").filter {it.first!="d:"+vault.device}) {
                val label=device.text("text")
                DropdownMenuItem({Text("加入待换 · $label")},{model.sendDevice(key,"queue",photo);opened=false})
                if (vault.acceptsCommands(key)) DropdownMenuItem({Text("远程设置 · $label")},{model.sendDevice(key,"set",photo);opened=false})
            }
            for(name in vault.groups) {
                val key="m:$name:"+photo.id
                val selected=vault.active(key) && vault.active("f:"+photo.id)
                if(selected) DropdownMenuItem({Text("设为封面 · "+name)},{
                    vault.mark("cover:$name",true,text=photo.id)
                    model.editsDone();opened=false
                })
                DropdownMenuItem({Text((if(selected)"移出 " else "加入 ")+name)},{
                    if(selected) { vault.mark(key,false,photo);model.editsDone() }
                    else model.addTo(name,listOf(photo))
                    opened=false
                })
            }
        }
    }
    if(newGroup) GroupDialog(model,listOf(photo)) {newGroup=false}
}

@Composable
fun CloudSettings(model:LanyuModel) {
    val cloud=model.cloud
    var edit by remember { mutableStateOf(model.pairLink!=null) }
    var configured by remember { mutableStateOf(cloud.address.isNotEmpty()) }
    Option("云端同步",Icons.Rounded.Cloud, if(configured) cloud.name else "连接服务",{edit=true})
    if(configured) {
        val last=if(cloud.last==0L) "尚未同步" else DateFormat.getDateTimeInstance(DateFormat.SHORT,DateFormat.SHORT).format(Date(cloud.last))
        Option(if(model.syncing)"同步中…" else "立即同步",Icons.Rounded.Sync,model.status.ifEmpty {last},{model.sync()})
    }
    if(edit) {
        var url by remember {mutableStateOf(cloud.address)}
        var account by remember {mutableStateOf(cloud.user)}
        var name by remember {mutableStateOf(cloud.name)}
        var password by remember {mutableStateOf("")}
        var auto by remember {mutableStateOf(cloud.automatic)}
        var backup by remember {mutableStateOf(cloud.backup)}
        var receive by remember {mutableStateOf(cloud.receive)}
        var error by remember {mutableStateOf("")}
        LaunchedEffect(model.pairLink) {
            val link=model.pairLink ?: return@LaunchedEffect
            url=link.getQueryParameter("server").orEmpty()
            account=link.getQueryParameter("user").orEmpty()
            auto=false; backup=false;receive=false
            error="请核对扫码获取的服务器和账号，确认后填写密码。"
            model.pairLink=null
        }
        AlertDialog({edit=false},title={Text("WebDAV / 岚屿服务")},text={
            Column(Modifier.verticalScroll(rememberScrollState()),verticalArrangement=Arrangement.spacedBy(7.dp)) {
                Text("同步收藏、分组、屏蔽与历史。初次连接会合并现有记录。")
                OutlinedTextField(url,{url=it},singleLine=true,label={Text("HTTPS 目录地址")})
                OutlinedTextField(account,{account=it},singleLine=true,label={Text("用户名")})
                OutlinedTextField(password,{password=it},singleLine=true,visualTransformation=PasswordVisualTransformation(),
                    label={Text(if(configured)"留空沿用应用密码" else "应用密码")})
                OutlinedTextField(name,{name=it},singleLine=true,label={Text("本机名称")})
                Row(verticalAlignment=Alignment.CenterVertically) {
                    Text("自动同步",Modifier.weight(1f))
                    Switch(auto,{auto=it})
                }
                Toggle("同步本地原图",Icons.Rounded.Backup,backup){backup=it}
                Toggle("同步时接收遥控",Icons.Rounded.Devices,receive){receive=it}
                for ((key,row) in model.vault.entries("d:").filter {it.first!="d:"+model.vault.device}) {
                    Text(row.text("text")+" · "+DateFormat.getDateTimeInstance(DateFormat.SHORT,DateFormat.SHORT).format(Date(row.getLong("at"))))
                    Row {
                        if (model.vault.acceptsCommands(key)) {
                            TextButton({model.sendDevice(key,"previous")}){Text("上一张")}
                            TextButton({model.sendDevice(key,"next")}){Text("下一张")}
                        } else {
                            Text("仅接收待换队列", style = MaterialTheme.typography.bodySmall)
                        }
                        row.optJSONObject("photo")?.photo()?.takeIf(model.vault.available)?.let {photo->
                            TextButton({edit=false;model.detail=photo}){Text("查看")}
                        }
                        TextButton({
                            model.vault.mark(key, false)
                            model.editsDone()
                        }) { Text("移除") }
                    }
                }
                if(error.isNotEmpty()) Text(error,color=MaterialTheme.colorScheme.error)
                if(configured) TextButton({cloud.disconnect();configured=false;edit=false},enabled=!model.syncing) {Text("断开连接")}
            }
        },confirmButton={TextButton({
            try {
                cloud.configure(url,account,password,name,auto,backup,receive)
                configured=true
                edit=false
                model.sync()
            } catch(e:Exception) {error=e.message?:"保存失败"}
        }, enabled=!model.syncing){Text("保存并同步")}},dismissButton={TextButton({edit=false}) {Text("取消")}})
    }
}

@Composable
fun SearchOptions(model:LanyuModel) {
    val base=model.settings.filter
    var dialog by remember {mutableStateOf(false)}
    IconButton({dialog=true}) {Icon(Icons.Rounded.Search,"搜索和筛选")}
    if(!dialog)return
    var filter by remember {mutableStateOf(base)}
    var edge by remember {mutableStateOf(if(base.edge==0)"" else base.edge.toString())}
    val colors=mapOf("" to "不限","000000" to "黑","ffffff" to "白","0066cc" to "蓝","339900" to "绿","cc0000" to "红","ff9900" to "橙","663399" to "紫")
    val styles=mapOf("" to "不限","photography" to "摄影","illustration" to "插画","minimalism" to "极简","abstract" to "抽象","art" to "艺术","dark" to "暗色","light" to "亮色","low light" to "低亮度")
    AlertDialog({dialog=false},title={Text("搜索与筛选")},text={
        Column(Modifier.verticalScroll(rememberScrollState())) {
            OutlinedTextField(filter.keyword,{filter=filter.copy(keyword=it)},label={Text("关键词 · Wallhaven")},singleLine=true)
            Choice("风格",Icons.Rounded.Style,filter.keyword,styles.keys.toList(),{styles[it]?:"自定义"}){filter=filter.copy(keyword=it)}
            Choice("颜色",Icons.Rounded.Palette,filter.color,colors.keys.toList(),{colors[it].orEmpty()}){filter=filter.copy(color=it)}
            OutlinedTextField(edge,{edge=it.filter(Char::isDigit).take(5)},label={Text("最小长边 · 像素")},singleLine=true)
            Row(Modifier.horizontalScroll(rememberScrollState())) {
                listOf(2048,3840,5120,7680).forEach {px-> TextButton({edge=px.toString()}) { Text(if(px==3840)"4K" else if(px==7680)"8K" else "${px/1000}K") } }
            }
            Toggle("保留画面 ≥ 90%",Icons.Rounded.AspectRatio,filter.fit){filter=filter.copy(fit=it)}
            Toggle("原图无需放大",Icons.Rounded.HighQuality,filter.native){filter=filter.copy(native=it)}
        }
    },confirmButton={TextButton({
        model.change(model.settings.copy(filter=filter.copy(edge=edge.toIntOrNull()?:0,highRes=false)))
        dialog=false
    }){Text("应用")}},dismissButton={TextButton({
        model.change(model.settings.copy(filter=base.copy(keyword="",edge=0,color="",fit=false,native=false,highRes=false)))
        dialog=false
    }){Text("重置")}})
}

@Composable
fun BulkActions(model:LanyuModel,photos:List<Photo>) {
    var menu by remember {mutableStateOf(false)}
    val items=photos.filter {it.id in model.selected}
    Row(Modifier.horizontalScroll(rememberScrollState())) {
        TextButton({model.selected=photos.map {it.id}.toSet()}){Text("全选 · ${items.size}")}
        Box {
            TextButton({menu=true},enabled=items.isNotEmpty()){Text("操作")}
            DropdownMenu(menu,{menu=false}) {
                for ((action,label) in listOf("restore" to "加入收藏","remove" to "移至最近删除","save" to "保存到相册","hide" to "屏蔽","show" to "解除屏蔽")) {
                    DropdownMenuItem({Text(label)},{model.batch(items,action);menu=false})
                }
                for(name in model.vault.groups){
                    DropdownMenuItem({Text("移至 $name")},{model.batch(items,"move",name);menu=false})
                }
            }
        }
        TextButton(model::finishSelection){Text("取消")}
    }
}

@Composable
fun SavedPlans(model:LanyuModel) {
    var save by remember {mutableStateOf(false)}
    var name by remember {mutableStateOf("")}
    var show by remember {mutableStateOf(false)}
    val plans=remember(model.revision){model.vault.entries("p:")}
    Option("我的方案",Icons.Rounded.Bookmarks,"${plans.size} 个",{show=true})
    if(show) {
        AlertDialog({show=false},title={Text("我的方案")},text={
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text("保存图库、关键词、清晰度和轮换规则，应用时沿用本机的屏幕比例与时间间隔。")
                for((key,row) in plans){
                    Row(verticalAlignment=Alignment.CenterVertically){
                        TextButton({model.loadPlan(row);show=false},Modifier.weight(1f)){Text(key.removePrefix("p:"))}
                        IconButton({model.vault.mark(key,false);model.editsDone()}){Icon(Icons.Rounded.Delete,"删除方案")}
                    }
                }
            }
        },confirmButton={TextButton({save=true;show=false}){Text("保存当前设置")}},dismissButton={TextButton({show=false}){Text("关闭")}})
    }
    if(save) AlertDialog({save=false},title={Text("保存当前方案")},text={
        OutlinedTextField(name,{name=it},singleLine=true,label={Text("名称")})
    },confirmButton={
        TextButton({model.savePlan(name.trim());save=false;name=""},enabled=name.trim().length in 1..40){
            Text(if(plans.any {it.first=="p:"+name.trim()})"覆盖同名方案" else "保存")
        }
    })
}

@Composable
private fun UsageSummary(model: LanyuModel) {
    var show by remember { mutableStateOf(false) }
    TextButton({ show = true }) { Text("使用统计") }
    if (!show) return
    val history = remember(model.revision) { model.vault.entries("h:").map { it.second } }
    val outputs = history.count { it.text("text") == "output" }
    val days = history.groupBy { DateFormat.getDateInstance().format(Date(it.getLong("at"))) }
    val authors = model.favorites.filter { it.author.isNotBlank() }.groupingBy { it.author }.eachCount()
    var selectedDay by remember { mutableStateOf("") }
    AlertDialog(onDismissRequest = { show = false }, title = { Text("使用统计") }, text = {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            Text("设置 ${history.size - outputs} 次 · 快捷指令取图 $outputs 次")
            Text("按日期查看", style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 14.dp))
            for ((day, records) in days) {
                TextButton({ selectedDay = if (day == selectedDay) "" else day }) { Text("$day · ${records.size} 次") }
                if (day == selectedDay) {
                    for (record in records) {
                        val photo = record.optJSONObject("photo")?.photo() ?: continue
                        TextButton({ show = false; model.detail = photo }, enabled = model.vault.available(photo)) {
                            Text(photo.title.ifBlank { photo.resolution }, maxLines = 1)
                        }
                    }
                }
            }
            if (authors.isNotEmpty()) Text("收藏作者", style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 14.dp))
            for ((author, count) in authors.entries.sortedByDescending { it.value }) {
                TextButton({ model.shelf = "全部"; model.query = author; show = false }) { Text("$author · $count 张") }
            }
        }
    }, confirmButton = { TextButton({ show = false }) { Text("完成") } })
}
