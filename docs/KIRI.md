# Kiri 容器测试

## 1. 安装与运行

Kiri 0.2.2 Windows 安装包：

```text
https://download.runkiri.com/Kiri-0.2.2-x86_64.msi
```

安装后：

```text
%LOCALAPPDATA%\Kiri\bin\docker.exe
Docker context: kiri
WSL2 distro: kiri
```

验证：

```powershell
$d = "$env:LOCALAPPDATA\Kiri\bin\docker.exe"
& $d context ls
& $d --context kiri info
```

本机结果：

```text
27.5.1 Kiri
WSL2 Linux 6.18.58.1
/var/lib/kiri-daemon/.kiri/run/docker.sock
```

## 2. 镜像

导入已有镜像：

```powershell
& $d --context kiri load -i D:\xingtu-tsp-k8s.tar
```

本机：

```text
Loaded image: xingtu-tsp:k8s
```

## 3. 容器

```powershell
& $d --context kiri run -d --name tsp-kiri `
  -p 18100:8090 -p 18101:18080 `
  -e TSP_DATABASE=/data/tsp.db `
  -e TSP_DEMO_MODE=true `
  -e TSP_JWT_SECRET=kiri-secret `
  -e TSP_POSTGIS_ENABLED=false `
  -e TSP_TIMESERIES_BACKEND=postgres `
  -e TSP_CLUSTER_MODE=false `
  -e TSP_JT808_ALLOW_PLAINTEXT=true `
  xingtu-tsp:k8s
```

健康：

```text
/api/health database_engine=sqlite
```

## 4. 全链路

```powershell
.\scripts\fullchain-smoke.ps1 `
  -BaseUrl http://127.0.0.1:18100 `
  -Jt808Addr 127.0.0.1:18101
