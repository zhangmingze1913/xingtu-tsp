# 性能评估（2026-11-25）

## 1. 结论摘要

本次评估在 **Windows 10 + Docker Desktop + KingbaseES V8R6 + 18 台演示车辆** 上完成，分别测了 debug 与 release，目标是验证当前版本在信创关系型数据库上的基本可用性与热点，不代表生产容量。

关键结果：

debug：

```text
车辆列表 50 条         p50 22.1 ms / p95 32.0 ms
车辆列表并发 10x5      50 请求 0.82 s，61.0 req/s，0 失败
dashboard 缓存命中     p50 3.9 ms
alerts 50 条           p50 23.0 ms
nearby（lat/lon 降级） p50 13.8 ms
trajectory 500 点      p50 31.9 ms / p95 185.9 ms
```

release（`cargo build --release`，同一 KES/18 车）：

```text
车辆列表 50 条         p50 12.9 ms / p95 25.9 ms
车辆列表并发 10x10     100 请求 0.56 s，178.1 req/s，0 失败
dashboard 缓存命中     p50 2.8 ms / p95 61.6 ms
alerts 50 条           p50 14.5 ms / p95 17.0 ms
nearby（lat/lon 降级） p50 7.9 ms / p95 11.0 ms
trajectory 500 点      p50 66.6 ms / p95 105.3 ms
```

结论：

- 小规模（18 车）下 API 与 KingbaseES 连接稳定。
- 车辆列表/告警的主要成本是数据库往返 + JSON 序列化。
- dashboard 冷缓存 p95 明显高于缓存命中，必须保留 2s TTL 或改为主动刷新。
- 500 点轨迹 p50 可接受，p95 受 JSON 序列化和 debug 构建影响。
- 本次 **未复测** 10K/100K/1M；历史报告见 [BENCHMARK_REPORT.md](BENCHMARK_REPORT.md)。

## 2. 环境

```text
OS        Windows 10 Pro 19045
CPU       4 vCPU
RAM       12 GB
构建       debug + release
API        单节点，TSP_CLUSTER_MODE=false
数据库     KingbaseES V008R006C008B0014（Docker，DB_MODE=pg）
缓存       Redis 未参与本组单机读基准
空间       KGIS 不可用，降级 lat/lon
车辆       18 台 demo
```

## 3. 方法

### 3.1 车辆列表

脚本：

```powershell
.\scripts\bench_api.ps1 -BaseUrl http://127.0.0.1:8096 `
  -Sequential 50 -Concurrency 10 -PerWorker 5
