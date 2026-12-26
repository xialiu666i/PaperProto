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

SQLite 数据在 lanyu-data 卷。备份前暂停服务并复制整个卷，恢复后启动服务。同步库限制 16 MiB，单张备份限制 64 MiB。代理也需允许对应的请求大小。服务只实现岚屿使用的带版本条件的文件读写。

也可直接设置环境变量 `LANYU_ACCOUNTS` 后执行 `cargo run --locked --release`，通过 `LANYU_FILE` 和 `LANYU_BIND` 指定文件和监听地址。