```

本机结果：

```text
HTTP 10x10：403.6 req/s，0 失败
JT808：鉴权 + 5 点全部 result=0
容器：60.09 MiB，CPU 0.00%（采样瞬间）
```

## 5. 限制

- 镜像是之前 `rust:1.94.1` 构建的；不是 1.100 镜像。
- Kiri 是容器运行时，不改变应用代码。
- Kiri Kubernetes 未在本轮启用；本轮是 Kiri Docker Engine。
- 百万连接未验证。
- 容器测试从此优先使用 Kiri context，而不是 Docker Desktop。

## 6. 常用命令

```powershell
$d = "$env:LOCALAPPDATA\Kiri\bin\docker.exe"
& $d --context kiri ps
& $d --context kiri logs -f tsp-kiri
& $d --context kiri stats tsp-kiri
& $d --context kiri rm -f tsp-kiri
```


## 7. 2026-11-28 复测

```text
HTTP 10x20：181.6 req/s，0 失败
JT808：鉴权 + 5 点全部 result=0
容器：79.47 MiB
```

镜像仍是旧 1.94 构建，不包含最新心跳优化。


## 8. Redis 缓存验证

```powershell
& $d --context kiri run -d --name tsp-redis -p 16379:6379 redis:7-alpine
$env:TSP_TEST_REDIS_URL='redis://127.0.0.1:16379/'
cargo test --test redis_cache
```

结果：

```text
terminal_cache_roundtrip_and_invalidate -> ok
```


## 9. SQLite 写锁观察

高并发重连压测时旧 1.94 镜像出现：

```text
database is locked
```

降为 20 顺序 + 5x5 并发后：

```text
90.1 req/s，0 失败
```

说明 SQLite 单写仍是容器压测上限；生产需 PostgreSQL。


## 10. SQLite 锁缓解

代码已增加：

```text
busy_timeout = 30000
synchronous = NORMAL
temp_store = MEMORY
cache_size = -65536
wal_autocheckpoint = 1000
```

Kiri 旧镜像不包含这些改动；需重建镜像复测。


## 11. SQLite 串行写

代码新增 `sqlite_write_lock`，位置/批量事务在 SQLite 后端串行提交。

Kiri 旧镜像不包含；重建后用 `5x5`/`10x10` 复测 `database is locked` 是否消失。


## 12. 当前镜像构建阻塞

2026-11-28 尝试 Kiri buildx 重建当前源码镜像：

```text
listing workers: connection error
buildkitd.sock: no such file or directory
frontend grpc server closed unexpectedly
```

重建 builder 仍失败：

```text
containers/create ... EOF
```

因此：

```text
本轮没有用最新源码重建 Kiri 镜像
Kiri 运行结果仍来自旧 1.94 镜像
不把源码优化冒充为容器验证
```


## 13. 当前源码镜像复测（2026-11-28）

Kiri 构建当前源码：

```text
rust:1.100-bookworm
release profile 31m41s
image xingtu-tsp:kiri-current 43.3MB
```

运行：

```text
18200:8090 HTTP
18201:18080 JT808
SQLite
```

结果：

```text
10x10：308.4 req/s，0 失败
20x20：443.1 req/s，0 失败
顺序 100：p50 5.4 ms，p95 8.5 ms
JT808：鉴权 + 5 点全部 result=0
容器：57.52 MiB
日志：无 database is locked
```

这验证了 `sqlite_write_lock`/pragma 和之前的心跳/session/terminal 缓存优化。


## 14. 多终端 JT808 压测（2026-11-28）

新增负载器：

```text
src/bin/jt808_load.rs
0x0100 注册 -> 解析 0x8100 鉴权码 -> 0x0102 鉴权 -> 0x0002 心跳
```

Kiri 容器关闭内置车队模拟器：

```text
TSP_DEMO_MODE=false
```

命令：

```powershell
$env:TSP_JT808_ADDR='127.0.0.1:18301'
$env:TSP_LOAD_TERMINALS='1000'
$env:TSP_LOAD_HEARTBEATS='1'
cargo run --release --bin jt808_load
```

结果：

```text
ok=1000
failed=0
elapsed=5.69s
容器 RSS=81.32 MiB
日志无 database is locked
无 panic
```

这是 1000 个并发终端连接，不是 1000 万；1M 仍需分布式压测。


## 15. 持续/峰值压测

1000 终端、10 次心跳：

```text
ok=1000 failed=0
elapsed=17.29s
容器 RSS 152.2 MiB
无数据库锁/panic
```

2000 终端、1 次心跳（旧镜像）：

```text
ok=1363 failed=637
elapsed=19.84s
失败为 deadline has elapsed
```

旧镜像没有 `register_jt_terminal`/`heartbeat_terminal` 的 SQLite 串行锁；代码已补，需重建镜像后复测 2000。


## 16. 2000 终端当前源码复测

`TSP_LOAD_TIMEOUT_SECS=60`，Kiri `kiri-current2`：

```text
ok=1922
failed=78 (connection closed)
elapsed=35.15s
RSS=53.38 MiB
```

相比旧镜像 1363/637 明显改善；仍未全部成功。


## 17. 2000 重连复测与诊断

立即重复 2000 终端（已有终端，模拟重连）：

```text
ok=1177
failed=823 (connection closed)
elapsed=13.64s
```

与首次 1922/78 差异大，说明失败受上一轮连接清理/会话踢下线影响，不能只看单次数字。

已补：

```text
jt808_disconnects_total
read error 日志
```

下一轮需用全新容器、等待旧连接清理后复测。


## 18. 2000 终端 host-network 复测

Kiri `--network host`，排除端口代理：

```text
2000 新终端, timeout 60s: 1924 ok / 76 deadline, 69.79s
2000 复测, timeout 120s: 1997 ok / 3 RST, 16.92s
```

结论：

```text
端口代理不是主因
首次新终端注册受 SQLite 写入吞吐限制
已有终端重连显著加快
仍有 3 个 connection reset，未完全稳定
```


## 20. 连接保持压测

新增负载器参数：

```text
TSP_LOAD_HOLD_SECS
```

保持 2000 连接 10s 复测：

```text
ok=1997
failed=3 RST
HTTP health 仍为 200
```

说明不是进程崩溃；仍有少量 RST，需继续定位 WSL relay/客户端。


## 21. 3000 stagger 复测

```text
TSP_LOAD_STAGGER_MS=5
3000 terminals
ok=321 failed=2679 deadline
elapsed=63.33s
```

说明不是单纯瞬时连接风暴；3000 容量仍未达标。


## 22. 注册 SQL 优化

当前代码：

```text
SQLite/PostgreSQL: INSERT ... RETURNING
```

减少注册一次 SELECT；Kiri 镜像尚未重建，3000 结果未变。


## 23. RETURNING 镜像 3000 复测

```text
image: kiri-current3
3000 cold terminals
ok=1778 failed=1222 RST
elapsed=44.04s
RSS=53.34 MiB
```

结论：

```text
单次 INSERT..RETURNING 未解决 3000 冷注册
瓶颈不在注册 SQL 往返，可能在客户端/WSL relay/并发建立
2000 仍为稳定边界
```


## 24. SQLite synchronous 基准

```text
TSP_SQLITE_SYNCHRONOUS=OFF
3000 cold: 2072 ok / 928 timeout, 76.97s
NORMAL: 1281/1719
```

OFF 仅用于基准，默认 NORMAL；3000 仍未达标。


## 25. DB 连接池

```text
TSP_DB_MAX_CONNECTIONS
PostgreSQL pool 100: 3000 -> 2552 ok / 448 rejected
```

仍有 pool timeout；3000 未达标。


## 26. DB acquire timeout

```text
TSP_DB_ACQUIRE_TIMEOUT_SECS (default 15)
```

池 200/超时 60 启动仍 pool timeout；3000 未进入压测。


## 27. 鉴权码缓存

```text
SHA-256 auth cache, TTL 300s, 1M max
```

代码已加；PostgreSQL 启动 pool timeout，3000 未复测。


## 29. Kiri 当前镜像 3000（2026-11-29）

```text
image: kiri-current4
PostgreSQL pool 100
auth cache + backlog 4096
3000 terminals
ok=1997 failed=1003 RST
elapsed=25.23s
RSS=20.02 MiB
```

同源码宿主直连：

```text
3000 ok / 0 failed / 33.11s
```

差异说明 Kiri/WSL 本机 relay 仍是容器侧 3000 的限制；不宣称 Kiri 3000 通过。


## 30. Kiri 内部负载（最终）

把 `jt808_load` 加入镜像，容器内部直连，绕过 Windows→WSL relay：

```text
3000  terminals: 3000/0
5000  terminals: 5000/0, 12.46s
10000 terminals: 10000/0, 27.88s, RSS 157 MiB
20000 terminals: 19962 ok / 38 RST, 92.83s, RSS 305.9 MiB
```

结论：

```text
应用侧 10000 终端全部通过
20000 接近上限（38 RST）
此前 3000 RST 是 Windows→WSL relay，不是应用
```


## 31. 20000 稳定 / 50000 边界

Kiri 内部：

```text
20000 warm: 20000/0, 91.95s, RSS 315.8 MiB
50000 default ports: 28314/21686 (Cannot assign requested address)
50000 WSL ports 1024-65535: 30198/19802 bad 0x8100, 213.4s, RSS 638 MiB
```

结论：

```text
默认 ephemeral 端口约 28k 是 50k 的第一层限制
放宽端口后，应用/DB 注册吞吐约 30k 成为下一层
20000 稳定；50000 未通过
```


## 32. PG synchronous_commit

```text
off 20k: 15253/4747, 128.11s
```

负结果，默认 on。


## 33. 50000 with pool 200

```text
Kiri internal, PostgreSQL pool 200
50000 terminals
ok=20251 failed=29749
elapsed=298.4s
RSS=317.2 MiB
```

结论：

```text
放大池未提升 50k
单客户端 + 注册吞吐是限制
需要分布式压测/分片，不是继续加池
```


## 34. 双网关 40k 并发（负结果）

```text
tsp-gw10: 20000 terminals -> 5150 ok / 14850 timeout
tsp-gw11: 20000 terminals -> 3014 ok / 16986 timeout
elapsed 251.37s
```

Kiri 只有 4 vCPU / 10GB，两个网关+两个负载器互相争抢；40k 未通过，不能作为容量结论。