```

- 5 次预热
- 50 次顺序
- 10 并发 × 5 请求 = 50 请求
- 统计 avg/p50/p95/max、吞吐、失败数

结果：

```text
sequential n=50 avg=22.8ms p50=22.2ms p95=30.0ms max=40.8ms
concurrent n=50 workers=10 elapsed=0.82s throughput=61.0 req/s failed=0
```

### 3.2 release 端点延迟

| 端点 | n | avg | p50 | p95 |
| --- | ---: | ---: | ---: | ---: |
| `/api/vehicles?page_size=50` | 10 | 16.8 ms | 15.7 ms | 30.7 ms |
| `/api/dashboard` | 10 | 8.8 ms | 2.8 ms | 61.6 ms |
| `/api/alerts?page_size=50` | 10 | 13.3 ms | 14.5 ms | 17.0 ms |
| `/api/vehicles/nearby?...` | 10 | 8.1 ms | 7.9 ms | 11.0 ms |
| `/api/vehicles/{id}/trajectory?limit=500` | 10 | 67.7 ms | 66.6 ms | 105.3 ms |

### 3.3 debug 端点延迟

每端点 10 次（trajectory 5 次），同一 API/DB：

| 端点 | n | avg | p50 | p95 |
| --- | ---: | ---: | ---: | ---: |
| `/api/vehicles?page_size=50` | 10 | 21.3 ms | 22.1 ms | 32.0 ms |
| `/api/dashboard` | 10 | 24.7 ms | 3.9 ms | 210.0 ms |
| `/api/alerts?page_size=50` | 10 | 23.3 ms | 23.0 ms | 43.5 ms |
| `/api/vehicles/nearby?...` | 10 | 22.1 ms | 13.8 ms | 68.3 ms |
| `/api/vehicles/{id}/trajectory?limit=500` | 5 | 62.1 ms | 31.9 ms | 185.9 ms |

说明：

- dashboard 的 p50 是缓存命中；p95 包含缓存过期后的冷查询。
- nearby 在 KGIS 不可用时走 lat/lon + Haversine，不是空间索引结果。
- trajectory 500 点包含 DB 查询 + JSON 序列化。

## 4. 历史规模基准（非本次复测）

历史报告在 PostgreSQL 16.4 + PostGIS、debug 构建、单 API、4 vCPU/12GB 上测得：

| 规模 | dashboard 冷启动 | dashboard 缓存 | 列表 p50 | 地图 p50 | nearby p50 | 列表吞吐 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 10K | 212 ms | 8.9 ms | 22.8 ms | 38.9 ms | 140 ms | 101 RPS |
| 100K | 1.57 s | 8.5 ms | 39.7 ms | 39.5 ms | 573 ms | 59 RPS |
| 1000K | 3.62 s | 7.6 ms | 281 ms | 60.4 ms | 1.15 s | 4.6 RPS |

来源：[BENCHMARK_REPORT.md](BENCHMARK_REPORT.md)。这些数据是历史基线，不能直接等同于当前版本或生产容量。

## 5. 性能分析

### 5.1 车辆列表

热点：

1. `vehicles` + `vehicle_state` 查询
2. PII 批量解密（已从 N+1 改为批量）
3. JSON 序列化

优化建议：

- 列表页限制 `page_size <= 200`
- 大车队按组织/状态过滤
- 只返回列表必需字段
- 生产使用 release 构建

### 5.2 Dashboard

- 2 秒 TTL 缓存是主要保护
- 冷启动会执行多次聚合/趋势查询
- 高频刷新页面时不要绕过缓存

建议：

- 保持缓存
- 大租户拆分统计
- 将 7 日趋势改为预聚合表

### 5.3 轨迹

- 500 点 p95 185.9 ms 主要受 JSON 与 debug 影响
- 生产应按时间范围 + `limit` 查询，不要一次拉全量
- 10 万级以上建议 TDengine 或预聚合

### 5.4 信创数据库

- KingbaseES debug 列表 61 RPS 是单机小数据结果
- 没有 KGIS 时 nearby 走内存过滤，车辆数大时退化明显
- 需要 KGIS 插件后复测空间查询
- `level` 引号化仅在 Kingbase 路径启用，对 PG/MySQL/SQLite 无影响

## 6. 代码结构优化

本次把 `lib.rs` 中约 450 行后台任务迁到 `services/maintenance.rs`：

```text
lib.rs          696 -> 244 行
maintenance.rs  461 行
```

同时把 `api/integrations.rs` 拆为：

```text
api/integrations/mod.rs       对账、历史、CSV
api/integrations/export.rs    导出任务、令牌、失败告警
```

收益：

- 入口文件只保留装配/生命周期
- 后台任务集中，便于单独测试和排障
- 对账与导出边界清晰
- 降低合并冲突

对运行时性能无直接影响，但降低维护成本。

## 7. 建议

1. 用 release 构建复测上述端点。
2. 在 PostgreSQL/Kingbase 上执行 `EXPLAIN (ANALYZE, BUFFERS)`。
3. 对 `vehicles/telemetry/alerts` 做 10K/100K/1M 复测。
4. KGIS 可用后单独测 `ST_DWithin`/`ST_Intersects`。
5. 高并发下调整连接池，不要盲目增大。
6. 大导出使用后台任务 + 分页，不要同步全量。

## 8. 限制

- release 数据仍为 18 车、单机、无 KGIS，不是生产容量
- 18 台 demo 车辆，不是规模数据
- KGIS 不可用
- 未测 Redis/Raft 集群开销
- 未测真实终端/弱网
- 未测百万级当前版本

> 本报告只证明“当前环境可运行、基本延迟可接受”，不构成生产容量承诺。


## 9. PostGIS 空间规模复测

环境：`postgis/postgis:16-3.4`，PostgreSQL 16.16，4 vCPU/12 GB。

数据：

```text
100 万行，geom 1000000/1000000
总大小 578 MB
heap 174 MB
indexes 404 MB
```

`count(*)` 查询：

| 规模 | 5 km nearby | 0.15° bbox |
| --- | ---: | ---: |
| 10 万 | 938 ms | 48 ms |
| 100 万 | 14.6 s | 348 ms |

计划：

```text
nearby: Bitmap Index Scan on idx_telemetry_geog
bbox:   Bitmap Index Scan on idx_telemetry_geom
```

结论：

- bbox 在 100 万级仍为百毫秒级，GiST 有效。
- nearby 的 geography 距离计算在 100 万级达到 14.6s；必须加时间窗/分页/分区，或把高频轨迹交给 TDengine。
- 这是全量 count，不是分页 API 延迟。


## 10. 2026-11-26 dashboard 查询优化

热点：7 天趋势原本每天 2 条 SQL，共 14 次数据库往返。

优化：`src/db/dashboard.rs` 改为两条聚合 SQL，每条用 7 个 `CASE` 范围精确覆盖中国日边界。

同一轮还把车辆汇总和状态分布从 2 次扫描合并为 1 次分组扫描（`fleet_status_future`），dashboard 冷路径从 5 条查询降为 4 条。

```text
原：14 次往返
新：2 次往返（mileage + alerts）
```

### release 复测

环境：KingbaseES V8R6，18 台 demo 车辆，release 构建。

```text
车辆列表 100 次：avg 12.9–18.1 ms，p50 9.8–11.4 ms，p95 22.2–31.6 ms
并发 10x10 热测：100 请求 0.18–0.32 s，281.7–313.4 req/s，0 失败
dashboard 预热后冷查询：18–159 ms
dashboard 首次冷启动：1.2–2.8 s（KES/进程冷）
dashboard 热：p50 1.6–4.6 ms
```

首轮并发曾出现 6.4 req/s、1 失败、15.66 s 的异常；复测为 281.7–313.4 req/s、0 失败。异常与 KES/Docker 冷 IO 有关，未从报告中删除。

说明：

- 并发首轮曾出现 16.2 req/s 的冷启动异常，预热后复测为 313.4 req/s；报告保留热测结果并标注波动。
- dashboard 优化主要减少数据库往返；冷启动仍受 DB/缓存影响。
- 该结果为 18 车小数据，不是生产容量承诺。

### 10.1 冷缓存 single-flight

`DashboardCache` 增加按组织 single-flight：

- 缓存未命中时只允许一个请求执行聚合
- 其余同组织请求等待并复用结果
- 不同组织互不阻塞
- TTL 仍为 2s

10 并发冷缓存 burst 实测：

```text
10/10 成功
总耗时：33.5 / 45.2 / 48.3 / 268.4 / 512.3 ms
```

这是 18 车、KES、同组织 burst 的结果；没有做“无 single-flight”严格 A/B，不能量化成固定百分比。


## 11. 2026-11-27 PII hydration 分配优化

`get_pii_batch` 从 `HashMap<(String, String), String>` 改为按 owner 的嵌套 map：

```text
HashMap<owner_id, HashMap<field, ciphertext>>
```

调用方用 `&str` 查找，去掉每行：

```text
vehicle.id.clone()
"driver_phone".to_string()
"driver_name".to_string()
```

50 行页面由约 150 次小分配降为 0 次查找分配。该改动不改变查询次数或协议语义。


## 12. 2026-11-27 整体性能与火焰图

### 工具

```text
WPT/xperf  已从 ADK ISO 安装
samply     已实际采样
```

profile：

```text
D:\tsp-profile-sqlite.json.gz
D:\tsp-profile-debug.json.gz
D:\tsp-profile-sym2.json.gz
D:\tsp-profile-sym3.json.gz
```

### SQLite 负载

```text
release 10x20：824.9 req/s，0 失败
debug   10x20：225.3 req/s，0 失败
```

### 已做优化

```text
dashboard 趋势 14 -> 2 SQL
车辆汇总/状态 3 -> 2 查询
dashboard per-org single-flight
PII hydration 改为 owner 嵌套 map，去掉逐行 id/field 分配
JT1078 gap-skip 死循环修复
畸形输入 fuzz 1000 组/7 入口
```

### 火焰图限制

samply profile 的 `meta.symbolicated=false`，栈仍是地址：

```text
0xa0fd4
0xa03d4
```

已尝试 release/debug + PDB + `--unstable-presymbolicate`，仍未得到函数名。
因此不把地址栈当作火焰图结论，也不伪造 SVG。

### 潜在热点

```text
dashboard 冷查询仍受 DB IO 影响
telemetry 批量仍是逐点事务内查询
JT808 每帧分配
PII 解密/审计
导出 CSV/加密
```

这些需要用可符号化 flamegraph 或数据库慢日志进一步确认。


## 13. 2026-11-27 0x0704 批量预取

原 `ingest_locations` 对批次内每个点执行一次：

```text
SELECT vehicle + vehicle_state
```

现改为每个不同 vehicle 预取一次：

```text
一次 SELECT -> VehicleContext
逐点在内存推进 previous state
```

保留：

```text
同一事务
时间排序
claim 去重
trip/fence/alert 业务
```

批量 100 点从约 100 次车辆/状态查询降为 1 次（单车辆批次）。
测试：`tests/storage.rs`、`tests/jt808_terminal_sim.rs`。


## 14. 2026-11-27 JT808 连接 buffer 上限

`handle_connection` 原逻辑在收到 `0x7e` 后等待闭合；若对端只发 `0x7e` + 无限数据，`buffer` 可无界增长。

新增：

```text
MAX_JT808_BUFFER_BYTES = 64 KiB
buffer.len() > limit -> warn + close connection
```

这是性能/内存 DoS 防护，不改变合法帧解析。

同时修正 `registration.rs` 缩进，`raft_log` 使用 `io::Error::other` 满足 clippy。


## 15. 2026-11-28 Docker/K8s 实测

```text
Docker SQLite：10x20 222.3 req/s，0 失败
K8s kind SQLite：10x10 159.8 req/s，0 失败
```

容器启动发现 SQLite backfill 的 UPSERT 语法错误，已修复：

```text
SQLite: INSERT OR IGNORE
Postgres: ON CONFLICT DO NOTHING
MySQL: INSERT IGNORE
```

同时修复 JT808 无界 buffer（64 KiB 上限）和 registration 缩进。


## 16. 2026-11-28 全链路压测（Docker/K8s）

脚本：

```powershell
.\scripts\fullchain-smoke.ps1 `
  -BaseUrl http://127.0.0.1:18090 `
  -Jt808Addr 127.0.0.1:18091
