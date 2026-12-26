# 岚屿同步服务

在主机的 `server` 目录运行以下命令。服务按账号分别存储数据。请妥善保存首次生成的密码，多台设备使用同一组凭据。

```sh
umask 077
python3 - <<'PY'
import json, secrets
with open('.env', 'x') as f:
    f.write('LANYU_ACCOUNTS=' + "'" + json.dumps({'me': secrets.token_urlsafe(32)}) + "'\n")
PY
docker compose up -d --build
```

默认端口只绑定本机 127.0.0.1:8787。通过 HTTPS 反向代理连接其他设备，保留 Authorization、ETag、If-Match、If-None-Match 请求头及 412 响应。目录地址填代理后的 HTTPS 根地址，用户名为 me。使用 `.env` 中 JSON 对象的其他键值可添加账号，修改后运行 `docker compose up -d`。

SQLite 数据在 lanyu-data 卷。备份前暂停服务并复制整个卷，恢复后启动服务。同步库限制 16 MiB，单张备份限制 64 MiB。代理也需允许对应的请求大小。服务只实现岚屿使用的带版本条件的文件读写。上传图片时会核对文件名中的 SHA-256。

Windows 开启接收遥控后，通过带 `If-None-Match` 和 `X-Lanyu-Wait` 的 HEAD 请求监听版本。反向代理请保留该请求与响应头，读取超时设为 30 秒以上。服务最多等待 20 秒，同账号写入后唤醒等待方。每个账号允许最多 12 个等待请求，整台服务上限 64 个。

也可直接设置环境变量 `LANYU_ACCOUNTS` 后执行 `cargo run --locked --release`，通过 `LANYU_FILE` 和 `LANYU_BIND` 指定文件和监听地址。

## 可选的第三方备份

运行服务的主机可以把指定账号的收藏、分组、历史、屏蔽和方案合并到第三方存储。每个账号使用独立目标。第三方备份只传 JSON，图片文件仍在自托管数据卷。设备列表和遥控命令仅保留在当前服务。Secret Gist 持有链接者可读，请仅用于适合分享的数据。

| LANYU_PROVIDER | 需要注入的环境变量 |
|---|---|
| `onedrive` | `LANYU_TOKEN` 为 Microsoft Graph 委托访问令牌，应用文件夹需有读写权限，首次使用前通过 Graph 获取一次 approot |
| `gist` | `LANYU_TOKEN` 为拥有目标 Gist 读写权限的 GitHub 令牌，`LANYU_GIST` 为已创建的 Secret Gist ID，文件小于 1 MB |
| `supabase` | `LANYU_TOKEN` 为可读写目标对象的访问令牌，`LANYU_PROJECT` 为项目标识，`LANYU_BUCKET` 为专用私有桶，`LANYU_API_KEY` 为项目 API 密钥 |

在服务器上通过环境变量注入所选服务的凭据。以 OneDrive 和账号 me 为例，`push` 先读远端再合并并回读校验，`pull` 合并回本机。请避免多个服务同时写入一个备份目标。

```sh
docker compose exec -T -e LANYU_PROVIDER=onedrive -e LANYU_TOKEN lanyu lanyu-sync backup push me
docker compose exec -T -e LANYU_PROVIDER=onedrive -e LANYU_TOKEN lanyu lanyu-sync backup pull me
```

其他服务在命令中增加相应的 `-e 变量名`。令牌失效时换用有效凭据。备份目标的文件名为 `lanyu-v1.json`。