```

同一轮同时执行：

```text
HTTP 登录/车辆列表/dashboard/并发基准
JT808 模拟终端：鉴权 + 5 次位置上报
```

### Docker SQLite

```text
HTTP 10x20：279.2–337.1 req/s，0 失败
dashboard：5.5–15.3 ms
JT808：鉴权 + 5 点全部 result=0
容器：CPU 1.19%，内存 105.4 MiB
```

### kind SQLite

```text
HTTP 10x10：153.3 req/s，0 失败
JT808：鉴权 + 5 点全部 result=0
```

结论：

```text
功能链路通过
容器 CPU 很低，瓶颈在客户端/端口转发/SQLite 单写
不是生产容量结论
```


## 17. Rust 1.100 工具链

```text
rustc 1.100.0
cargo 1.100.0
```

Docker builder 改为：

```text
rust:1.100-bookworm
```

Cargo.toml 声明：

```toml
rust-version = "1.100"
```


### 1.100 Docker 限制

宿主 1.100 测试通过；Docker `rust:1.100-bookworm` 构建在应用 crate 链接阶段长时间无输出，未完成。
本轮 Docker/K8s 结果来自 `rust:1.94.1` 镜像，不能写成 1.100 镜像结果。


## 18. 百万连接前置改造

本轮把两个明确风险改为：

```text
每连接下行：mpsc::channel(32) + try_send
session：64-way shard，每 shard 独立 Mutex
```

测试：

```text
bounded_outbox_rejects_when_full
session_new_cancels_old...
```

仍未做 1M 实测；32 队列容量和 64 shard 需要真实压测确认。


## 19. 2026-11-28 心跳写入归属

位置/批量上报原每个点执行：

```text
UPDATE terminals SET last_heartbeat_at=...
```

百万终端、10s 上报时约 100k UPDATE/s。

改为：

```text
0x0002 心跳消息负责 last_heartbeat_at/status
0x0200/0x0704 只更新会话/telemetry
```

这不改变在线路由的 cluster session；减少每点 DB 写放大。


## 20. 2026-11-28 Redis session 写放大

位置/批量路径原每点：

```text
cluster.register_session -> Redis SETEX tsp:session:<phone>
```

即使该连接已注册，仍每点刷新。

改为：

```text
首次位置 -> 写入 Redis session
后续点 -> 只更新本地 sessions
0x0002 心跳 -> 负责刷新 TTL
```

百万终端/10s 位置场景，约 100k SETEX/s 降为连接级写入。


## 21. 2026-11-28 每连接 terminal 绑定缓存

位置/批量首次查询终端后，在连接内缓存：

```text
phone -> vehicle_id
```

后续点不再 Redis GET / DB 查询。百万终端/10s 位置场景，terminal 查询从每点降为每连接一次。

限制：绑定变更需重连生效；绑定 API 仍失效 Redis 缓存，但已存在连接不会热更新。若需在线改绑，发送踢下线或引入版本号。


## 22. 2026-11-28 下行队列可配置

```text
TSP_JT808_OUTBOX_CAPACITY，默认 32
```

百万连接下按内存/慢消费者调参；过小会频繁拒绝，过大放内存。


## 23. 2026-11-28 SQLite 锁

Kiri 高并发暴露 `database is locked`。文件库已有 WAL/5s timeout，补：

```text
busy_timeout 30s
synchronous NORMAL
temp_store MEMORY
cache_size 64MiB
wal_autocheckpoint 1000
```

仍不改变 SQLite 单写上限；生产用 PostgreSQL。


## 24. 2026-11-28 SQLite 串行写

新增进程级 `sqlite_write_lock`：

```text
ingest_location
ingest_locations
```

SQLite 后端串行化写事务，避免并发提交互相 SQLITE_BUSY；PostgreSQL/MySQL 不加锁。

代价：SQLite 写吞吐下降，但比 `database is locked` 重试更稳定。


## 25. 2026-11-28 Kiri 当前源码复测

```text
image: xingtu-tsp:kiri-current (rust:1.100, 43.3MB)
10x10: 308.4 req/s, 0 failed
20x20: 443.1 req/s, 0 failed
p50 5.4ms, p95 8.5ms
JT808 auth + 5 points all result=0
RSS 57.52 MiB
no database is locked
```

相比旧 1.94 镜像的 90.1/181.6，本轮优化后的当前源码在 Kiri 下更高吞吐且无 SQLite 锁错误。


## 26. 2026-11-28 1000 终端 JT808 连接

负载器：

```text
0x0100 register
0x8100 auth code
0x0102 auth
0x0002 heartbeat
```

Kiri 当前镜像，关闭 demo 内置模拟器：

```text
ok=1000
failed=0
elapsed=5.69s
container RSS 81.32 MiB
无 database is locked / panic
```

验证了连接建立、注册、鉴权、心跳路径；未验证 1000 终端持续位置上报。


## 27. 2026-11-28 1000 持续 / 2000 峰值

1000 终端 x 10 心跳：

```text
0 failed, 17.29s, RSS 152.2 MiB
```

2000 终端 x 1 心跳（旧镜像）：

```text
1363 ok / 637 timeout
```

注册/心跳写路径已补 SQLite 串行锁；旧镜像未包含，需重建复测。


## 28. 2026-11-28 2000 终端复测

当前源码 Kiri 镜像 + 注册/心跳 SQLite 串行锁：

```text
TSP_LOAD_TERMINALS=2000
TSP_LOAD_TIMEOUT_SECS=60
ok=1922 / 78 connection closed
35.15s, RSS 53.38 MiB
```

未全部通过；需继续分析 78 个连接关闭，不能宣称 2000 稳定。


## 29. 2026-11-28 2000 重连波动

```text
首次 2000 新终端：1922 ok / 78 closed
立即重复 2000：1177 ok / 823 closed
```

失败集中于 connection closed，需区分旧连接清理、会话踢下线、SQLite 注册延迟。新增 `jt808_disconnects_total` 与 read error 日志。


## 30. 2026-11-28 2000 host-network

```text
2000 new, 60s: 1924 ok / 76 timeout, 69.79s
2000 warm, 120s: 1997 ok / 3 RST, 16.92s
```

排除 Kiri 端口代理；瓶颈在 SQLite 新终端注册写吞吐。3 个 RST 未解决。


## 31. 2026-11-28 2000 稳定 / 3000 未稳定

```text
2000 warm: 2000 ok / 0 failed, 15.35s
3000: 2026 ok / 974 RST, 23.1s
nofile 1,048,576; ephemeral ports 16,384
```

3000 仍未稳定；不能宣称 3000 容量。


## 32. 2026-11-28 连接保持

负载器支持 `TSP_LOAD_HOLD_SECS`；2000 保持 10s：

```text
1997 ok / 3 RST
HTTP health 200
```

少量 RST 仍未消除。


## 33. 2026-11-28 3000 stagger

```text
stagger 5ms, 3000 terminals
321 ok / 2679 deadline, 63.33s
```

3000 未稳定，非单纯连接风暴。


## 34. 2026-11-28 注册 SQL 单次往返

`register_jt_terminal`：

```text
SQLite/PostgreSQL: INSERT ... ON CONFLICT ... RETURNING
MySQL: 保留 INSERT + SELECT
```

目的：把新终端注册从 2 次 DB 往返降为 1 次，缓解 3000 冷启动注册吞吐。

已通过 storage/jt808 测试；Kiri 镜像未重建，3000 未复测。


## 35. 2026-11-28 RETURNING 镜像 3000

```text
1778 ok / 1222 RST
44.04s
RSS 53.34 MiB
```

负结果：注册 SQL 单次往返不是 3000 的主要瓶颈。


## 36. 2026-11-28 SQLite synchronous 基准开关

新增 `TSP_SQLITE_SYNCHRONOUS`：

```text
NORMAL (默认)
FULL
OFF (仅基准，不保证掉电持久性)
```

3000 冷注册，宿主 debug 构建：

```text
NORMAL: 1281 ok / 1719 timeout, 89.47s
OFF:    2072 ok / 928 timeout, 76.97s
```

OFF 有提升但仍不足 3000；生产不得使用 OFF。


## 37. 2026-11-28 DB 连接池可配置

新增：

```text
TSP_DB_MAX_CONNECTIONS
默认 10，范围 2..500
```

PostgreSQL + 当前源码，池 100，3000 终端：

```text
2552 ok / 448 auth rejected
45.18s
```

日志仍有 `pool timed out`；池 200 复测因宿主进程未启动无效。3000 未通过。


## 38. 2026-11-28 DB acquire timeout

新增：

```text
TSP_DB_ACQUIRE_TIMEOUT_SECS 默认 15，范围 1..300
```

PostgreSQL 池 200 + acquire 60：

```text
应用启动阶段 pool timed out，未进入压测
```

结论：单纯放大池/超时会放大启动竞争，3000 未通过。


## 39. 2026-11-28 鉴权码缓存

新增进程内鉴权缓存：

```text
key: phone
value: SHA-256(auth_code)
TTL: 300s
上限: 1,000,000
注册时回填
```

目的：3000/1M 重连时 0x0102 不再每连接查 DB。

验证：storage/jt808 测试通过；PostgreSQL 池 100 启动仍 pool timeout，未进入 3000 压测，不能宣称缓存已解决 3000。


## 40. 2026-11-28 3000 终端通过（宿主 PostgreSQL）

组合：

```text
SHA-256 auth cache
TCP listen backlog 4096
PostgreSQL pool 100
acquire timeout 60s
```

结果：

```text
3000 terminals
ok=3000
failed=0
elapsed=33.11s
```

这是首次 3000 全部成功；Kiri 镜像尚未重建，尚不能写成 Kiri 容器结果。


## 41. 2026-11-29 Kiri 当前镜像 3000

```text
kiri-current4 + PostgreSQL pool100
1997 ok / 1003 RST, 25.23s, RSS 20.02 MiB
```

宿主同源码：

```text
3000 ok / 0 failed / 33.11s
```

Kiri/WSL relay 仍是容器侧 3000 限制。


## 42. 2026-11-29 Kiri 内部容量

```text
3000:  3000/0
5000:  5000/0, 12.46s
10000: 10000/0, 27.88s, RSS 157 MiB
20000: 19962/38 RST, 92.83s, RSS 305.9 MiB
```

Kiri 容器内部压测，绕过 Windows→WSL relay。10000 全通过；20000 接近边界。


## 43. 2026-11-29 20k 稳定 / 50k 边界

```text
20000 warm: 20000/0, 91.95s, RSS 315.8 MiB
50000 default: 28314/21686 source-port exhaustion
50000 expanded ports: 30198/19802 bad 0x8100, 213.4s
```

20k 稳定；50k 受源端口和注册吞吐限制。


## 44. 2026-11-29 PostgreSQL synchronous_commit

新增基准开关：

```text
TSP_PG_SYNCHRONOUS_COMMIT=off
默认 on
```

20k 冷注册，宿主 PostgreSQL：

```text
off: 15253 ok / 4747 bad 0x8100, 128.11s
```

未改善，默认保持 on；不推荐生产关闭。


## 45. 2026-11-29 50000 pool200

```text
Kiri internal, PG pool 200
20251 ok / 29749 timeout, 298.4s, RSS 317.2 MiB
```

池放大无效；50k 需要分布式负载/DB 分片。


## 46. 2026-11-29 双网关 40k 负结果

```text
20k + 20k concurrent
5150/14850 and 3014/16986
251.37s
```

Kiri 4 vCPU/10GB 资源不足；分布式 40k 未通过。
